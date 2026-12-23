//! A filesystem on an S3 or an S3-compatible store (MinIO) — `Flysystem/FlysystemAwsS3.php` of
//! `blackcube/fileprovider` and, behind it, the `Filesystem` and the `AwsS3V3Adapter` of League Flysystem: a file is
//! an object under the prefix of the filesystem, a directory is what objects share at the head of their key, or an
//! empty object whose key ends with a slash — its placeholder.
//!
//! What it answers on the edges is what was measured on the PHP (`tests/support/php-flysystem-aws-s3.json`): the
//! MIME type of a file is the one set when it was written, `application/octet-stream` when nothing told it; a
//! directory is listed by a deep listing only when it has a placeholder; `delete_directory` deletes the files under
//! a directory and its own placeholder, not the placeholders under it.

use std::fmt;

use aws_sdk_s3::Client;
use aws_sdk_s3::config::{BehaviorVersion, Credentials, Region};
use aws_sdk_s3::error::{DisplayErrorContext, ProvideErrorMetadata, SdkError};
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::types::{
    CompletedMultipartUpload, CompletedPart, Grant, MetadataDirective, ObjectCannedAcl, Permission,
};
use tokio::io::{AsyncRead, AsyncReadExt};

use crate::error::FileProviderError;
use crate::filesystem::{EntryType, FileConfig, FileStream, Filesystem, FilesystemFuture, ListEntry, Visibility};
use crate::mime_type::{SAMPLE_SIZE, content_mime_type, extension_mime_type};
use crate::path::{PathPrefixer, normalize_path};

/// The grantee of a public object — `PortableVisibilityConverter::PUBLIC_GRANTEE_URI`.
const PUBLIC_GRANTEE_URI: &str = "http://acs.amazonaws.com/groups/global/AllUsers";
/// The MIME type of an object nothing told the type of — what the PHP SDK sets on an upload without one.
const DEFAULT_MIME_TYPE: &str = "application/octet-stream";
/// From this size on, a stream is uploaded in parts — `mup_threshold` of the PHP SDK.
const MULTIPART_THRESHOLD: usize = 16 * 1024 * 1024;
/// The size of a part — `part_size` of the PHP SDK.
const PART_SIZE: usize = 5 * 1024 * 1024;

/// What an S3 filesystem is built from — the arguments of the constructor of `FlysystemAwsS3` the PHP provider
/// passes on.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct S3FilesystemOptions {
    pub bucket: String,
    /// The access key; with `secret`, required.
    pub key: Option<String>,
    pub secret: Option<String>,
    pub region: Option<String>,
    /// A custom endpoint, for an S3-compatible service.
    pub endpoint: Option<String>,
    /// The prefix of every key of the filesystem within the bucket.
    pub prefix: String,
    /// Path-style addressing (`endpoint/bucket/key`): required for MinIO.
    pub path_style_endpoint: bool,
}

impl fmt::Debug for S3FilesystemOptions {
    /// The options without the secret.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("S3FilesystemOptions")
            .field("bucket", &self.bucket)
            .field("key", &self.key)
            .field("secret", &self.secret.as_ref().map(|_| "***"))
            .field("region", &self.region)
            .field("endpoint", &self.endpoint)
            .field("prefix", &self.prefix)
            .field("path_style_endpoint", &self.path_style_endpoint)
            .finish()
    }
}

/// What an object is uploaded from.
enum Contents<'a> {
    Bytes(&'a [u8]),
    Stream(&'a mut (dyn AsyncRead + Send + Unpin)),
}

/// A filesystem on an S3 or an S3-compatible store, under a prefix of a bucket.
pub struct S3Filesystem {
    client: Client,
    bucket: String,
    /// The prefix as it was given: the key of a placeholder to delete is built from it.
    prefix: String,
    prefixer: PathPrefixer,
}

impl S3Filesystem {
    /// The filesystem of a bucket, reached with a key and a secret.
    pub fn new(options: S3FilesystemOptions) -> Result<S3Filesystem, FileProviderError> {
        match (options.key, options.secret) {
            (Some(key), Some(secret)) => {
                let mut config = aws_sdk_s3::Config::builder()
                    .behavior_version(BehaviorVersion::latest())
                    .credentials_provider(Credentials::new(key, secret, None, None, "blackcube-fileprovider"))
                    .force_path_style(options.path_style_endpoint);

                if let Some(region) = options.region {
                    config = config.region(Region::new(region));
                }
                if let Some(endpoint) = options.endpoint {
                    config = config.endpoint_url(endpoint);
                }

                Ok(S3Filesystem::from_client(
                    Client::from_conf(config.build()),
                    &options.bucket,
                    &options.prefix,
                ))
            }
            _ => Err(FileProviderError::missing_credentials()),
        }
    }

    /// The filesystem of a bucket, reached with a client configured by the application: its credentials, its
    /// region, its endpoint — the `credentials` argument of the PHP.
    pub fn from_client(client: Client, bucket: &str, prefix: &str) -> S3Filesystem {
        S3Filesystem {
            client,
            bucket: bucket.to_string(),
            prefix: prefix.to_string(),
            prefixer: PathPrefixer::new(prefix),
        }
    }

    /// What the S3 answered, as a reason: its code and its message.
    fn reason<E>(error: &E) -> String
    where
        E: ProvideErrorMetadata + std::error::Error,
    {
        match (error.code(), error.message()) {
            (Some(code), Some(message)) => format!("{code}: {message}"),
            (Some(code), None) => code.to_string(),
            _ => DisplayErrorContext(error).to_string(),
        }
    }

    /// Whether the S3 answered that there is nothing under the key.
    fn is_not_found<E>(error: &SdkError<E>) -> bool {
        error.raw_response().map(|response| response.status().as_u16()) == Some(404)
    }

    /// The ACL of a visibility: private unless public — `PortableVisibilityConverter::visibilityToAcl()`.
    fn acl(visibility: Option<Visibility>) -> ObjectCannedAcl {
        match visibility {
            Some(Visibility::Public) => ObjectCannedAcl::PublicRead,
            Some(Visibility::Private) | None => ObjectCannedAcl::Private,
        }
    }

    /// The visibility the grants of an object tell: public when everyone may read it —
    /// `PortableVisibilityConverter::aclToVisibility()`.
    fn grants_visibility(grants: &[Grant]) -> Visibility {
        let is_public = grants.iter().any(|grant| {
            grant.grantee().and_then(|grantee| grantee.uri()) == Some(PUBLIC_GRANTEE_URI)
                && grant.permission() == Some(&Permission::Read)
        });

        if is_public == true {
            Visibility::Public
        } else {
            Visibility::Private
        }
    }

    /// A key as the source of a copy: the bucket before it, each byte that is not plain percent-encoded.
    fn copy_source(&self, key: &str) -> String {
        let mut source = String::new();

        for byte in format!("{}/{key}", self.bucket).bytes() {
            if byte.is_ascii_alphanumeric() == true || b"-._~/".contains(&byte) == true {
                source.push(char::from(byte));
            } else {
                source.push_str(&format!("%{byte:02X}"));
            }
        }

        source
    }

    /// Fills the buffer from the stream up to the size given; less than it is read at the end of the stream alone.
    async fn fill(
        stream: &mut (dyn AsyncRead + Send + Unpin),
        buffer: &mut Vec<u8>,
        size: usize,
    ) -> std::io::Result<()> {
        let missing = size.saturating_sub(buffer.len()) as u64;

        stream.take(missing).read_to_end(buffer).await?;

        Ok(())
    }

    async fn put_object(
        &self,
        key: &str,
        contents: Vec<u8>,
        acl: ObjectCannedAcl,
        mime_type: &str,
    ) -> Result<(), String> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .acl(acl)
            .content_type(mime_type)
            .body(ByteStream::from(contents))
            .send()
            .await
            .map(|_| ())
            .map_err(|error| Self::reason(&error))
    }

    /// The parts of a multipart upload: what was read first, then the rest of the stream, part after part.
    async fn upload_parts(
        &self,
        key: &str,
        upload_id: &str,
        mut pending: Vec<u8>,
        stream: &mut (dyn AsyncRead + Send + Unpin),
    ) -> Result<Vec<CompletedPart>, String> {
        let mut parts = Vec::new();
        let mut is_last = false;

        while is_last == false {
            Self::fill(stream, &mut pending, PART_SIZE)
                .await
                .map_err(|error| error.to_string())?;
            is_last = pending.len() < PART_SIZE;

            if is_last == false || pending.is_empty() == false {
                let part: Vec<u8> = pending.drain(..pending.len().min(PART_SIZE)).collect();
                let part_number = parts.len() as i32 + 1;
                let uploaded = self
                    .client
                    .upload_part()
                    .bucket(&self.bucket)
                    .key(key)
                    .upload_id(upload_id)
                    .part_number(part_number)
                    .body(ByteStream::from(part))
                    .send()
                    .await
                    .map_err(|error| Self::reason(&error))?;

                parts.push(
                    CompletedPart::builder()
                        .set_e_tag(uploaded.e_tag().map(str::to_string))
                        .part_number(part_number)
                        .build(),
                );
            }
        }

        Ok(parts)
    }

    /// A stream too long for one request, uploaded in parts; the upload is aborted when a part fails.
    async fn put_multipart(
        &self,
        key: &str,
        pending: Vec<u8>,
        stream: &mut (dyn AsyncRead + Send + Unpin),
        acl: ObjectCannedAcl,
        mime_type: &str,
    ) -> Result<(), String> {
        let created = self
            .client
            .create_multipart_upload()
            .bucket(&self.bucket)
            .key(key)
            .acl(acl)
            .content_type(mime_type)
            .send()
            .await
            .map_err(|error| Self::reason(&error))?;
        let upload_id = created.upload_id().unwrap_or_default();

        match self.upload_parts(key, upload_id, pending, stream).await {
            Ok(parts) => self
                .client
                .complete_multipart_upload()
                .bucket(&self.bucket)
                .key(key)
                .upload_id(upload_id)
                .multipart_upload(CompletedMultipartUpload::builder().set_parts(Some(parts)).build())
                .send()
                .await
                .map(|_| ())
                .map_err(|error| Self::reason(&error)),
            Err(reason) => {
                let _ = self
                    .client
                    .abort_multipart_upload()
                    .bucket(&self.bucket)
                    .key(key)
                    .upload_id(upload_id)
                    .send()
                    .await;

                Err(reason)
            }
        }
    }

    /// An object uploaded under a path of the filesystem, with the ACL of its visibility and its MIME type: told by
    /// its content then by its extension when it comes as bytes, by its extension alone when it comes as a stream.
    async fn upload(&self, path: &str, contents: Contents<'_>, visibility: Option<Visibility>) -> Result<(), String> {
        let key = self.prefixer.prefix_path(path);
        let acl = Self::acl(visibility);
        let by_extension = extension_mime_type(key.trim_end_matches('/'));

        match contents {
            Contents::Bytes(bytes) => {
                let sample = &bytes[..bytes.len().min(SAMPLE_SIZE as usize)];
                let mime_type = content_mime_type(sample).or(by_extension).unwrap_or(DEFAULT_MIME_TYPE);

                self.put_object(&key, bytes.to_vec(), acl, mime_type).await
            }
            Contents::Stream(stream) => {
                let mime_type = by_extension.unwrap_or(DEFAULT_MIME_TYPE);
                let mut pending = Vec::new();

                Self::fill(stream, &mut pending, MULTIPART_THRESHOLD)
                    .await
                    .map_err(|error| error.to_string())?;
                if pending.len() < MULTIPART_THRESHOLD {
                    self.put_object(&key, pending, acl, mime_type).await
                } else {
                    self.put_multipart(&key, pending, stream, acl, mime_type).await
                }
            }
        }
    }

    async fn write_to_object(
        &self,
        path: &str,
        contents: Contents<'_>,
        config: FileConfig,
    ) -> Result<(), FileProviderError> {
        let path = normalize_path(path)?;

        self.upload(&path, contents, config.visibility)
            .await
            .map_err(|reason| FileProviderError::unable_to_write_file(&path, &reason))
    }

    /// The visibility of an object, read from its grants.
    async fn read_visibility(&self, path: &str) -> Result<Visibility, FileProviderError> {
        let acl = self
            .client
            .get_object_acl()
            .bucket(&self.bucket)
            .key(self.prefixer.prefix_path(path))
            .send()
            .await
            .map_err(|error| FileProviderError::unable_to_retrieve_visibility(path, &Self::reason(&error)))?;

        Ok(Self::grants_visibility(acl.grants()))
    }

    /// What the S3 tells of an object; the error names the metadata that was asked.
    async fn head(
        &self,
        path: &str,
        metadata_type: &str,
    ) -> Result<aws_sdk_s3::operation::head_object::HeadObjectOutput, FileProviderError> {
        self.client
            .head_object()
            .bucket(&self.bucket)
            .key(self.prefixer.prefix_path(path))
            .send()
            .await
            .map_err(|error| FileProviderError::unable_to_retrieve_metadata(path, metadata_type, &Self::reason(&error)))
    }

    async fn delete_object(&self, path: &str) -> Result<(), FileProviderError> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(self.prefixer.prefix_path(path))
            .send()
            .await
            .map(|_| ())
            .map_err(|error| FileProviderError::unable_to_delete_file(path, &Self::reason(&error)))
    }

    /// The copy of an object under another path, both normalized; the same path is left as it is.
    async fn copy_object(&self, source: &str, destination: &str, config: FileConfig) -> Result<(), FileProviderError> {
        if source != destination {
            let failed = || FileProviderError::unable_to_copy_file_from_location_to(source, destination);
            let visibility = match config.visibility {
                Some(visibility) => Some(visibility),
                None if config.retain_visibility == true => {
                    Some(self.read_visibility(source).await.map_err(|_| failed())?)
                }
                None => None,
            };

            self.client
                .copy_object()
                .bucket(&self.bucket)
                .copy_source(self.copy_source(&self.prefixer.prefix_path(source)))
                .key(self.prefixer.prefix_path(destination))
                .acl(Self::acl(visibility))
                .metadata_directive(MetadataDirective::Copy)
                .send()
                .await
                .map_err(|_| failed())?;
        }

        Ok(())
    }

    /// The entries under a path, normalized: the directories of a page before its files — `listContents()` of the
    /// adapter.
    async fn list(&self, path: &str, deep: bool) -> Result<Vec<ListEntry>, String> {
        let trimmed = self.prefixer.prefix_path(path);
        let trimmed = trimmed.trim_matches('/');
        let prefix = if trimmed.is_empty() == true {
            String::new()
        } else {
            format!("{trimmed}/")
        };
        let mut listing = Vec::new();
        let mut continuation_token: Option<String> = None;
        let mut is_listed = false;

        while is_listed == false {
            let page = self
                .client
                .list_objects_v2()
                .bucket(&self.bucket)
                .prefix(&prefix)
                .set_delimiter((deep == false).then(|| "/".to_string()))
                .set_continuation_token(continuation_token.take())
                .send()
                .await
                .map_err(|error| Self::reason(&error))?;

            for common_prefix in page.common_prefixes() {
                if let Some(key) = common_prefix.prefix()
                    && key != prefix
                {
                    listing.push(self.entry(key, None, None));
                }
            }
            for object in page.contents() {
                if let Some(key) = object.key()
                    && key != prefix
                {
                    listing.push(self.entry(
                        key,
                        object.size().map(|size| size as u64),
                        object.last_modified().map(|date| date.secs()),
                    ));
                }
            }

            continuation_token = page.next_continuation_token().map(str::to_string);
            is_listed = page.is_truncated() != Some(true) || continuation_token.is_none() == true;
        }

        Ok(listing)
    }

    /// The entry of a key: a directory when the key ends with a slash — `mapS3ObjectMetadata()`.
    fn entry(&self, key: &str, file_size: Option<u64>, last_modified: Option<i64>) -> ListEntry {
        let path = self.prefixer.strip_prefix(key);

        if path.ends_with('/') == true {
            ListEntry {
                entry_type: EntryType::Directory,
                path: path.trim_end_matches('/').to_string(),
                file_size: None,
                last_modified: None,
                visibility: None,
            }
        } else {
            ListEntry {
                entry_type: EntryType::File,
                path,
                file_size,
                last_modified,
                visibility: None,
            }
        }
    }

    /// Delete the placeholder of a directory, the object whose key ends with a slash. The key is built from the
    /// prefix and the path as they were given — `deletePlaceholder()` of the PHP.
    async fn delete_placeholder(&self, path: &str) -> Result<(), FileProviderError> {
        let mut key = self.prefix.clone();

        if key.is_empty() == false {
            key.push('/');
        }
        key.push_str(path.trim_end_matches('/'));
        key.push('/');

        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map(|_| ())
            .map_err(|error| FileProviderError::s3(&Self::reason(&error)))
    }
}

impl Filesystem for S3Filesystem {
    fn file_exists<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let head = self
                .client
                .head_object()
                .bucket(&self.bucket)
                .key(self.prefixer.prefix_path(&path))
                .send()
                .await;

            match head {
                Ok(_) => Ok(true),
                Err(error) if Self::is_not_found(&error) == true => Ok(false),
                Err(_) => Err(FileProviderError::unable_to_check_file_existence(&path)),
            }
        })
    }

    /// Whether an object, or its placeholder, lies under the path.
    fn directory_exists<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let page = self
                .client
                .list_objects_v2()
                .bucket(&self.bucket)
                .prefix(self.prefixer.prefix_directory_path(&path))
                .max_keys(1)
                .delimiter("/")
                .send()
                .await
                .map_err(|_| FileProviderError::unable_to_check_directory_existence(&path))?;

            Ok(page.contents().is_empty() == false || page.common_prefixes().is_empty() == false)
        })
    }

    fn read<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let object = self
                .client
                .get_object()
                .bucket(&self.bucket)
                .key(self.prefixer.prefix_path(&path))
                .send()
                .await
                .map_err(|error| FileProviderError::unable_to_read_file(&path, &Self::reason(&error)))?;
            let contents = object
                .body
                .collect()
                .await
                .map_err(|error| FileProviderError::unable_to_read_file(&path, &error.to_string()))?;

            Ok(contents.to_vec())
        })
    }

    fn read_stream<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, FileStream> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let object = self
                .client
                .get_object()
                .bucket(&self.bucket)
                .key(self.prefixer.prefix_path(&path))
                .send()
                .await
                .map_err(|error| FileProviderError::unable_to_read_file(&path, &Self::reason(&error)))?;
            let stream: FileStream = Box::pin(object.body.into_async_read());

            Ok(stream)
        })
    }

    fn write<'a>(&'a self, path: &'a str, contents: &'a [u8], config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(self.write_to_object(path, Contents::Bytes(contents), config))
    }

    /// Write a file from a stream: in one request up to 16 MiB, in parts of 5 MiB beyond.
    fn write_stream<'a>(
        &'a self,
        path: &'a str,
        stream: &'a mut (dyn AsyncRead + Send + Unpin),
        config: FileConfig,
    ) -> FilesystemFuture<'a, ()> {
        Box::pin(self.write_to_object(path, Contents::Stream(stream), config))
    }

    fn delete<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let path = normalize_path(path)?;

            self.delete_object(&path).await
        })
    }

    /// Delete the files under a directory, then its placeholder. The placeholders of the directories under it are
    /// left, as the PHP leaves them.
    fn delete_directory<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            for entry in self.list_contents(path, true).await? {
                if entry.is_file() == true {
                    self.delete(&entry.path).await?;
                }
            }

            self.delete_placeholder(path).await
        })
    }

    /// Create the placeholder of a directory: public unless a visibility is told.
    fn create_directory<'a>(&'a self, path: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let placeholder = format!("{}/", normalize_path(path)?.trim_end_matches('/'));
            let visibility = config
                .visibility
                .or(config.directory_visibility)
                .unwrap_or(Visibility::Public);

            self.upload(&placeholder, Contents::Bytes(&[]), Some(visibility))
                .await
                .map_err(|reason| FileProviderError::unable_to_write_file(&placeholder, &reason))
        })
    }

    /// Move a file: copied, then deleted at its source.
    fn move_file<'a>(&'a self, source: &'a str, destination: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let source = normalize_path(source)?;
            let destination = normalize_path(destination)?;

            if source != destination {
                self.copy_object(&source, &destination, config)
                    .await
                    .map_err(|error| FileProviderError::unable_to_move_file_because_of(&error))?;
                self.delete_object(&source)
                    .await
                    .map_err(|error| FileProviderError::unable_to_move_file_because_of(&error))?;
            }

            Ok(())
        })
    }

    /// Copy a file, with its MIME type. The copy takes the visibility asked, the one of its source otherwise,
    /// unless `retain_visibility` is off.
    fn copy_file<'a>(&'a self, source: &'a str, destination: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let source = normalize_path(source)?;
            let destination = normalize_path(destination)?;

            self.copy_object(&source, &destination, config).await
        })
    }

    /// The MIME type set on the file when it was written.
    fn mime_type<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, String> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let head = self.head(&path, "mime_type").await?;

            head.content_type()
                .map(str::to_string)
                .ok_or_else(|| FileProviderError::unable_to_retrieve_mime_type(&path, ""))
        })
    }

    fn file_size<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, u64> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let head = self.head(&path, "file_size").await?;

            head.content_length()
                .map(|size| size as u64)
                .ok_or_else(|| FileProviderError::unable_to_retrieve_file_size(&path, ""))
        })
    }

    fn last_modified<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, i64> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let head = self.head(&path, "last_modified").await?;

            head.last_modified()
                .map(|date| date.secs())
                .ok_or_else(|| FileProviderError::unable_to_retrieve_last_modified(&path, ""))
        })
    }

    fn visibility<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, Visibility> {
        Box::pin(async move {
            let path = normalize_path(path)?;

            self.read_visibility(&path).await
        })
    }

    fn set_visibility<'a>(&'a self, path: &'a str, visibility: Visibility) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let path = normalize_path(path)?;

            self.client
                .put_object_acl()
                .bucket(&self.bucket)
                .key(self.prefixer.prefix_path(&path))
                .acl(Self::acl(Some(visibility)))
                .send()
                .await
                .map(|_| ())
                .map_err(|error| FileProviderError::unable_to_set_visibility(&path, &Self::reason(&error)))
        })
    }

    /// The entries of a directory: its files, and its directories — the ones objects lie under for a shallow
    /// listing, the ones that have a placeholder for a deep one. The visibility of an entry is not told.
    fn list_contents<'a>(&'a self, path: &'a str, recursive: bool) -> FilesystemFuture<'a, Vec<ListEntry>> {
        Box::pin(async move {
            let normalized = normalize_path(path)?;

            self.list(&normalized, recursive)
                .await
                .map_err(|reason| FileProviderError::unable_to_list_contents(path, recursive, &reason))
        })
    }
}
