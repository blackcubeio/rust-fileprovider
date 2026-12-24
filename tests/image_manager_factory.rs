//! THE IMAGE DRIVER OF A PROVIDER — `Provider/ImageManagerFactoryCest` of blackcube/fileprovider, case for case
//! under their names, the driver `gd` of the PHP being `image` here; the Cest of the driver `imagick` has no twin,
//! no driver bears that name here. Then the driver as a provider holds it. The environment variable that tells the
//! driver is played in `image_driver_environment.rs`, alone in its process.

#![cfg(feature = "image")]

mod support;

use std::io::Cursor;

use blackcube_fileprovider::{
    FileConfig, FileProvider, FileProviderOptions, Filesystem, ImageDriver, ImageManagerFactory,
};
use image::{DynamicImage, ImageFormat};

#[test]
fn create_with_auto_detection() {
    let driver = ImageManagerFactory::create(None).unwrap();

    assert_eq!(driver, Some(ImageDriver::Image));
}

#[test]
fn create_with_image_driver() {
    let driver = ImageManagerFactory::create(Some("image")).unwrap();

    assert_eq!(driver, Some(ImageDriver::Image));
    assert_eq!(ImageDriver::Image.name(), "image");
    assert_eq!(ImageManagerFactory::DEFAULT_DRIVER, "image");
}

#[test]
fn create_with_unavailable_driver_throws_exception() {
    let refused = ImageManagerFactory::create(Some("vips")).unwrap_err();

    assert_eq!(refused.name(), "InvalidArgumentException");
    assert_eq!(refused.message(), "Driver \"vips\" is not available");
}

#[test]
fn create_with_unknown_driver_throws_exception() {
    let refused = ImageManagerFactory::create(Some("unknown")).unwrap_err();

    assert_eq!(refused.name(), "InvalidArgumentException");
    assert_eq!(refused.message(), "Unknown driver: unknown");

    // A name is told as it is written: `gd` is a driver of the PHP, `Image` is not `image`.
    for name in ["gd", "imagick", "Image", ""] {
        let refused = ImageManagerFactory::create(Some(name)).unwrap_err();

        assert_eq!(refused.message(), format!("Unknown driver: {name}"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn manager_can_read_image() {
    let files = support::test_files();
    let mut provider = FileProvider::new(FileProviderOptions::default()).unwrap();
    let mut contents = Vec::new();

    DynamicImage::new_rgb8(100, 100)
        .write_to(&mut Cursor::new(&mut contents), ImageFormat::Jpeg)
        .unwrap();
    provider.add_filesystem("@blfs", files.create_filesystem(Some("storage")));
    provider.set_image_driver(Some("image")).unwrap();
    provider
        .write("@blfs/black.jpg", &contents, FileConfig::default())
        .await
        .unwrap();

    let image = image::load_from_memory(&provider.quality(90).read("@blfs/black.jpg").await.unwrap()).unwrap();

    assert_eq!(image.width(), 100);
    assert_eq!(image.height(), 100);
}

// THE RULES OF THE PORT

#[test]
fn the_driver_supports_the_four_formats_it_reads_and_writes() {
    for mime_type in ["image/jpeg", "image/png", "image/gif", "image/webp"] {
        assert!(ImageDriver::Image.supports(mime_type) == true, "{mime_type}");
    }
    for mime_type in [
        "image/bmp",
        "image/avif",
        "image/tiff",
        "image/svg+xml",
        "text/plain",
        "",
    ] {
        assert!(ImageDriver::Image.supports(mime_type) == false, "{mime_type}");
    }
}

#[test]
fn a_provider_holds_the_driver_it_is_told() {
    let mut provider = FileProvider::new(FileProviderOptions::default()).unwrap();

    assert_eq!(provider.get_image_driver(), Some(ImageDriver::Image));

    let refused = provider.set_image_driver(Some("unknown")).map(|_| ()).unwrap_err();
    assert_eq!(refused.message(), "Unknown driver: unknown");
    let refused = provider.set_image_driver(Some("vips")).map(|_| ()).unwrap_err();
    assert_eq!(refused.message(), "Driver \"vips\" is not available");

    // A driver that is refused leaves the one the provider held.
    assert_eq!(provider.get_image_driver(), Some(ImageDriver::Image));
    assert_eq!(
        provider.set_image_driver(None).unwrap().get_image_driver(),
        Some(ImageDriver::Image)
    );
}
