//! Several filesystems under aliases — `FileProvider.php` of `blackcube/fileprovider`. A path carries its alias as a
//! prefix (`@blfs/contents/12/photo.jpg`, `@bltmp/upload.jpg`) and the operation goes to the filesystem that serves
//! it; a path without a known alias goes to the default filesystem. A move or a copy from one filesystem to another
//! goes through a stream.
//!
//! A provider also carries an image stack: `scale()`, `cover()`, `pad()`, `watermark()`, `crop()`, `rotate()`,
//! `flip()`, `grayscale()`, `blur()`, `quality()` and `format()` each give a clone of the provider with one more
//! thing to do to the images it reads and writes. A content that is not an image goes through untouched.

use std::io::Cursor;
use std::sync::Arc;

use tokio::io::{AsyncRead, AsyncReadExt};

use crate::error::FileProviderError;
use crate::filesystem::{FileConfig, FileStream, Filesystem, FilesystemFuture, ListEntry, Visibility};
use crate::image_manager_factory::{ImageDriver, ImageManagerFactory};
use crate::image_processor::{ImageStack, Processor, detect_mime_type_from_path};
use crate::local_filesystem::LocalFilesystem;
use crate::mime_type::content_mime_type;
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
///
/// The image methods (`scale`, `cover`, `pad`, `watermark`, `crop`, `rotate`, `flip`, `grayscale`, `blur`,
/// `quality`, `format`) each return a clone that applies one more operation to the images it reads and writes, in
/// the order they were asked; the provider they are called on is left as it was.
#[derive(Clone)]
pub struct FileProvider {
    /// The filesystems by alias, in their order of registration.
    filesystems: Vec<(String, Arc<dyn Filesystem>)>,
    default_alias: String,
    temp_alias: String,
    /// The driver that renders the images; without one, every content goes through untouched.
    image_driver: Option<ImageDriver>,
    /// What this provider does to the images it reads and writes.
    stack: ImageStack,
}

impl FileProvider {
    pub const ALIAS_TMP: &'static str = "@bltmp";
    pub const ALIAS_FS: &'static str = "@blfs";

    /// The image driver is the one the environment variable `FILESYSTEM_IMAGE_DRIVER` tells, `image` without it;
    /// a name that is not known, or a driver this build does not hold, is refused.
    pub fn new(options: FileProviderOptions) -> Result<FileProvider, FileProviderError> {
        let mut provider = FileProvider {
            filesystems: Vec::new(),
            default_alias: options.default_alias,
            temp_alias: options.temp_alias,
            image_driver: ImageManagerFactory::create(None)?,
            stack: ImageStack::default(),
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

    /// Tell the image driver by its name — the `$imageDriver` of the constructor of the PHP; without a name, the
    /// one the environment tells. A name that is not known, or a driver this build does not hold, is refused.
    pub fn set_image_driver(&mut self, driver: Option<&str>) -> Result<&mut FileProvider, FileProviderError> {
        self.image_driver = ImageManagerFactory::create(driver)?;

        Ok(self)
    }

    /// The driver that renders the images, `None` when the build holds none.
    pub fn get_image_driver(&self) -> Option<ImageDriver> {
        self.image_driver
    }

    /// Scale the image to a width, to a height, or inside both, its proportions kept. In the PHP, `$height` is
    /// `null` by default.
    pub fn scale(&self, width: Option<u32>, height: Option<u32>) -> FileProvider {
        self.with_processor(Processor::Scale { width, height })
    }

    /// Fill a width and a height with the image: scaled, then cropped at its center.
    pub fn cover(&self, width: u32, height: u32) -> FileProvider {
        self.with_processor(Processor::Cover { width, height })
    }

    /// Fit the whole image inside a width and a height, at their center, on a background: a colour in hexadecimal
    /// (`#rgb`, `#rrggbb`, with an alpha or not), `rgb()`, `rgba()`, an HTML name or `transparent`. In the PHP,
    /// `$background` is `'#000000'` by default.
    pub fn pad(&self, width: u32, height: u32, background: &str) -> FileProvider {
        self.with_processor(Processor::Pad {
            width,
            height,
            background: background.to_string(),
        })
    }

    /// Lay an image over the image: `image` is the path of a file of the local disk, `position` a named position
    /// (`top-left`, `top`, `top-right`, `left`, `center`, `right`, `bottom-left`, `bottom`, `bottom-right`),
    /// `padding` its distance in pixels to the edges the position names. In the PHP, `$position` is
    /// `'bottom-right'` and `$padding` is `10` by default.
    pub fn watermark(&self, image: &str, position: &str, padding: i64) -> FileProvider {
        self.with_processor(Processor::Watermark {
            image: image.to_string(),
            position: position.to_string(),
            padding,
        })
    }

    /// Cut a width and a height out of the image from the offset `(x, y)`; without `x`, the same as
    /// [`FileProvider::cover`]. In the PHP, `$x` and `$y` are `null` by default.
    pub fn crop(&self, width: u32, height: u32, x: Option<i64>, y: Option<i64>) -> FileProvider {
        self.with_processor(Processor::Crop { width, height, x, y })
    }

    /// Turn the image counter-clockwise by an angle in degrees.
    pub fn rotate(&self, angle: f64) -> FileProvider {
        self.with_processor(Processor::Rotate { angle })
    }

    /// Mirror the image: `horizontal` swaps its left and its right, any other direction its top and its bottom. In
    /// the PHP, `$direction` is `'horizontal'` by default.
    pub fn flip(&self, direction: &str) -> FileProvider {
        self.with_processor(Processor::Flip {
            direction: direction.to_string(),
        })
    }

    /// The quality the image is encoded at; the first one told is the one kept. `90` when none is told.
    pub fn quality(&self, quality: i64) -> FileProvider {
        let mut clone = self.clone();

        clone.stack.quality.get_or_insert(quality);

        clone
    }

    /// The format the image is encoded in (`jpg`, `png`, `gif`, `webp`); the first one told is the one kept. The
    /// format of the source when none is told, JPEG for a format that is not known.
    pub fn format(&self, format: &str) -> FileProvider {
        let mut clone = self.clone();

        clone.stack.format.get_or_insert_with(|| format.to_string());

        clone
    }

    /// Turn the image to shades of gray.
    pub fn grayscale(&self) -> FileProvider {
        self.with_processor(Processor::Grayscale)
    }

    /// Blur the image, `amount` times. In the PHP, `$amount` is `5` by default.
    pub fn blur(&self, amount: i64) -> FileProvider {
        self.with_processor(Processor::Blur { amount })
    }

    /// A clone of the provider with one more operation on its stack.
    fn with_processor(&self, processor: Processor) -> FileProvider {
        let mut clone = self.clone();

        clone.stack.processors.push(processor);

        clone
    }

    /// `applyProcessors()`: the content once the stack is applied to it, the content itself when it is not an
    /// image the driver reads. The rendering leaves the asynchronous threads.
    async fn apply_processors(&self, contents: Vec<u8>, mime_type: &str) -> Result<Vec<u8>, FileProviderError> {
        match self.image_driver {
            Some(driver) if self.stack.is_processable(driver, mime_type) == true => {
                let stack = self.stack.clone();
                let mime_type = mime_type.to_string();

                tokio::task::spawn_blocking(move || stack.apply(driver, contents, &mime_type))
                    .await
                    .map_err(|error| FileProviderError::encoder(&error.to_string()))?
            }
            _ => Ok(contents),
        }
    }

    /// Whether the stack is to be applied to a content of this MIME type.
    fn is_processable(&self, mime_type: &str) -> bool {
        self.image_driver
            .is_some_and(|driver| self.stack.is_processable(driver, mime_type))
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

    /// The content of a file; an image comes out as the stack of the provider renders it, its MIME type the one
    /// its filesystem tells.
    fn read<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;
            let contents = filesystem.read(&relative_path).await?;

            if self.stack.has_processing() == true {
                let mime_type = filesystem.mime_type(&relative_path).await?;

                self.apply_processors(contents, &mime_type).await
            } else {
                Ok(contents)
            }
        })
    }

    /// The content of a file as a stream; an image is read whole, rendered, and comes out as a stream of the
    /// result.
    fn read_stream<'a>(&'a self, path: &'a str) -> FilesystemFuture<'a, FileStream> {
        Box::pin(async move {
            let (filesystem, relative_path) = self.find_path_filesystem(path)?;
            let mut stream = filesystem.read_stream(&relative_path).await?;

            if self.stack.has_processing() == true {
                let mime_type = filesystem.mime_type(&relative_path).await?;

                if self.is_processable(&mime_type) == true {
                    let mut contents = Vec::new();

                    stream
                        .read_to_end(&mut contents)
                        .await
                        .map_err(|error| FileProviderError::unable_to_read_file(path, &error.to_string()))?;
                    stream = Box::pin(Cursor::new(self.apply_processors(contents, &mime_type).await?));
                }
            }

            Ok(stream)
        })
    }

    /// Write a content; an image is rendered by the stack of the provider first, its MIME type the one its
    /// content tells, the one of its extension when the content tells none.
    fn write<'a>(&'a self, path: &'a str, contents: &'a [u8], config: FileConfig) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            if self.stack.has_processing() == true {
                let mime_type = content_mime_type(contents).unwrap_or_else(|| detect_mime_type_from_path(path));
                let processed = self.apply_processors(contents.to_vec(), mime_type).await?;
                let (filesystem, relative_path) = self.find_path_filesystem(path)?;

                filesystem.write(&relative_path, &processed, config).await
            } else {
                let (filesystem, relative_path) = self.find_path_filesystem(path)?;

                filesystem.write(&relative_path, contents, config).await
            }
        })
    }

    /// Write a stream; an image — by the extension of its path — is read whole and rendered by the stack of the
    /// provider first.
    fn write_stream<'a>(
        &'a self,
        path: &'a str,
        stream: &'a mut (dyn AsyncRead + Send + Unpin),
        config: FileConfig,
    ) -> FilesystemFuture<'a, ()> {
        Box::pin(async move {
            let mime_type = detect_mime_type_from_path(path);

            if self.is_processable(mime_type) == true {
                let mut contents = Vec::new();

                stream
                    .read_to_end(&mut contents)
                    .await
                    .map_err(|error| FileProviderError::unable_to_write_file(path, &error.to_string()))?;

                let mut processed = Cursor::new(self.apply_processors(contents, mime_type).await?);
                let (filesystem, relative_path) = self.find_path_filesystem(path)?;

                filesystem.write_stream(&relative_path, &mut processed, config).await
            } else {
                let (filesystem, relative_path) = self.find_path_filesystem(path)?;

                filesystem.write_stream(&relative_path, stream, config).await
            }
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
