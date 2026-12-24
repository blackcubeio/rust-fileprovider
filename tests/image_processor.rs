//! THE IMAGE STACK OF A PROVIDER — `Provider/ImageProcessorCest` of blackcube/fileprovider, case for case under
//! their names, on the image of the tests of the PHP (200x150, a red half then a blue half); then the rules of the
//! port the Cest leaves aside: the streams, the MIME type a write goes by, the first quality and the first format,
//! the formats that are not written, what is not an image, and the orientation an EXIF tells — measured on the PHP
//! (`php-image-orientation.json`: PHP 8.5, GD 2.3.3, Intervention Image 3.11, the ten orientations 0 to 9).

#![cfg(feature = "image")]

mod support;

use std::io::Cursor;

use blackcube_fileprovider::{FileConfig, FileProvider, FileProviderOptions, FileStream, Filesystem};
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use support::TestFiles;
use tokio::io::AsyncReadExt;

/// The `_before()` of the Cest: `@blfs` on a folder of the test, the image of the tests written in it.
async fn image_provider(files: &TestFiles) -> FileProvider {
    let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

    provider.add_filesystem("@blfs", files.create_filesystem(Some("storage")));
    provider
        .write("@blfs/image.jpg", &support::test_image(), FileConfig::default())
        .await
        .expect("the image of the tests is written");

    provider
}

/// An image as the Cest reads it back.
fn decode(contents: &[u8]) -> RgbaImage {
    image::load_from_memory(contents)
        .expect("what came out is an image")
        .to_rgba8()
}

/// A PNG of one colour.
fn plain_png(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
    let pixels: Vec<u8> = (0..width * height).flat_map(|_| color).collect();
    let mut encoded = Vec::new();

    PngEncoder::new(&mut encoded)
        .write_image(&pixels, width, height, ExtendedColorType::Rgb8)
        .expect("the PNG is written");

    encoded
}

/// `stream_get_contents()` of the PHP.
async fn stream_contents(mut stream: FileStream) -> Vec<u8> {
    let mut contents = Vec::new();

    stream.read_to_end(&mut contents).await.expect("the stream is read");

    contents
}

#[tokio::test(flavor = "multi_thread")]
async fn cover_on_read() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider.cover(100, 75).read("@blfs/image.jpg").await.unwrap();

    let image = decode(&contents);
    assert_eq!(image.width(), 100);
    assert_eq!(image.height(), 75);
}

#[tokio::test(flavor = "multi_thread")]
async fn scale_width_only() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider.scale(Some(100), None).read("@blfs/image.jpg").await.unwrap();

    let image = decode(&contents);
    assert_eq!(image.width(), 100);
    assert_eq!(image.height(), 75);
}

#[tokio::test(flavor = "multi_thread")]
async fn rotate_on_read() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider.rotate(90.0).read("@blfs/image.jpg").await.unwrap();

    let image = decode(&contents);
    assert_eq!(image.width(), 150);
    assert_eq!(image.height(), 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn greyscale_on_read() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider.grayscale().read("@blfs/image.jpg").await.unwrap();

    let color = decode(&contents).get_pixel(10, 10).0;
    assert_eq!(color[0], color[1]);
    assert_eq!(color[1], color[2]);
}

#[tokio::test(flavor = "multi_thread")]
async fn fluent_chaining() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider
        .scale(Some(100), None)
        .grayscale()
        .quality(80)
        .read("@blfs/image.jpg")
        .await
        .unwrap();

    let image = decode(&contents);
    assert_eq!(image.width(), 100);
    let color = image.get_pixel(10, 10).0;
    assert_eq!(color[0], color[1]);
}

#[tokio::test(flavor = "multi_thread")]
async fn immutable_fluent() {
    let files = support::test_files();
    let original = image_provider(&files).await;
    let covered = original.cover(100, 75);
    let grayscale = covered.grayscale();

    // The original is left as it was by the clones made of it.
    let contents = original.read("@blfs/image.jpg").await.unwrap();
    let image = decode(&contents);
    assert_eq!(image.width(), 200);
    assert_eq!(image.height(), 150);
    assert_eq!(contents, support::test_image());

    // And the first clone by the second one: it covers, and does not turn to gray.
    let color = decode(&covered.read("@blfs/image.jpg").await.unwrap())
        .get_pixel(10, 10)
        .0;
    assert!(color[0] > 245 && color[2] < 10);
    let color = decode(&grayscale.read("@blfs/image.jpg").await.unwrap())
        .get_pixel(10, 10)
        .0;
    assert_eq!(color[0], color[2]);
}

#[tokio::test(flavor = "multi_thread")]
async fn processors_on_write() {
    let files = support::test_files();
    let provider = image_provider(&files).await;
    let original_contents = support::test_image();

    provider
        .cover(100, 75)
        .write("@blfs/resized.jpg", &original_contents, FileConfig::default())
        .await
        .unwrap();

    let contents = provider.read("@blfs/resized.jpg").await.unwrap();

    let image = decode(&contents);
    assert_eq!(image.width(), 100);
    assert_eq!(image.height(), 75);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_processing_without_intervention() {
    let files = support::test_files();
    let provider = image_provider(&files).await;
    let text_content = b"This is plain text";

    provider
        .write("@blfs/text.txt", text_content, FileConfig::default())
        .await
        .unwrap();

    let contents = provider.cover(100, 100).read("@blfs/text.txt").await.unwrap();

    assert_eq!(contents, text_content);
}

#[tokio::test(flavor = "multi_thread")]
async fn crop_on_read() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider.crop(50, 50, None, None).read("@blfs/image.jpg").await.unwrap();

    let image = decode(&contents);
    assert_eq!(image.width(), 50);
    assert_eq!(image.height(), 50);
}

#[tokio::test(flavor = "multi_thread")]
async fn blur_on_read() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider.blur(10).read("@blfs/image.jpg").await.unwrap();

    let image = decode(&contents);
    assert_eq!(image.width(), 200);
    assert_eq!(image.height(), 150);
}

#[tokio::test(flavor = "multi_thread")]
async fn flip_horizontal() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider.flip("horizontal").read("@blfs/image.jpg").await.unwrap();

    let image = decode(&contents);
    assert_eq!(image.width(), 200);
    assert_eq!(image.height(), 150);

    let left_color = image.get_pixel(10, 75).0;
    assert!(left_color[0] < 10);
    assert!(left_color[1] < 10);
    assert!(left_color[2] > 245);
}

#[tokio::test(flavor = "multi_thread")]
async fn watermark_on_read() {
    let files = support::test_files();
    let provider = image_provider(&files).await;
    let watermark_path = support::temp_file();

    std::fs::write(&watermark_path, plain_png(20, 20, [0, 0, 255])).unwrap();

    let contents = provider
        .watermark(&watermark_path, "top-left", 0)
        .read("@blfs/image.jpg")
        .await;
    std::fs::remove_file(&watermark_path).unwrap();

    let image = decode(&contents.unwrap());
    assert_eq!(image.width(), 200);
    assert_eq!(image.height(), 150);

    let mark_color = image.get_pixel(5, 5).0;
    assert!(mark_color[0] < 10);
    assert!(mark_color[2] > 245);

    let source_color = image.get_pixel(10, 75).0;
    assert!(source_color[0] > 245);
}

#[tokio::test(flavor = "multi_thread")]
async fn quality_on_read() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let high_quality = provider.quality(100).read("@blfs/image.jpg").await.unwrap();
    let low_quality = provider.quality(10).read("@blfs/image.jpg").await.unwrap();

    assert!(low_quality.len() < high_quality.len());
}

#[tokio::test(flavor = "multi_thread")]
async fn format_alone_converts() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider.format("png").read("@blfs/image.jpg").await.unwrap();

    assert!(contents.starts_with(b"\x89PNG"));
}

// THE RULES OF THE PORT

#[tokio::test(flavor = "multi_thread")]
async fn the_stack_applies_to_a_stream_that_is_read() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let stream = provider.cover(100, 75).read_stream("@blfs/image.jpg").await.unwrap();

    let image = decode(&stream_contents(stream).await);
    assert_eq!([image.width(), image.height()], [100, 75]);

    // Without a stack, the stream is the one of the file.
    let stream = provider.read_stream("@blfs/image.jpg").await.unwrap();
    assert_eq!(stream_contents(stream).await, support::test_image());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stack_applies_to_a_stream_that_is_written_by_the_extension_of_its_path() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    provider
        .cover(100, 75)
        .write_stream(
            "@blfs/stream.jpg",
            &mut Cursor::new(support::test_image()),
            FileConfig::default(),
        )
        .await
        .unwrap();
    let image = decode(&provider.read("@blfs/stream.jpg").await.unwrap());
    assert_eq!([image.width(), image.height()], [100, 75]);

    // `detectMimeTypeFromPath()`: an extension that tells no image, and the stream is written as it is.
    provider
        .cover(100, 75)
        .write_stream(
            "@blfs/stream.bin",
            &mut Cursor::new(support::test_image()),
            FileConfig::default(),
        )
        .await
        .unwrap();
    assert_eq!(provider.read("@blfs/stream.bin").await.unwrap(), support::test_image());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_content_that_is_written_goes_by_what_it_holds() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    // `detectMimeType()`: the content tells a JPEG, whatever the extension.
    provider
        .cover(100, 75)
        .write("@blfs/photo.bin", &support::test_image(), FileConfig::default())
        .await
        .unwrap();

    let image = decode(&provider.read("@blfs/photo.bin").await.unwrap());
    assert_eq!([image.width(), image.height()], [100, 75]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_quality_and_the_first_format_are_the_ones_kept() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    let contents = provider
        .format("png")
        .format("gif")
        .read("@blfs/image.jpg")
        .await
        .unwrap();
    assert!(contents.starts_with(b"\x89PNG"));

    let low_quality = provider.quality(10).read("@blfs/image.jpg").await.unwrap();
    let contents = provider.quality(10).quality(100).read("@blfs/image.jpg").await.unwrap();
    assert_eq!(contents, low_quality);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_format_that_is_not_known_is_written_as_a_jpeg() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    provider
        .write("@blfs/plain.png", &plain_png(8, 8, [0, 128, 0]), FileConfig::default())
        .await
        .unwrap();

    // The formats are told in lowercase: `PNG` is not one.
    for format in ["xyz", "PNG", ""] {
        let contents = provider.format(format).read("@blfs/plain.png").await.unwrap();

        assert!(contents.starts_with(b"\xFF\xD8\xFF"), "{format}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_formats_the_driver_does_not_write_are_refused() {
    let files = support::test_files();
    let provider = image_provider(&files).await;

    for format in ["bmp", "avif", "tiff", "tif"] {
        let refused = provider.format(format).read("@blfs/image.jpg").await.unwrap_err();

        assert_eq!(refused.name(), "NotSupportedException");
        assert_eq!(refused.message(), format!("Unsupported output format: {format}"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_image_the_driver_does_not_read_goes_through_untouched() {
    let files = support::test_files();
    let provider = image_provider(&files).await;
    // The header of a BMP of one pixel, and its pixel.
    let mut bitmap = b"BM".to_vec();
    bitmap.extend([58_u32, 0, 54, 40, 1, 1].iter().flat_map(|field| field.to_le_bytes()));
    bitmap.extend([1_u16, 24].iter().flat_map(|field| field.to_le_bytes()));
    bitmap.extend(
        [0_u32, 4, 2835, 2835, 0, 0]
            .iter()
            .flat_map(|field| field.to_le_bytes()),
    );
    bitmap.extend([0, 0, 255, 0]);

    provider
        .write("@blfs/pixel.bmp", &bitmap, FileConfig::default())
        .await
        .unwrap();

    let contents = provider.cover(10, 10).read("@blfs/pixel.bmp").await.unwrap();

    assert_eq!(contents, bitmap);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_content_that_is_not_the_image_it_tells_is_refused() {
    let files = support::test_files();
    let provider = image_provider(&files).await;
    let mut broken = plain_png(8, 8, [0, 128, 0]);

    broken.truncate(40);
    provider
        .write("@blfs/broken.png", &broken, FileConfig::default())
        .await
        .unwrap();

    let refused = provider.cover(10, 10).read("@blfs/broken.png").await.unwrap_err();

    assert_eq!(refused.name(), "DecoderException");
    assert_eq!(refused.message(), "Unable to decode input");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_jpeg_is_turned_the_way_its_exif_tells() {
    let files = support::test_files();
    let provider = image_provider(&files).await;
    let measurement = support::image_orientation_measurement();
    let cases = measurement["cases"].as_array().expect("the measurement has cases");

    assert_eq!(cases.len(), 10);
    for case in cases {
        let orientation = &case["orientation"];
        let path = format!("@blfs/oriented-{orientation}.jpg");

        provider
            .write(
                &path,
                &support::hex(case["source"].as_str().expect("a case has a source")),
                FileConfig::default(),
            )
            .await
            .unwrap();

        let image = decode(&provider.format("png").read(&path).await.unwrap());

        assert_eq!(
            [u64::from(image.width()), u64::from(image.height())],
            [case["width"].as_u64().unwrap(), case["height"].as_u64().unwrap()],
            "orientation {orientation}"
        );
        for pixel in case["pixels"].as_array().expect("a case has pixels") {
            let read = image
                .get_pixel(pixel[0].as_u64().unwrap() as u32, pixel[1].as_u64().unwrap() as u32)
                .0;

            // The JPEG is read here by another decoder than the one of GD: a few levels apart.
            for channel in 0..3 {
                let expected = pixel[2][channel].as_i64().unwrap();

                assert!(
                    (i64::from(read[channel]) - expected).abs() <= 6,
                    "orientation {orientation}, pixel {pixel}: {read:?}"
                );
            }
        }
    }
}
