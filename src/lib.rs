//! FILEPROVIDER — the port of `blackcube/fileprovider`: several filesystems under aliases, one API to read, write,
//! list, move and copy, from one filesystem to another included. Where the PHP wraps League Flysystem, the
//! filesystems are written here, each answering as its PHP twin was measured to answer.
//!   - [`Filesystem`], the eighteen operations a filesystem answers, asynchronous (tokio); [`FileConfig`], what a
//!     write is told; [`Visibility`]; [`ListEntry`], an entry of a listing; [`FileStream`], a content as a stream;
//!   - [`LocalFilesystem`], a filesystem on the local disk, under a root folder;
//!   - `S3Filesystem`, a filesystem on an S3 or an S3-compatible store (MinIO), under a prefix of a bucket, and
//!     `S3FilesystemOptions`, what it is built from — with the feature `s3`;
//!   - [`FileProvider`], the filesystems under their aliases (`@blfs`, `@bltmp`…): a path carries its alias and the
//!     operation goes to the filesystem that serves it; [`FileProviderOptions`] and [`FilesystemConfig`], what it is
//!     built from. A provider also carries an image stack — `scale`, `cover`, `pad`, `crop`, `rotate`, `flip`,
//!     `grayscale`, `blur`, `watermark`, `quality`, `format` — applied to the images it reads and writes;
//!   - [`ImageManagerFactory`] and [`ImageDriver`], the driver that renders the images, told by the environment
//!     variable `FILESYSTEM_IMAGE_DRIVER`: `image` by default, JPEG, PNG, GIF and WebP in Rust alone, rendered as
//!     the GD driver of the PHP renders them — with the feature `image`, a default one;
//!   - [`CacheFile`], the URL of a file derived from a stored one — an image scaled, covered, turned…, the thumbnail
//!     of any file —, written once in a cache folder under the name the PHP gives it, and the content of an SVG to
//!     put inline in a page, attributes set on its root as libxml writes them; [`CacheFileOptions`], what it is
//!     built from;
//!   - [`normalize_path`], the path as a filesystem takes it;
//!   - [`FileProviderError`], what is refused, under the names and with the messages of the PHP.

mod cache_file;
mod error;
mod extension_mime_types;
mod file_provider;
mod filesystem;
mod filetype_icons;
#[cfg(feature = "image")]
mod gd_image;
#[cfg(feature = "image")]
mod html_color_names;
#[cfg(feature = "image")]
mod image_color;
#[cfg(feature = "image")]
mod image_driver;
#[cfg(feature = "image")]
mod image_geometry;
mod image_manager_factory;
mod image_processor;
mod local_filesystem;
mod mime_type;
mod other_characters;
mod path;
#[cfg(feature = "s3")]
mod s3_filesystem;
mod svg_serializer;
mod xml_name_characters;

pub use cache_file::{CacheFile, CacheFileOptions};
pub use error::FileProviderError;
pub use file_provider::{FileProvider, FileProviderOptions, FilesystemConfig};
pub use filesystem::{EntryType, FileConfig, FileStream, Filesystem, FilesystemFuture, ListEntry, Visibility};
pub use image_manager_factory::{ImageDriver, ImageManagerFactory};
pub use local_filesystem::LocalFilesystem;
pub use path::normalize_path;
#[cfg(feature = "s3")]
pub use s3_filesystem::{S3Filesystem, S3FilesystemOptions};
