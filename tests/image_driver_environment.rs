//! THE IMAGE DRIVER THE ENVIRONMENT TELLS — `FILESYSTEM_IMAGE_DRIVER`, read when a provider is built and when the
//! factory is told no name. One test alone in its process: it changes the environment of the process, which no
//! other test may read meanwhile.

#![cfg(feature = "image")]

use blackcube_fileprovider::{FileProvider, FileProviderOptions, ImageDriver, ImageManagerFactory};

/// The environment variable set for the rest of the test, or removed.
fn tell(driver: Option<&str>) {
    // SAFETY: this test is the only one of its binary, and nothing else reads the environment while it runs.
    unsafe {
        match driver {
            Some(driver) => std::env::set_var(ImageManagerFactory::DRIVER_VARIABLE, driver),
            None => std::env::remove_var(ImageManagerFactory::DRIVER_VARIABLE),
        }
    }
}

#[test]
fn the_environment_tells_the_image_driver() {
    assert_eq!(ImageManagerFactory::DRIVER_VARIABLE, "FILESYSTEM_IMAGE_DRIVER");

    // Nothing told: the default driver.
    tell(None);
    assert_eq!(ImageManagerFactory::create(None).unwrap(), Some(ImageDriver::Image));
    let provider = FileProvider::new(FileProviderOptions::default()).unwrap();
    assert_eq!(provider.get_image_driver(), Some(ImageDriver::Image));

    // An empty variable tells nothing.
    tell(Some(""));
    assert_eq!(ImageManagerFactory::create(None).unwrap(), Some(ImageDriver::Image));

    // The default driver, by its name.
    tell(Some("image"));
    assert_eq!(ImageManagerFactory::create(None).unwrap(), Some(ImageDriver::Image));

    // A driver this build does not hold: a provider is not built.
    tell(Some("vips"));
    let refused = ImageManagerFactory::create(None).unwrap_err();
    assert_eq!(refused.name(), "InvalidArgumentException");
    assert_eq!(refused.message(), "Driver \"vips\" is not available");
    let refused = FileProvider::new(FileProviderOptions::default())
        .map(|_| ())
        .unwrap_err();
    assert_eq!(refused.message(), "Driver \"vips\" is not available");

    // A name that is told wins over the environment.
    assert_eq!(
        ImageManagerFactory::create(Some("image")).unwrap(),
        Some(ImageDriver::Image)
    );

    // A driver no name tells.
    tell(Some("nope"));
    let refused = FileProvider::new(FileProviderOptions::default())
        .map(|_| ())
        .unwrap_err();
    assert_eq!(refused.name(), "InvalidArgumentException");
    assert_eq!(refused.message(), "Unknown driver: nope");

    tell(None);
}
