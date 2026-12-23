//! FILEPROVIDER — the port of `blackcube/fileprovider`: several filesystems under aliases, one API to read, write,
//! list, move and copy, from one filesystem to another included. Where the PHP wraps League Flysystem, the
//! filesystems are written here, each answering as its PHP twin was measured to answer.
//!   - [`Filesystem`], the eighteen operations a filesystem answers, asynchronous (tokio); [`FileConfig`], what a
//!     write is told; [`Visibility`]; [`ListEntry`], an entry of a listing; [`FileStream`], a content as a stream;
//!   - [`LocalFilesystem`], a filesystem on the local disk, under a root folder;
//!   - [`FileProvider`], the filesystems under their aliases (`@blfs`, `@bltmp`…): a path carries its alias and the
//!     operation goes to the filesystem that serves it; [`FileProviderOptions`] and [`FilesystemConfig`], what it is
//!     built from;
//!   - [`normalize_path`], the path as a filesystem takes it;
//!   - [`FileProviderError`], what is refused, under the names and with the messages of the PHP.

mod error;
mod extension_mime_types;
mod file_provider;
mod filesystem;
mod local_filesystem;
mod mime_type;
mod other_characters;
mod path;

pub use error::FileProviderError;
pub use file_provider::{FileProvider, FileProviderOptions, FilesystemConfig};
pub use filesystem::{EntryType, FileConfig, FileStream, Filesystem, FilesystemFuture, ListEntry, Visibility};
pub use local_filesystem::LocalFilesystem;
pub use path::normalize_path;
