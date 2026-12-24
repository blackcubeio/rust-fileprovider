//! The image stack of a provider — the `processors`, the `quality` and the `format` of `FileProvider.php`, and its
//! `applyProcessors()`: what a provider was asked to do to the images it reads and writes, in the order it was
//! asked, and the encoding of what comes out. A content that is not an image, or an image the driver does not
//! read, goes through untouched; without a driver, every content does.

use crate::error::FileProviderError;
use crate::image_manager_factory::ImageDriver;

/// The quality of an encoding when none is told.
#[cfg(feature = "image")]
pub(crate) const DEFAULT_QUALITY: i64 = 90;

/// An operation of the stack, with what it was told.
#[cfg_attr(not(feature = "image"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Processor {
    Scale {
        width: Option<u32>,
        height: Option<u32>,
    },
    Cover {
        width: u32,
        height: u32,
    },
    Pad {
        width: u32,
        height: u32,
        background: String,
    },
    Watermark {
        image: String,
        position: String,
        padding: i64,
    },
    Crop {
        width: u32,
        height: u32,
        x: Option<i64>,
        y: Option<i64>,
    },
    Rotate {
        angle: f64,
    },
    Flip {
        direction: String,
    },
    Grayscale,
    Blur {
        amount: i64,
    },
}

/// What a provider does to an image: the operations in their order, and the encoding options — the first quality
/// and the first format told are the ones kept.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ImageStack {
    pub(crate) processors: Vec<Processor>,
    pub(crate) quality: Option<i64>,
    pub(crate) format: Option<String>,
}

impl ImageStack {
    /// `hasProcessing()`: whether a processor or an encoding option has been stacked.
    pub(crate) fn has_processing(&self) -> bool {
        self.processors.is_empty() == false || self.quality.is_some() == true || self.format.is_some() == true
    }

    /// `applyProcessors()`: the content once the stack is applied to it, the content itself when it is not an image
    /// the driver reads.
    pub(crate) fn apply(
        &self,
        driver: ImageDriver,
        contents: Vec<u8>,
        mime_type: &str,
    ) -> Result<Vec<u8>, FileProviderError> {
        if self.is_processable(driver, mime_type) == true {
            self.render(driver, &contents, mime_type)
        } else {
            Ok(contents)
        }
    }

    /// Whether the stack is to be applied to a content of this MIME type.
    pub(crate) fn is_processable(&self, driver: ImageDriver, mime_type: &str) -> bool {
        self.has_processing() == true && mime_type.starts_with("image/") == true && driver.supports(mime_type) == true
    }

    #[cfg(feature = "image")]
    fn render(&self, driver: ImageDriver, contents: &[u8], mime_type: &str) -> Result<Vec<u8>, FileProviderError> {
        match driver {
            ImageDriver::Image => crate::image_driver::render(self, contents, mime_type),
        }
    }

    /// No driver is built without the feature `image`: nothing is rendered.
    #[cfg(not(feature = "image"))]
    fn render(&self, _driver: ImageDriver, contents: &[u8], _mime_type: &str) -> Result<Vec<u8>, FileProviderError> {
        Ok(contents.to_vec())
    }
}

/// `formatFromMimeType()`: the output format matching the MIME type of the source, used when none is forced.
#[cfg(feature = "image")]
pub(crate) fn format_from_mime_type(mime_type: &str) -> &'static str {
    match mime_type {
        "image/png" => "png",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        "image/webp" => "webp",
        "image/avif" => "avif",
        "image/tiff" => "tiff",
        _ => "jpg",
    }
}

/// `detectMimeTypeFromPath()`: the MIME type of an image by the extension of its path, for a stream that is written.
pub(crate) fn detect_mime_type_from_path(path: &str) -> &'static str {
    let basename = path.rsplit('/').next().unwrap_or_default();
    let extension = basename
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();

    match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}
