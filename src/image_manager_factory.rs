//! Which driver renders the images — `Image/ImageManagerFactory.php` of `blackcube/fileprovider`. The PHP picks the
//! best driver of Intervention Image the machine holds (vips, imagick, gd) unless it is told one; here the driver is
//! told by the environment variable `FILESYSTEM_IMAGE_DRIVER`, `image` when the variable is not set: the driver of
//! this crate, in Rust alone, built with the feature `image`. A name that is not known and a driver the build does
//! not hold are refused with the messages of the PHP.

use crate::error::FileProviderError;

/// A driver that renders the images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageDriver {
    /// JPEG, PNG, GIF and WebP read and written in Rust alone, rendered as the GD driver of the PHP renders them.
    Image,
}

impl ImageDriver {
    /// The name the driver is told by.
    pub fn name(self) -> &'static str {
        match self {
            ImageDriver::Image => ImageManagerFactory::DEFAULT_DRIVER,
        }
    }

    /// Whether the driver reads and writes the images of a MIME type — `DriverInterface::supports()`.
    pub fn supports(self, mime_type: &str) -> bool {
        match self {
            ImageDriver::Image => matches!(mime_type, "image/jpeg" | "image/png" | "image/gif" | "image/webp"),
        }
    }
}

/// Creates the image driver of a provider.
pub struct ImageManagerFactory;

impl ImageManagerFactory {
    /// The environment variable that tells the image driver.
    pub const DRIVER_VARIABLE: &'static str = "FILESYSTEM_IMAGE_DRIVER";
    /// The image driver when the environment tells none.
    pub const DEFAULT_DRIVER: &'static str = "image";
    /// A driver a name tells and that no build holds yet.
    const VIPS_DRIVER: &'static str = "vips";

    /// The driver a name tells; without a name, the one the environment tells, the default one when it tells none —
    /// and no driver at all when the build does not hold the default one, where the PHP has no Intervention Image.
    pub fn create(driver: Option<&str>) -> Result<Option<ImageDriver>, FileProviderError> {
        let told = std::env::var(ImageManagerFactory::DRIVER_VARIABLE)
            .ok()
            .filter(|name| name.is_empty() == false);

        match driver.map(str::to_string).or(told) {
            Some(name) => ImageManagerFactory::driver_from_name(&name)?
                .map(Some)
                .ok_or_else(|| FileProviderError::driver_not_available(&name)),
            None => ImageManagerFactory::driver_from_name(ImageManagerFactory::DEFAULT_DRIVER),
        }
    }

    /// `driverFromName()`: `None` for a driver that is known and that the build does not hold.
    fn driver_from_name(name: &str) -> Result<Option<ImageDriver>, FileProviderError> {
        match name {
            ImageManagerFactory::DEFAULT_DRIVER => Ok(if cfg!(feature = "image") {
                Some(ImageDriver::Image)
            } else {
                None
            }),
            ImageManagerFactory::VIPS_DRIVER => Ok(None),
            _ => Err(FileProviderError::unknown_driver(name)),
        }
    }
}
