//! The URL of a file derived from a stored one, written once in a cache folder — `CacheFile.php` of
//! `blackcube/fileprovider`. A `CacheFile` is built once, with the provider, the folder of the cache and the URL it is
//! served at; `from()` gives a clone for a stored file, each image method a clone with one more thing to do to it, and
//! `get_url()` writes the derived file when the cache does not hold it yet.
//!
//! The name of a derived file is the one the PHP gives for the same calls: `<folder>/<name>-<hash>.<extension>`, the
//! hash being the first characters of the SHA-1 of the relative path followed by the tokens of the calls.
//!
//! `svg()` gives the content of a stored SVG to put inline in a page, its options set as attributes of its root.

use std::future::Future;

use blackcube_php_compat::php_float;
use md5::Md5;
use sha1::{Digest, Sha1};
use tokio::fs::{self, DirBuilder};

use crate::error::FileProviderError;
use crate::file_provider::FileProvider;
use crate::filesystem::Filesystem;
use crate::filetype_icons::extension_icon;
use crate::svg_serializer;

const HASH_LENGTH: usize = 6;

const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "avif"];

const SVG_EXTENSIONS: [&str; 1] = ["svg"];

/// The extension of a file type icon, the one of the thumbnail of a file that is neither an image nor an SVG.
const ICON_EXTENSION: &str = "png";

/// The mode the folders of the cache are created with, the umask applied.
const CACHE_DIRECTORY_MODE: u32 = 0o775;

/// What a [`CacheFile`] is built from — the arguments of the constructor of the PHP, its aliases left out: the folder
/// and the URL are given as they are.
#[derive(Clone)]
pub struct CacheFileOptions {
    pub file_provider: FileProvider,
    /// The folder the derived files are written in; without it, asking for a derived file is refused.
    pub cache_path: Option<String>,
    /// The URL the folder of the cache is served at; without it, asking for a derived file is refused.
    pub cache_url: Option<String>,
}

/// Fluent file/image helper with filesystem caching.
///
/// The configured instance is kept by the application; [`CacheFile::from`] and every image method return a clone,
/// the instance they are called on is left as it was.
#[derive(Clone)]
pub struct CacheFile {
    file_provider: FileProvider,
    cache_path: Option<String>,
    cache_url: Option<String>,
    path: Option<String>,
    /// The tokens of the calls, in their order: with the relative path, what the name of the derived file is hashed
    /// from.
    ops_hash: String,
    processed_provider: FileProvider,
    thumbnail_width: Option<u32>,
    thumbnail_height: Option<u32>,
}

impl CacheFile {
    pub fn new(options: CacheFileOptions) -> CacheFile {
        CacheFile {
            processed_provider: options.file_provider.clone(),
            file_provider: options.file_provider,
            cache_path: options.cache_path,
            cache_url: options.cache_url,
            path: None,
            ops_hash: String::new(),
            thumbnail_width: None,
            thumbnail_height: None,
        }
    }

    /// The icon of a file type, a PNG: the one of the extension, the generic one — `file` — when the extension has
    /// none. The icons are the ones of the folder `CacheFile::FILETYPE_ICONS_PATH` of the PHP, held in the build:
    /// the ones [`CacheFile::thumbnail`] gives for a file that is neither an image nor an SVG.
    ///
    /// The extension is told as the icons are named: in lower case, without a dot.
    pub fn filetype_icon(extension: &str) -> &'static [u8] {
        extension_icon(extension)
    }

    /// A clone for a stored file, nothing stacked on it.
    pub fn from(&self, path: &str) -> CacheFile {
        let mut clone = self.clone();

        clone.path = Some(path.to_string());
        clone.ops_hash = String::new();
        clone.processed_provider = clone.file_provider.clone();
        clone.thumbnail_width = None;
        clone.thumbnail_height = None;

        clone
    }

    /// In the PHP, `$height` is `null` by default.
    pub fn scale(&self, width: Option<u32>, height: Option<u32>) -> CacheFile {
        self.with_processing(
            self.processed_provider.scale(width, height),
            &format!("|scale-{}x{}", width.unwrap_or(0), height.unwrap_or(0)),
        )
    }

    pub fn cover(&self, width: u32, height: u32) -> CacheFile {
        self.with_processing(
            self.processed_provider.cover(width, height),
            &format!("|cover-{width}x{height}"),
        )
    }

    /// In the PHP, `$background` is `'#000000'` by default.
    pub fn pad(&self, width: u32, height: u32, background: &str) -> CacheFile {
        self.with_processing(
            self.processed_provider.pad(width, height, background),
            &format!("|pad-{width}x{height}-{background}"),
        )
    }

    /// In the PHP, `$x` and `$y` are `null` by default.
    pub fn crop(&self, width: u32, height: u32, x: Option<i64>, y: Option<i64>) -> CacheFile {
        let zone = match x {
            Some(x) => format!("-{x},{}", y.map(|y| y.to_string()).unwrap_or_default()),
            None => String::new(),
        };

        self.with_processing(
            self.processed_provider.crop(width, height, x, y),
            &format!("|crop-{width}x{height}{zone}"),
        )
    }

    /// The angle goes in the name of the derived file as the PHP writes a float (`90`, `12.5`, `1.0E+25`).
    pub fn rotate(&self, angle: f64) -> CacheFile {
        self.with_processing(
            self.processed_provider.rotate(angle),
            &format!("|rotate-{}", php_float(angle)),
        )
    }

    /// In the PHP, `$direction` is `'horizontal'` by default.
    pub fn flip(&self, direction: &str) -> CacheFile {
        self.with_processing(self.processed_provider.flip(direction), &format!("|flip-{direction}"))
    }

    pub fn grayscale(&self) -> CacheFile {
        self.with_processing(self.processed_provider.grayscale(), "|grayscale")
    }

    /// In the PHP, `$amount` is `5` by default.
    pub fn blur(&self, amount: i64) -> CacheFile {
        self.with_processing(self.processed_provider.blur(amount), &format!("|blur-{amount}"))
    }

    /// `image` is the path of a file of the local disk: its MD5, not the one of its content, goes in the name of the
    /// derived file. In the PHP, `$position` is `'bottom-right'` and `$padding` is `10` by default.
    pub fn watermark(&self, image: &str, position: &str, padding: i64) -> CacheFile {
        self.with_processing(
            self.processed_provider.watermark(image, position, padding),
            &format!(
                "|watermark-{}-{position}-{padding}",
                hexadecimal(Md5::digest(image.as_bytes()).as_slice())
            ),
        )
    }

    pub fn quality(&self, quality: i64) -> CacheFile {
        self.with_processing(self.processed_provider.quality(quality), &format!("|quality-{quality}"))
    }

    /// The format of the content of the derived file; its name keeps the extension of the stored file.
    pub fn format(&self, format: &str) -> CacheFile {
        self.with_processing(self.processed_provider.format(format), &format!("|format-{format}"))
    }

    pub fn webp(&self) -> CacheFile {
        self.format("webp")
    }

    pub fn png(&self) -> CacheFile {
        self.format("png")
    }

    pub fn jpg(&self) -> CacheFile {
        self.format("jpg")
    }

    /// Generates a thumbnail preview.
    /// - Image: covered to the given dimensions, a single dimension makes it square
    /// - SVG: cached as-is (scales via CSS)
    /// - Other: the file type icon of its extension, `resources/filetypes/<ext>.png` of the PHP
    ///
    /// In the PHP, `$height` is `null` by default.
    pub fn thumbnail(&self, width: Option<u32>, height: Option<u32>) -> CacheFile {
        let mut clone = self.clone();

        clone.thumbnail_width = width.or(height);
        clone.thumbnail_height = height.or(width);
        clone.ops_hash.push_str(&format!(
            "|thumbnail-{}x{}",
            clone.thumbnail_width.unwrap_or(0),
            clone.thumbnail_height.unwrap_or(0)
        ));

        clone
    }

    /// The content of an SVG, to put inline in a page: the stored file is written as it is in the cache folder
    /// under its relative path, and its content comes back with the options set as attributes of its root, written
    /// as libxml writes them. An SVG that is not well formed, or whose root is not `svg`, comes back untouched.
    /// Empty without a path or when the stored file does not exist.
    ///
    /// `options` are the attributes to set, in their order; with `inline` at `false`, the URL of the cached file
    /// comes back instead of its content. In the PHP, `$options` is `[]` and `$inline` is `true` by default.
    ///
    /// An option whose name is empty, or is not a name XML takes, is refused as `DOMElement::setAttribute()`
    /// refuses it — `ValueError`, `DOMException` — when there is a root to set it on.
    pub async fn svg(&self, options: &[(&str, &str)], inline: bool) -> Result<String, FileProviderError> {
        match self.cached_svg().await? {
            Some((_, cache_url)) if inline == false => Ok(cache_url),
            Some((cache_path, _)) => {
                let contents = fs::read(&cache_path).await.unwrap_or_default();
                let svg = String::from_utf8_lossy(&contents).into_owned();

                match options.is_empty() == false && svg.is_empty() == false {
                    true => svg_serializer::with_attributes(&svg, options),
                    false => Ok(svg),
                }
            }
            None => Ok(String::new()),
        }
    }

    /// The URL of the cached SVG.
    pub async fn svg_file(&self) -> Result<String, FileProviderError> {
        self.svg(&[], false).await
    }

    /// The URL of the derived file, written in the cache folder when it is not there yet — `__toString()` of the
    /// PHP. Empty without a path or when the stored file does not exist.
    pub async fn get_url(&self) -> Result<String, FileProviderError> {
        let cached = match self.stored_path().await? {
            Some(path) => {
                let extension_override = match self.is_icon_thumbnail(path) {
                    true => Some(ICON_EXTENSION),
                    false => None,
                };

                self.cache_file(
                    &self.build_cache_filename(path, extension_override),
                    self.read_data(path),
                )
                .await?
            }
            None => None,
        };

        Ok(cached.map(|(_, url)| url).unwrap_or_default())
    }

    /// A clone that carries one more image call: the provider it is stacked on, its token in the name of the file.
    fn with_processing(&self, processed_provider: FileProvider, token: &str) -> CacheFile {
        let mut clone = self.clone();

        clone.processed_provider = processed_provider;
        clone.ops_hash.push_str(token);

        clone
    }

    /// The path, when one is told and the stored file exists.
    async fn stored_path(&self) -> Result<Option<&str>, FileProviderError> {
        let path = self.path.as_deref().filter(|path| path.is_empty() == false);
        let exists = match path {
            Some(path) => self.file_provider.file_exists(path).await?,
            None => false,
        };

        Ok(path.filter(|_| exists == true))
    }

    /// The SVG in the cache folder, under its relative path: `(absolute path, url)`.
    async fn cached_svg(&self) -> Result<Option<(String, String)>, FileProviderError> {
        match self.stored_path().await? {
            Some(path) => {
                let (_, relative_path) = self.file_provider.extract_paths(path);

                self.cache_file(&relative_path, async { Ok(Some(self.file_provider.read(path).await?)) })
                    .await
            }
            None => Ok(None),
        }
    }

    /// Writes the file to the cache directory if it is not there yet.
    ///
    /// `producer` builds the contents: it is awaited only when the cache misses. Returns `(absolute path, url)`,
    /// `None` when the producer has nothing.
    async fn cache_file(
        &self,
        cached_file: &str,
        producer: impl Future<Output = Result<Option<Vec<u8>>, FileProviderError>>,
    ) -> Result<Option<(String, String)>, FileProviderError> {
        let cache_path = self
            .cache_path
            .as_deref()
            .ok_or_else(FileProviderError::cache_path_not_configured)?;
        let cache_url = self
            .cache_url
            .as_deref()
            .ok_or_else(FileProviderError::cache_url_not_configured)?;
        let cache_path = format!("{}/{cached_file}", cache_path.trim_end_matches('/'));
        let cache_url = format!("{}/{cached_file}", cache_url.trim_end_matches('/'));
        let cache_directory = dirname(&cache_path);

        DirBuilder::new()
            .recursive(true)
            .mode(CACHE_DIRECTORY_MODE)
            .create(cache_directory)
            .await
            .map_err(|error| FileProviderError::unable_to_create_directory(cache_directory, &error.to_string()))?;

        let mut is_available = fs::metadata(&cache_path).await.is_ok();

        if is_available == false
            && let Some(data) = producer.await?
        {
            fs::write(&cache_path, data)
                .await
                .map_err(|error| FileProviderError::unable_to_write_file(&cache_path, &error.to_string()))?;
            is_available = true;
        }

        Ok(match is_available {
            true => Some((cache_path, cache_url)),
            false => None,
        })
    }

    async fn read_data(&self, path: &str) -> Result<Option<Vec<u8>>, FileProviderError> {
        match self.is_thumbnail() {
            true => self.read_thumbnail_data(path).await,
            false => Ok(Some(self.processed_provider.read(path).await?)),
        }
    }

    async fn read_thumbnail_data(&self, path: &str) -> Result<Option<Vec<u8>>, FileProviderError> {
        let extension = lower_extension(path);

        if SVG_EXTENSIONS.contains(&extension.as_str()) == true {
            Ok(Some(self.file_provider.read(path).await?))
        } else if IMAGE_EXTENSIONS.contains(&extension.as_str()) == true {
            let thumbnail = self
                .processed_provider
                .cover(self.thumbnail_width.unwrap_or(0), self.thumbnail_height.unwrap_or(0))
                .read(path)
                .await?;

            Ok(Some(thumbnail))
        } else {
            Ok(Some(extension_icon(&extension).to_vec()))
        }
    }

    /// Whether a thumbnail is asked.
    fn is_thumbnail(&self) -> bool {
        self.thumbnail_width.is_some() == true || self.thumbnail_height.is_some() == true
    }

    /// Whether the thumbnail asked is an icon: a file that is neither an image nor an SVG.
    fn is_icon_thumbnail(&self, path: &str) -> bool {
        let extension = lower_extension(path);

        self.is_thumbnail() == true
            && IMAGE_EXTENSIONS.contains(&extension.as_str()) == false
            && SVG_EXTENSIONS.contains(&extension.as_str()) == false
    }

    /// Deterministic filename: `path/file-<hash>.ext`.
    /// Hash = `substr(sha1(relativePath + opsHash), 0, 6)`.
    fn build_cache_filename(&self, path: &str, extension_override: Option<&str>) -> String {
        let (_, relative_path) = self.file_provider.extract_paths(path);
        let digest = hexadecimal(Sha1::digest(format!("{relative_path}{}", self.ops_hash).as_bytes()).as_slice());
        let (filename, extension) = filename_and_extension(basename(&relative_path));
        let directory = match dirname(&relative_path) {
            "." | "" => String::new(),
            directory => format!("{directory}/"),
        };
        let extension_suffix = match extension_override.or(extension).unwrap_or_default() {
            "" => String::new(),
            extension => format!(".{extension}"),
        };

        format!("{directory}{filename}-{}{extension_suffix}", &digest[..HASH_LENGTH])
    }
}

/// `bin2hex()` of the PHP.
fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `dirname()` of the PHP: `.` for a path without a folder, `/` for one that lies at the root.
fn dirname(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');

    if path.is_empty() == true {
        ""
    } else if trimmed.is_empty() == true {
        "/"
    } else {
        match trimmed.rfind('/') {
            Some(position) => match trimmed[..position].trim_end_matches('/') {
                "" => "/",
                parent => parent,
            },
            None => ".",
        }
    }
}

/// `basename()` of the PHP: what follows the last slash, the trailing ones left out.
fn basename(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');

    match trimmed.rfind('/') {
        Some(position) => &trimmed[position + 1..],
        None => trimmed,
    }
}

/// The `filename` and the `extension` of `pathinfo()` of the PHP: around the last dot of the name, the extension
/// absent when the name holds no dot.
fn filename_and_extension(basename: &str) -> (&str, Option<&str>) {
    match basename.rfind('.') {
        Some(position) => (&basename[..position], Some(&basename[position + 1..])),
        None => (basename, None),
    }
}

/// `strtolower(pathinfo($path, PATHINFO_EXTENSION))`: the extension of a path in lower case, empty when it has
/// none.
fn lower_extension(path: &str) -> String {
    filename_and_extension(basename(path))
        .1
        .unwrap_or_default()
        .to_ascii_lowercase()
}
