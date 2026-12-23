//! Several filesystems under aliases — `FileProvider.php` of `blackcube/fileprovider`. A path carries its alias as a
//! prefix (`@blfs/contents/12/photo.jpg`, `@bltmp/upload.jpg`) and the operation goes to the filesystem that serves
//! it; a path without a known alias goes to the default filesystem. A move or a copy from one filesystem to another
//! goes through a stream.

use std::sync::Arc;

use tokio::io::AsyncRead;

use crate::error::FileProviderError;
use crate::filesystem::{FileConfig, FileStream, Filesystem, FilesystemFuture, ListEntry, Visibility};
use crate::local_filesystem::LocalFilesystem;
#[cfg(feature = "s3")]
use crate::s3_filesystem::{S3Filesystem, S3FilesystemOptions};

/// A filesystem to build — the `match ($fsConfig['type'])` of the constructor of the PHP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilesystemConfig {
    /// A folder of the local disk; `path` is absolute.
    Local { path: String },
    /// A bucket of an S3 or of an S3-compatible store, under a prefix.
    #[cfg(feature = "s3")]
    S3(S3FilesystemOptions),
}

/// What the application tells the provider — the arguments of the constructor of the PHP: the filesystems to build
/// by alias, in their order, the default alias and the temporary alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileProviderOptions {
    pub filesystems: Vec<(String, FilesystemConfig)>,
    /// The alias a file is stored under when its path names none; `@blfs` by default.
    pub default_alias: String,
    /// The alias of the temporary filesystem; `@bltmp` by default.
    pub temp_alias: String,
}

impl Default for FileProviderOptions {
    fn default() -> FileProviderOptions {
        FileProviderOptions {
            filesystems: Vec::new(),
            default_alias: FileProvider::ALIAS_FS.to_string(),
            temp_alias: FileProvider::ALIAS_TMP.to_string(),
        }
    }
}

/// Multi-filesystem manager with alias support.
///
/// Manages multiple filesystems with alias prefixes (`@bltmp`, `@blfs`, etc.) and routes the operations of
/// [`Filesystem`] to the appropriate filesystem based on the path prefix. A clone shares the filesystems of its
/// original.
#[derive(Clone)]
pub struct FileProvider {
    /// The filesystems by alias, in their order of registration.
    filesystems: Vec<(String, Arc<dyn Filesystem>)>,
    default_alias: String,
    temp_alias: String,
}

impl FileProvider {
    pub const ALIAS_TMP: &'static str = "@bltmp";
    pub const ALIAS_FS: &'static str = "@blfs";

    pub fn new(options: FileProviderOptions) -> Result<FileProvider, FileProviderError> {
        let mut provider = FileProvider {
            filesystems: Vec::new(),
            default_alias: options.default_alias,
            temp_alias: options.temp_alias,
        };

        for (alias, config) in options.filesystems {
            let filesystem: Arc<dyn Filesystem> = match config {
                FilesystemConfig::Local { path } => Arc::new(LocalFilesystem::new(&path)?),
                #[cfg(feature = "s3")]
                FilesystemConfig::S3(options) => Arc::new(S3Filesystem::new(options)?),
            };

            provider.add_filesystem(&alias, filesystem);
        }

        Ok(provider)
    }

    /// Register a filesystem with an alias; an alias already registered keeps its place and takes the filesystem.
    pub fn add_filesystem(&mut self, alias: &str, filesystem: Arc<dyn Filesystem>) -> &mut FileProvider {
        match self.filesystems.iter_mut().find(|(known, _)| known == alias) {
            Some(registered) => registered.1 = filesystem,
            None => self.filesystems.push((alias.to_string(), filesystem)),
        }

        self
    }

    /// Get a filesystem by its alias.
    pub fn get_filesystem(&self, alias: &str) -> Result<Arc<dyn Filesystem>, FileProviderError> {
        self.filesystems
            .iter()
            .find(|(known, _)| known == alias)
            .map(|(_, filesystem)| Arc::clone(filesystem))
            .ok_or_else(|| FileProviderError::unknown_filesystem(alias))
    }

    /// Check if a filesystem exists for the given alias.
    pub fn has_filesystem(&self, alias: &str) -> bool {
        self.filesystems.iter().any(|(known, _)| known == alias)
    }

    /// Default alias used to store a file when none is specified.
    pub fn get_default_alias(&self) -> &str {
        &self.default_alias
    }

    /// Alias of the temporary filesystem (resumable uploads land there).
    pub fn get_temp_alias(&self) -> &str {
        &self.temp_alias
    }

    /// Get the registered filesystem aliases, the temporary one included when `with_tmp`.
    pub fn get_aliases(&self, with_tmp: bool) -> Vec<String> {
        self.filesystems
            .iter()
            .map(|(alias, _)| alias)
            .filter(|alias| with_tmp == true || **alias != self.temp_alias)
            .cloned()
            .collect()
    }

    /// Extract `(alias, relative_path)` from a path: the first registered alias the path belongs to, the default
    /// alias and the untouched path when it belongs to none.
    pub fn extract_paths(&self, path: &str) -> (String, String) {
        let mut paths = None;

        for (alias, _) in &self.filesystems {
            if paths.is_none() == true && path.starts_with(&format!("{alias}/")) == true {
                paths = Some((alias.clone(), path[alias.len() + 1..].to_string()));
            } else if paths.is_none() == true && path == alias {
                paths = Some((alias.clone(), String::new()));
            }
        }

        paths.unwrap_or_else(|| (self.default_alias.clone(), path.to_string()))
    }

    /// Check if the path prefix is handled by this provider.
    pub fn can_handle(&self, path: &str) -> bool {
        self.filesystems
            .iter()
            .any(|(alias, _)| path.starts_with(&format!("{alias}/")) == true || path == alias)
    }

    pub fn is_temp_path(&self, path: &str) -> bool {
        path.starts_with(&format!("{}/", self.temp_alias))
    }

    /// Get the filesystem and relative path for a given path.
    fn find_path_filesystem(&self, path: &str) -> Result<(Arc<dyn Filesystem>, String), FileProviderError> {
        if self.filesystems.is_empty() == true {
            Err(FileProviderError::no_filesystems())
        } else {
            let (alias, relative_path) = self.extract_paths(path);

            Ok((self.get_filesystem(&alias)?, relative_path))
        }
    }
}

impl Filesystem for FileProvider {
    fn file_exists<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.file_exists(&relative_path).await
        })
    }

    fn directory_exists<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.directory_exists(&relative_path).await
        })
    }

    fn has<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.has(&relative_path).await
        })
    }

    fn read<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.read(&relative_path).await
        })
    }

    fn read_stream<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, FileStream> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.read_stream(&relative_path).await
        })
    }

    fn write<'a>(&'a self, path: &'a str, contents: &'a [u8], config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.write(&relative_path, contents, config).await
        })
    }

    fn write_stream<'a>(
        &'a self,
        path: &'a str,
        stream: &'a mut (dyn AsyncRead + Send + Unpin),
        config: FileConfig,
    ) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.write_stream(&relative_path, stream, config).await
        })
    }

    fn delete<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.delete(&relative_path).await
        })
    }

    fn delete_directory<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.delete_directory(&relative_path).await
        })
    }

    fn create_directory<'a>(&'a self, path: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.create_directory(&relative_path, config).await
        })
    }

    /// Move a file, potentially across filesystems: there, written from a stream then deleted at its source.
    fn move_file<'a>(&'a self, source: &'a str, destination: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let (source_filesystem, source_path) = self.find_path_filesystem(source)?;
            let (destination_filesystem, destination_path) = self.find_path_filesystem(destination)?;

            if Arc::ptr_eq(&source_filesystem, &destination_filesystem) == true {
                source_filesystem
                    .move_file(&source_path, &destination_path, config)
                    .await
            } else {
                let mut stream = source_filesystem.read_stream(&source_path).await?;

                destination_filesystem
                    .write_stream(&destination_path, &mut stream, config)
                    .await?;
                drop(stream);
                source_filesystem.delete(&source_path).await
            }
        })
    }

    /// Copy a file, potentially across filesystems: there, written from a stream.
    fn copy_file<'a>(&'a self, source: &'a str, destination: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let (source_filesystem, source_path) = self.find_path_filesystem(source)?;
            let (destination_filesystem, destination_path) = self.find_path_filesystem(destination)?;

            if Arc::ptr_eq(&source_filesystem, &destination_filesystem) == true {
                source_filesystem
                    .copy_file(&source_path, &destination_path, config)
                    .await
            } else {
                let mut stream = source_filesystem.read_stream(&source_path).await?;

                destination_filesystem
                    .write_stream(&destination_path, &mut stream, config)
                    .await
            }
        })
    }

    fn mime_type<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, String> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.mime_type(&relative_path).await
        })
    }

    fn file_size<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, u64> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.file_size(&relative_path).await
        })
    }

    fn last_modified<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, i64> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.last_modified(&relative_path).await
        })
    }

    fn visibility<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, Visibility> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.visibility(&relative_path).await
        })
    }

    fn set_visibility<'a>(&'a self, path: &'a str, visibility: Visibility) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.set_visibility(&relative_path, visibility).await
        })
    }

    fn list_contents<'a>(&'a self, path: &'a str, recursive: bool) -> FilesystemFuture<'a, Vec<ListEntry>> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;

            filesystem.list_contents(&relative_path, recursive).await
        })
    }
}
