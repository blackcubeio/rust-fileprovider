//! A filesystem on the local disk — `Flysystem/FlysystemLocal.php` of `blackcube/fileprovider` and, behind it, the
//! `Filesystem` and the `LocalFilesystemAdapter` of League Flysystem, with the settings the PHP gives them: a file
//! is written under an exclusive lock, a symbolic link is refused by a listing, a public file is `0644` and a private
//! one `0600`, a public directory `0755` and a private one `0700`, a directory created on the way is private.
//!
//! What it answers on the edges is what was measured on the PHP (`tests/support/php-flysystem-local.json`): a
//! directory reads as an empty content, the visibility of a directory is told as the one of a file, a copy takes the
//! visibility of its source and not its permissions.

use std::fs::Metadata;
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::Path;

use tokio::fs::{self, DirBuilder, File, OpenOptions, ReadDir};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};

use crate::error::FileProviderError;
use crate::filesystem::{EntryType, FileConfig, FileStream, Filesystem, FilesystemFuture, ListEntry, Visibility};
use crate::mime_type::{SAMPLE_SIZE, content_mime_type, extension_mime_type};
use crate::path::{PathPrefixer, dirname, normalize_path};

const FILE_PUBLIC: u32 = 0o644;
const FILE_PRIVATE: u32 = 0o600;
const DIRECTORY_PUBLIC: u32 = 0o755;
const DIRECTORY_PRIVATE: u32 = 0o700;

/// What a file is written from.
enum Contents<'a> {
    Bytes(&'a [u8]),
    Stream(&'a mut (dyn AsyncRead + Send + Unpin)),
}

/// A filesystem on the local disk, under a root folder.
pub struct LocalFilesystem {
    prefixer: PathPrefixer,
}

impl LocalFilesystem {
    /// The filesystem under `path`: the folder is created, private, when it is missing. An absolute path is expected:
    /// a relative one depends on the working directory of the process.
    pub fn new(path: &str) -> Result<LocalFilesystem, FileProviderError> {
        let root = Path::new(path);
        let mut created = Ok(());

        if root.is_dir() == false {
            created = std::fs::DirBuilder::new()
                .recursive(true)
                .mode(DIRECTORY_PRIVATE)
                .create(root);
        }

        match created {
            Err(error) if root.is_dir() == false => {
                Err(FileProviderError::unable_to_create_directory(path, &error.to_string()))
            }
            _ => Ok(LocalFilesystem {
                prefixer: PathPrefixer::new(path),
            }),
        }
    }

    fn file_permissions(visibility: Visibility) -> u32 {
        match visibility {
            Visibility::Public => FILE_PUBLIC,
            Visibility::Private => FILE_PRIVATE,
        }
    }

    /// The permissions of a directory; private when no visibility is told.
    fn directory_permissions(visibility: Option<Visibility>) -> u32 {
        match visibility {
            Some(Visibility::Public) => DIRECTORY_PUBLIC,
            Some(Visibility::Private) | None => DIRECTORY_PRIVATE,
        }
    }

    /// The visibility the permissions of a file tell: private for `0600` alone.
    fn file_visibility(permissions: u32) -> Visibility {
        if permissions == FILE_PRIVATE {
            Visibility::Private
        } else {
            Visibility::Public
        }
    }

    /// The visibility the permissions of a directory tell: private for `0700` alone.
    fn directory_visibility(permissions: u32) -> Visibility {
        if permissions == DIRECTORY_PRIVATE {
            Visibility::Private
        } else {
            Visibility::Public
        }
    }

    async fn exists(location: &str) -> bool {
        fs::try_exists(location).await.unwrap_or(false)
    }

    async fn is_file(location: &str) -> bool {
        fs::metadata(location)
            .await
            .map(|metadata| metadata.is_file())
            .unwrap_or(false)
    }

    async fn is_dir(location: &str) -> bool {
        fs::metadata(location)
            .await
            .map(|metadata| metadata.is_dir())
            .unwrap_or(false)
    }

    /// The directory and the ones above it, created with the permissions given when they are missing.
    async fn ensure_directory_exists(dirname: &str, permissions: u32) -> Result<(), FileProviderError> {
        let mut ensured = Ok(());

        if Self::is_dir(dirname).await == false
            && let Err(error) = DirBuilder::new()
                .recursive(true)
                .mode(permissions)
                .create(dirname)
                .await
            && Self::is_dir(dirname).await == false
        {
            ensured = Err(FileProviderError::unable_to_create_directory(
                dirname,
                &error.to_string(),
            ));
        }

        ensured
    }

    async fn set_permissions(&self, location: &str, permissions: u32) -> Result<(), FileProviderError> {
        fs::set_permissions(location, std::fs::Permissions::from_mode(permissions))
            .await
            .map_err(|error| {
                FileProviderError::unable_to_set_visibility(&self.prefixer.strip_prefix(location), &error.to_string())
            })
    }

    /// The permissions of the visibility, the ones of a directory when the path is one.
    async fn apply_visibility(&self, path: &str, visibility: Visibility) -> Result<(), FileProviderError> {
        let location = self.prefixer.prefix_path(path);
        let permissions = if Self::is_dir(&location).await == true {
            Self::directory_permissions(Some(visibility))
        } else {
            Self::file_permissions(visibility)
        };

        self.set_permissions(&location, permissions).await
    }

    /// The visibility of a path, told from its permissions as the one of a file — a directory included.
    async fn read_visibility(&self, path: &str) -> Result<Visibility, FileProviderError> {
        let location = self.prefixer.prefix_path(path);
        let metadata = fs::metadata(&location)
            .await
            .map_err(|error| FileProviderError::unable_to_retrieve_visibility(path, &error.to_string()))?;

        Ok(Self::file_visibility(metadata.mode() & 0o777))
    }

    /// The file opened under an exclusive lock, emptied, then filled — `file_put_contents()` with `LOCK_EX`.
    async fn put_contents(location: &str, contents: Contents<'_>) -> io::Result<()> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(location)
            .await?
            .into_std()
            .await;
        let file = tokio::task::spawn_blocking(move || {
            file.lock()?;

            Ok::<std::fs::File, io::Error>(file)
        })
        .await
        .map_err(io::Error::other)??;
        let mut file = File::from_std(file);

        file.set_len(0).await?;
        match contents {
            Contents::Bytes(bytes) => file.write_all(bytes).await?,
            Contents::Stream(stream) => {
                tokio::io::copy(stream, &mut file).await?;
            }
        }
        file.flush().await
    }

    async fn write_to_file(
        &self,
        path: &str,
        contents: Contents<'_>,
        config: FileConfig,
    ) -> Result<(), FileProviderError> {
        let path = normalize_path(path)?;
        let location = self.prefixer.prefix_path(&path);

        Self::ensure_directory_exists(
            &dirname(&location),
            Self::directory_permissions(config.directory_visibility),
        )
        .await?;
        Self::put_contents(&location, contents)
            .await
            .map_err(|error| FileProviderError::unable_to_write_file(&path, &error.to_string()))?;
        if let Some(visibility) = config.visibility {
            self.apply_visibility(&path, visibility).await?;
        }

        Ok(())
    }

    /// The content of a file copied into another: its bytes, not its permissions.
    async fn copy_contents(source: &str, destination: &str) -> io::Result<()> {
        let mut reader = File::open(source).await?;

        if reader.metadata().await?.is_dir() == true {
            Err(io::Error::from(io::ErrorKind::IsADirectory))?;
        }

        let mut writer = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(destination)
            .await?;

        tokio::io::copy(&mut reader, &mut writer).await?;
        writer.flush().await
    }

    /// The first bytes of a file, the ones its type is read from.
    async fn sample(location: &str) -> io::Result<Vec<u8>> {
        let mut sample = Vec::new();

        File::open(location)
            .await?
            .take(SAMPLE_SIZE)
            .read_to_end(&mut sample)
            .await?;

        Ok(sample)
    }

    /// The entries under a directory with what the disk tells of each, a directory before what it holds; a symbolic
    /// link is an entry, never followed. An entry that vanished meanwhile is left out.
    async fn walk(location: &str, deep: bool) -> io::Result<Vec<(String, Metadata)>> {
        let mut entries = Vec::new();
        let mut directories: Vec<(String, ReadDir)> = vec![(
            location.trim_end_matches('/').to_string(),
            fs::read_dir(location).await?,
        )];

        while let Some((directory, reader)) = directories.last_mut() {
            let entry = reader.next_entry().await?;
            let directory = directory.clone();

            match entry {
                Some(entry) => {
                    let path_name = format!("{directory}/{}", entry.file_name().to_string_lossy());

                    match entry.metadata().await {
                        Ok(metadata) => {
                            if deep == true && metadata.is_dir() == true {
                                directories.push((path_name.clone(), fs::read_dir(&path_name).await?));
                            }
                            entries.push((path_name, metadata));
                        }
                        Err(error) if Self::exists(&path_name).await == true => Err(error)?,
                        Err(_) => {}
                    }
                }
                None => {
                    directories.pop();
                }
            }
        }

        Ok(entries)
    }
}

impl Filesystem for LocalFilesystem {
    fn file_exists<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool> {
        Box::pin(async move {
            let location = self.prefixer.prefix_path(&normalize_path(path)?);

            Ok(Self::is_file(&location).await)
        })
    }

    fn directory_exists<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool> {
        Box::pin(async move {
            let location = self.prefixer.prefix_path(&normalize_path(path)?);

            Ok(Self::is_dir(&location).await)
        })
    }

    /// The whole content of a file. A directory reads as an empty content, as in the PHP.
    fn read<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let location = self.prefixer.prefix_path(&path);

            match fs::read(&location).await {
                Ok(contents) => Ok(contents),
                Err(_) if Self::is_dir(&location).await == true => Ok(Vec::new()),
                Err(error) => Err(FileProviderError::unable_to_read_file(&path, &error.to_string())),
            }
        })
    }

    /// The content of a file as a stream. A directory gives an empty stream, as in the PHP.
    fn read_stream<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, FileStream> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let location = self.prefixer.prefix_path(&path);
            let stream: FileStream = if Self::is_dir(&location).await == true {
                Box::pin(tokio::io::empty())
            } else {
                Box::pin(
                    File::open(&location)
                        .await
                        .map_err(|error| FileProviderError::unable_to_read_file(&path, &error.to_string()))?,
                )
            };

            Ok(stream)
        })
    }

    fn write<'a>(&'a self, path: &'a str, contents: &'a [u8], config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(self.write_to_file(path, Contents::Bytes(contents), config))
    }

    fn write_stream<'a>(
        &'a self,
        path: &'a str,
        stream: &'a mut (dyn AsyncRead + Send + Unpin),
        config: FileConfig,
    ) -> FilesystemFuture<'a, ()> {
        Box::pin(self.write_to_file(path, Contents::Stream(stream), config))
    }

    fn delete<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let location = self.prefixer.prefix_path(&normalize_path(path)?);
            let mut deleted = Ok(());

            if Self::exists(&location).await == true
                && let Err(error) = fs::remove_file(&location).await
                && Self::exists(&location).await == true
            {
                deleted = Err(FileProviderError::unable_to_delete_file(&location, &error.to_string()));
            }

            deleted
        })
    }

    /// Delete a directory and everything in it: a symbolic link is removed, not what it points to. A path that is a
    /// file is left untouched.
    fn delete_directory<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let location = self.prefixer.prefix_path(&path);

            if Self::is_dir(&location).await == true {
                let entries = Self::walk(&location, true)
                    .await
                    .map_err(|error| FileProviderError::unable_to_delete_directory(&path, &error.to_string()))?;

                for (path_name, metadata) in entries.iter().rev() {
                    let deleted = if metadata.is_dir() == true {
                        fs::remove_dir(path_name).await
                    } else {
                        fs::remove_file(path_name).await
                    };

                    deleted.map_err(|_| {
                        FileProviderError::unable_to_delete_directory(
                            &path,
                            &format!("Unable to delete file at {path_name}"),
                        )
                    })?;
                }

                fs::remove_dir(&location)
                    .await
                    .map_err(|error| FileProviderError::unable_to_delete_directory(&path, &error.to_string()))?;
            }

            Ok(())
        })
    }

    /// Create a directory and the ones above it; an existing directory takes the permissions asked.
    fn create_directory<'a>(&'a self, path: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let location = self.prefixer.prefix_path(&path);
            let permissions = Self::directory_permissions(config.visibility.or(config.directory_visibility));

            if Self::is_dir(&location).await == true {
                self.set_permissions(&location, permissions).await?;
            } else {
                DirBuilder::new()
                    .recursive(true)
                    .mode(permissions)
                    .create(&location)
                    .await
                    .map_err(|error| FileProviderError::unable_to_create_directory(&path, &error.to_string()))?;
            }

            Ok(())
        })
    }

    /// Move a file, or a directory with what it holds; a file at the destination is replaced.
    fn move_file<'a>(&'a self, source: &'a str, destination: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let source = normalize_path(source)?;
            let destination = normalize_path(destination)?;
            let source_path = self.prefixer.prefix_path(&source);
            let destination_path = self.prefixer.prefix_path(&destination);

            Self::ensure_directory_exists(
                &dirname(&destination_path),
                Self::directory_permissions(config.directory_visibility),
            )
            .await?;
            fs::rename(&source_path, &destination_path)
                .await
                .map_err(|error| FileProviderError::unable_to_move_file(&source, &destination, &error.to_string()))?;
            if let Some(visibility) = config.visibility {
                self.apply_visibility(&destination, visibility).await?;
            }

            Ok(())
        })
    }

    /// Copy a file; a file at the destination is replaced. The copy takes the visibility asked, the one of its source
    /// otherwise, unless `retain_visibility` is off.
    fn copy_file<'a>(&'a self, source: &'a str, destination: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let source = normalize_path(source)?;
            let destination = normalize_path(destination)?;
            let source_path = self.prefixer.prefix_path(&source);
            let destination_path = self.prefixer.prefix_path(&destination);

            Self::ensure_directory_exists(
                &dirname(&destination_path),
                Self::directory_permissions(config.directory_visibility),
            )
            .await?;
            if source_path != destination_path {
                Self::copy_contents(&source_path, &destination_path)
                    .await
                    .map_err(|error| {
                        FileProviderError::unable_to_copy_file(&source, &destination, &error.to_string())
                    })?;
            }

            let visibility = match config.visibility {
                Some(visibility) => Some(visibility),
                None if config.retain_visibility == true => Some(self.read_visibility(&source).await?),
                None => None,
            };

            if let Some(visibility) = visibility {
                self.apply_visibility(&destination, visibility).await?;
            }

            Ok(())
        })
    }

    /// The MIME type of a file: told by its content first, by its extension when the content tells nothing; an error
    /// when neither tells.
    fn mime_type<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, String> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let location = self.prefixer.prefix_path(&path);

            if Self::is_file(&location).await == true {
                let sample = Self::sample(&location).await.unwrap_or_default();

                content_mime_type(&sample)
                    .or_else(|| extension_mime_type(&location))
                    .map(str::to_string)
                    .ok_or_else(|| FileProviderError::unable_to_retrieve_mime_type(&path, ""))
            } else {
                Err(FileProviderError::unable_to_retrieve_mime_type(
                    &location,
                    "No such file exists.",
                ))
            }
        })
    }

    fn file_size<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, u64> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let location = self.prefixer.prefix_path(&path);

            match fs::metadata(&location).await {
                Ok(metadata) if metadata.is_file() == true => Ok(metadata.len()),
                _ => Err(FileProviderError::unable_to_retrieve_file_size(&path, "")),
            }
        })
    }

    fn last_modified<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, i64> {
        Box::pin(async move {
            let path = normalize_path(path)?;
            let location = self.prefixer.prefix_path(&path);
            let metadata = fs::metadata(&location)
                .await
                .map_err(|error| FileProviderError::unable_to_retrieve_last_modified(&path, &error.to_string()))?;

            Ok(metadata.mtime())
        })
    }

    /// The visibility of a path. A directory is told as a file is: `public`, whatever its permissions.
    fn visibility<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, Visibility> {
        Box::pin(async move {
            let path = normalize_path(path)?;

            self.read_visibility(&path).await
        })
    }

    fn set_visibility<'a>(&'a self, path: &'a str, visibility: Visibility) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let path = normalize_path(path)?;

            self.apply_visibility(&path, visibility).await
        })
    }

    /// The entries of a directory, in the order the disk gives them; a missing directory or a file lists nothing, a
    /// symbolic link is an error.
    fn list_contents<'a>(&'a self, path: &'a str, recursive: bool) -> FilesystemFuture<'a, Vec<ListEntry>> {
        Box::pin(async move {
            let location = self.prefixer.prefix_path(&normalize_path(path)?);
            let mut listing = Vec::new();

            if Self::is_dir(&location).await == true {
                let entries = Self::walk(&location, recursive)
                    .await
                    .map_err(|error| FileProviderError::unable_to_list_contents(path, recursive, &error.to_string()))?;

                for (path_name, metadata) in entries {
                    if metadata.is_symlink() == true {
                        Err(FileProviderError::unable_to_list_contents(
                            path,
                            recursive,
                            &format!("Unsupported symbolic link encountered at location {path_name}"),
                        ))?;
                    }

                    let is_directory = metadata.is_dir();
                    let permissions = metadata.mode() & 0o7777;

                    listing.push(ListEntry {
                        entry_type: if is_directory == true {
                            EntryType::Directory
                        } else {
                            EntryType::File
                        },
                        path: self.prefixer.strip_prefix(&path_name),
                        file_size: (is_directory == false).then_some(metadata.len()),
                        last_modified: Some(metadata.mtime()),
                        visibility: Some(if is_directory == true {
                            Self::directory_visibility(permissions)
                        } else {
                            Self::file_visibility(permissions)
                        }),
                    });
                }
            }

            Ok(listing)
        })
    }
}
