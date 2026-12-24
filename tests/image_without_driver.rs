//! A PROVIDER WITHOUT AN IMAGE DRIVER — the build without the feature `image`, where the PHP has no Intervention
//! Image: the stack is carried and nothing is rendered, an image comes out as it was written.

#![cfg(not(feature = "image"))]

mod support;

use blackcube_fileprovider::{FileConfig, Filesystem, ImageManagerFactory};

#[test]
fn no_driver_is_created() {
    assert_eq!(ImageManagerFactory::create(None).unwrap(), None);

    let refused = ImageManagerFactory::create(Some("image")).unwrap_err();
    assert_eq!(refused.name(), "InvalidArgumentException");
    assert_eq!(refused.message(), "Driver \"image\" is not available");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_image_goes_through_untouched() {
    let files = support::test_files();
    let provider = files.create_provider();

    assert_eq!(provider.get_image_driver(), None);
    provider
        .write("@blfs/image.jpg", &support::test_image(), FileConfig::default())
        .await
        .unwrap();

    let contents = provider
        .cover(100, 75)
        .format("png")
        .read("@blfs/image.jpg")
        .await
        .unwrap();
    assert_eq!(contents, support::test_image());

    provider
        .cover(100, 75)
        .write("@blfs/covered.jpg", &support::test_image(), FileConfig::default())
        .await
        .unwrap();
    assert_eq!(provider.read("@blfs/covered.jpg").await.unwrap(), support::test_image());
}
