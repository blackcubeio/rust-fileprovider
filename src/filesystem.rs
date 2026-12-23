//! What a filesystem answers — `Interfaces/FlysystemProviderInterface.php` of `blackcube/fileprovider`: its eighteen
//! operations, and what they take and give where the PHP passes arrays and strings: the visibility of a file, the
//! configuration of a write, an entry of a listing.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::str::FromStr;

use tokio::io::AsyncRead;

use crate::error::FileProviderError;

/// What an operation of a filesystem returns: a future, boxed so that filesystems of several kinds live under one
/// provider.
pub type FilesystemFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, FileProviderError>> + Send + 'a>>;

/// The content of a file as a stream — the resource `readStream()` returns in the PHP. Dropping it closes it.
pub type FileStream = Pin<Box<dyn AsyncRead + Send>>;

/// The visibility of a file or a directory — `League\Flysystem\Visibility`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Public,
    Private,
}

impl Visibility {
    /// `public` or `private`, as the PHP writes them.
    pub fn as_str(&self) -> &'static str {
        match self {
            Visibility::Public => "public",
            Visibility::Private => "private",
        }
    }
}

impl fmt::Display for Visibility {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.as_str())
    }
}

impl FromStr for Visibility {
    type Err = FileProviderError;

    fn from_str(visibility: &str) -> Result<Visibility, FileProviderError> {
        match visibility {
            "public" => Ok(Visibility::Public),
            "private" => Ok(Visibility::Private),
            _ => Err(FileProviderError::invalid_visibility(visibility)),
        }
    }
}

/// What a write, a directory creation, a move or a copy is told — the `array $config` of the PHP, with the keys a
/// filesystem reads: `visibility`, `directory_visibility`, `retain_visibility`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileConfig {
    /// The visibility given to the file written, moved or copied, to the directory created; left as it is when
    /// absent.
    pub visibility: Option<Visibility>,
    /// The visibility of the directories created on the way; private when absent.
    pub directory_visibility: Option<Visibility>,
    /// Whether a copy takes the visibility of its source when `visibility` is absent; `true` by default.
    pub retain_visibility: bool,
}

impl Default for FileConfig {
    fn default() -> FileConfig {
        FileConfig {
            visibility: None,
            directory_visibility: None,
            retain_visibility: true,
        }
    }
}

/// What an entry of a listing is — `StorageAttributes::TYPE_FILE` and `StorageAttributes::TYPE_DIRECTORY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryType {
    File,
    Directory,
}

impl EntryType {
    /// `file` or `dir`, as the PHP writes them.
    pub fn as_str(&self) -> &'static str {
        match self {
            EntryType::File => "file",
            EntryType::Directory => "dir",
        }
    }
}

/// An entry of a listing — `FileAttributes` and `DirectoryAttributes` of League Flysystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListEntry {
    pub entry_type: EntryType,
    /// The path, relative to the root of the filesystem.
    pub path: String,
    /// The size in bytes; absent for a directory.
    pub file_size: Option<u64>,
    /// The last modification, in seconds.
    pub last_modified: Option<i64>,
    pub visibility: Option<Visibility>,
}

impl ListEntry {
    pub fn is_file(&self) -> bool {
        self.entry_type == EntryType::File
    }

    pub fn is_dir(&self) -> bool {
        self.entry_type == EntryType::Directory
    }
}

/// A filesystem — `FlysystemProviderInterface`. A path is relative to the root of the filesystem.
pub trait Filesystem: Send + Sync {
    fn file_exists<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool>;

    fn directory_exists<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool>;

    /// Whether the path is a file or a directory.
    fn has<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, bool> {
        Box::pin(async move {
            let mut has = self.file_exists(path).await?;

            if has == false {
                has = self.directory_exists(path).await?;
            }

            Ok(has)
        })
    }

    /// The whole content of a file.
    fn read<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, Vec<u8>>;

    /// The content of a file as a stream.
    fn read_stream<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, FileStream>;

    /// Write a file: the directories on the way are created, an existing file is replaced.
    fn write<'a>(&'a self, path: &'a str, contents: &'a [u8], config: FileConfig) -> FilesystemFuture<'a, ()>;

    /// Write a file from a stream, read to its end; the stream stays to the caller.
    fn write_stream<'a>(
        &'a self,
        path: &'a str,
        stream: &'a mut (dyn AsyncRead + Send + Unpin),
        config: FileConfig,
    ) -> FilesystemFuture<'a, ()>;

    /// Delete a file; a missing file is not an error.
    fn delete<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, ()>;

    /// Delete a directory and everything in it; a missing directory is not an error.
    fn delete_directory<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, ()>;

    fn create_directory<'a>(&'a self, path: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()>;

    /// Move a file — `move()` in the PHP, a word Rust keeps for itself.
    fn move_file<'a>(&'a self, source: &'a str, destination: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()>;

    /// Copy a file — `copy()` in the PHP.
    fn copy_file<'a>(&'a self, source: &'a str, destination: &'a str, config: FileConfig) -> FilesystemFuture<'a, ()>;

    fn mime_type<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, String>;

    /// The size of a file, in bytes.
    fn file_size<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, u64>;

    /// The last modification of a file, in seconds.
    fn last_modified<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, i64>;

    fn visibility<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, Visibility>;

    fn set_visibility<'a>(&'a self, path: &'a str, visibility: Visibility) -> FilesystemFuture<'a, ()>;

    /// The entries of a directory, the ones of its subdirectories too when `recursive`.
    fn list_contents<'a>(&'a self, path: &'a str, recursive: bool) -> FilesystemFuture<'a, Vec<ListEntry>>;
}
