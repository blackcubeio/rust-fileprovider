//! THE IMAGE STACK AGAINST THE PHP — `php-image.json` holds what `FileProvider::read()` of blackcube/fileprovider
//! answered, PHP 8.5, GD 2.3.3 and Intervention Image 3.11, on 583 chains of calls over twelve sources (PNG, GIF,
//! animated GIF, WebP, JPEG, with and without transparency, and a text): the size of what comes out, its format,
//! twenty of its pixels, the place a watermark takes, the number of images of a GIF, or the error raised. Each chain
//! is played again here through a provider, on a real folder.
//!
//! What is compared: the sizes, the formats, the places and the errors as they are; the pixels as they are when a
//! PNG comes out of a PNG, a GIF or a WebP, and within the levels `tolerance()` tells where an encoder or a decoder
//! that is not the one of GD stands in between (a JPEG read, a JPEG, a GIF or a WebP written). The formats GD
//! writes and this crate does not (`bmp`, `avif`) are refused here where the PHP gives an image.

#![cfg(feature = "image")]

mod support;

use std::io::Cursor;

use blackcube_fileprovider::{FileConfig, FileProvider, FileProviderError, Filesystem};
use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, ImageFormat};
use serde_json::Value;

/// The formats GD writes and the driver of this crate does not: the PHP gives an image, an error comes out here.
const UNWRITTEN_FORMATS: [&str; 4] = ["bmp", "avif", "tiff", "tif"];

/// The cases of the measurement that tell a negative size: a size has no sign here, they cannot be played.
const UNPLAYED_CASES: usize = 5;

/// The source of a case: the image of the tests of the PHP, a text, or a source the measurement holds.
fn source(measurement: &Value, file: &str) -> Vec<u8> {
    match file {
        "photo.jpg" => support::test_image(),
        "text.txt" => b"not an image at all".to_vec(),
        _ => support::hex(
            measurement["sources"][file]
                .as_str()
                .expect("a source of the measurement"),
        ),
    }
}

/// A size of the measurement: `None` when it cannot be told here, `Some(None)` for `null` and for a size left out.
fn size(arguments: &[Value], index: usize) -> Option<Option<u32>> {
    match arguments.get(index) {
        None | Some(Value::Null) => Some(None),
        Some(value) => value.as_i64().and_then(|size| u32::try_from(size).ok()).map(Some),
    }
}

/// The provider with one more call of the measurement on its stack, its arguments left out taking the defaults of
/// the PHP; `None` when the call cannot be told here.
fn stack(provider: &FileProvider, call: &Value, marks: &str) -> Option<FileProvider> {
    let arguments = call.as_array().expect("a call is a list");
    let text = |index: usize| arguments.get(index).and_then(Value::as_str);
    let integer = |index: usize| arguments.get(index).and_then(Value::as_i64);

    match text(0).expect("a call has a name") {
        "scale" => Some(provider.scale(size(arguments, 1)?, size(arguments, 2)?)),
        "cover" => Some(provider.cover(size(arguments, 1)??, size(arguments, 2)??)),
        "pad" => Some(provider.pad(size(arguments, 1)??, size(arguments, 2)??, text(3).unwrap_or("#000000"))),
        "crop" => Some(provider.crop(size(arguments, 1)??, size(arguments, 2)??, integer(3), integer(4))),
        "watermark" => Some(provider.watermark(
            &format!("{marks}/{}", text(1).expect("a watermark has a file")),
            text(2).unwrap_or("bottom-right"),
            integer(3).unwrap_or(10),
        )),
        "rotate" => Some(provider.rotate(arguments[1].as_f64().expect("a rotation has an angle"))),
        "flip" => Some(provider.flip(text(1).unwrap_or("horizontal"))),
        "grayscale" => Some(provider.grayscale()),
        "blur" => Some(provider.blur(integer(1).unwrap_or(5))),
        "quality" => Some(provider.quality(integer(1).expect("a quality is a number"))),
        "format" => Some(provider.format(text(1).expect("a format is a text"))),
        name => panic!("the measurement tells a call this test does not know: {name}"),
    }
}

/// The format the first `format` of a chain tells.
fn told_format(calls: &[Value]) -> Option<&str> {
    calls
        .iter()
        .find(|call| call[0] == "format")
        .and_then(|call| call[1].as_str())
}

/// The quality the first `quality` of a chain tells, the default one of the PHP without it.
fn told_quality(calls: &[Value]) -> i64 {
    calls
        .iter()
        .find(|call| call[0] == "quality")
        .and_then(|call| call[1].as_i64())
        .unwrap_or(90)
}

/// How far a channel may lie from the one GD gave. Nothing when a PNG comes out. 4 levels for a GIF: GD computes
/// its palette, the one written here is exact. 6 levels for a JPEG at a quality of 50 and more: two encoders, the
/// same loss. 24 levels for a WebP at a quality of 50 and more: the PHP writes it with loss, it is written here
/// without. 48 levels below a quality of 50, where the loss of the PHP makes most of the pixel. And 6 levels more
/// when the source is a JPEG, read here by another decoder.
fn tolerance(file: &str, format: ImageFormat, quality: i64) -> i64 {
    let written = match format {
        ImageFormat::Png => 0,
        ImageFormat::Gif => 4,
        ImageFormat::Jpeg if quality >= 50 => 6,
        ImageFormat::WebP if quality >= 50 => 24,
        _ => 48,
    };

    if file == "photo.jpg" { written + 6 } else { written }
}

/// The rectangle the colour of the mark takes in an image — `markBox()` of the probe: left, top, width, height.
fn mark_box(image: &image::RgbaImage) -> Option<[i64; 4]> {
    let mut bounds: Option<(u32, u32, u32, u32)> = None;

    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel.0[0] == 255 && pixel.0[1] == 0 && pixel.0[2] == 255 {
            bounds = Some(match bounds {
                Some((left, top, right, bottom)) => (left.min(x), top.min(y), right.max(x), bottom.max(y)),
                None => (x, y, x, y),
            });
        }
    }

    bounds.map(|(left, top, right, bottom)| {
        [
            i64::from(left),
            i64::from(top),
            i64::from(right - left + 1),
            i64::from(bottom - top + 1),
        ]
    })
}

/// What differs between an image that came out and what the PHP measured of its own.
fn compare_image(case: &Value, file: &str, output: &[u8]) -> Vec<String> {
    let mut differences = Vec::new();
    let head = support::hex(case["head"].as_str().expect("a case has a head"));
    let format = image::guess_format(output).ok();

    if format != image::guess_format(&head).ok() || format.is_none() == true {
        differences.push(format!("format {format:?}, head of the PHP {}", case["head"]));
    } else if let (Some(format), Ok(decoded)) = (format, image::load_from_memory(output)) {
        let decoded = decoded.to_rgba8();
        let calls = case["calls"].as_array().expect("a case has calls");
        let tolerance = tolerance(file, format, told_quality(calls));

        if [i64::from(decoded.width()), i64::from(decoded.height())]
            != [
                case["width"].as_i64().unwrap_or(-1),
                case["height"].as_i64().unwrap_or(-1),
            ]
        {
            differences.push(format!(
                "size {}x{}, the PHP {}x{}",
                decoded.width(),
                decoded.height(),
                case["width"],
                case["height"]
            ));
        } else {
            for pixel in case["pixels"].as_array().expect("a case has pixels") {
                let (x, y) = (
                    pixel[0].as_u64().unwrap_or(0) as u32,
                    pixel[1].as_u64().unwrap_or(0) as u32,
                );
                let expected: Vec<i64> = pixel[2]
                    .as_array()
                    .expect("a pixel has channels")
                    .iter()
                    .map(|channel| channel.as_i64().unwrap_or(-1))
                    .collect();
                let read = decoded.get_pixel(x, y).0;
                // The alpha as the probe tells it: the 7 bits GD reads, brought back to 255.
                let alpha = (f64::from(read[3] >> 1) * 255.0 / 127.0).round() as i64;
                let actual = [i64::from(read[0]), i64::from(read[1]), i64::from(read[2]), alpha];
                // The colour under a fully transparent pixel of a WebP is not kept by a WebP with loss.
                let is_hidden = format == ImageFormat::WebP && expected[3] == 0 && alpha == 0;
                let is_near = (0..4).all(|channel| {
                    (is_hidden == true && channel < 3) || (actual[channel] - expected[channel]).abs() <= tolerance
                });

                if is_near == false {
                    differences.push(format!("pixel ({x}, {y}) {actual:?}, the PHP {expected:?}"));
                }
            }
        }

        if let Some(expected) = case.get("markBox").filter(|expected| expected.is_null() == false) {
            let expected: Vec<i64> = expected
                .as_array()
                .expect("a mark box is a list")
                .iter()
                .map(|bound| bound.as_i64().unwrap_or(-1))
                .collect();
            let actual = mark_box(&decoded).map(|bounds| bounds.to_vec());

            if actual.as_ref() != Some(&expected) {
                differences.push(format!("mark at {actual:?}, the PHP {expected:?}"));
            }
        }

        if let Some(expected) = case.get("frames").and_then(Value::as_u64) {
            let actual = GifDecoder::new(Cursor::new(output))
                .map(|decoder| decoder.into_frames().count() as u64)
                .unwrap_or(0);

            if actual != expected {
                differences.push(format!("{actual} frames, the PHP {expected}"));
            }
        }
    } else {
        differences.push("the image that came out cannot be read".to_string());
    }

    differences
}

/// What differs between what a chain answered and what the PHP measured.
fn compare(case: &Value, file: &str, source: &[u8], answer: Result<Vec<u8>, FileProviderError>) -> Vec<String> {
    let calls = case["calls"].as_array().expect("a case has calls");
    let error = case.get("error").filter(|error| error.is_null() == false);
    let unwritten = told_format(calls).filter(|format| UNWRITTEN_FORMATS.contains(format));
    let is_refused_format = error.is_none_or(|error| error[0] == "NotSupportedException");

    match (unwritten, error, answer) {
        (Some(format), _, answer) if is_refused_format == true => match answer {
            Err(refused)
                if refused.name() == "NotSupportedException"
                    && refused.message() == format!("Unsupported output format: {format}") =>
            {
                Vec::new()
            }
            other => vec![format!(
                "a format that is not written is refused, got {:?}",
                other.map(|output| output.len())
            )],
        },
        (_, Some(error), Err(refused)) => {
            if error[0] == refused.name() && error[1] == refused.message() {
                Vec::new()
            } else {
                vec![format!(
                    "error {}: {}, the PHP {error}",
                    refused.name(),
                    refused.message()
                )]
            }
        }
        (_, Some(error), Ok(output)) => vec![format!("{} bytes, the PHP raises {error}", output.len())],
        (_, None, Err(refused)) => vec![format!(
            "error {}: {}, the PHP gives an image",
            refused.name(),
            refused.message()
        )],
        // Nothing stacked, or a content that is not an image: what was written comes out.
        (_, None, Ok(output)) if calls.is_empty() == true || file == "text.txt" => {
            if output == source {
                Vec::new()
            } else {
                vec![format!("{} bytes that are not the source", output.len())]
            }
        }
        (_, None, Ok(output)) => compare_image(case, file, &output),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_case_of_the_measurement_answers_as_the_php() {
    let files = support::test_files();
    let provider = files.create_provider();
    let measurement = support::image_measurement();
    let cases = measurement["cases"].as_array().expect("the measurement has cases");
    let marks = files.path(Some("marks"));
    let mut differences = Vec::new();
    let mut unplayed = 0;

    std::fs::create_dir_all(&marks).expect("the folder of the marks is created");
    for (name, content) in measurement["marks"].as_object().expect("the measurement has marks") {
        std::fs::write(
            format!("{marks}/{name}"),
            support::hex(content.as_str().expect("a mark is written in hexadecimal")),
        )
        .expect("a mark is written");
    }

    for (index, case) in cases.iter().enumerate() {
        let file = case["file"].as_str().expect("a case has a file");
        let calls = case["calls"].as_array().expect("a case has calls");
        let source = source(&measurement, file);
        let path = format!("@blfs/{index}-{file}");
        let mut stacked = Some(provider.clone());

        provider
            .write(&path, &source, FileConfig::default())
            .await
            .expect("the source is written");
        for call in calls {
            stacked = stacked.and_then(|provider| stack(&provider, call, &marks));
        }

        match stacked {
            Some(stacked) => {
                for difference in compare(case, file, &source, stacked.read(&path).await) {
                    differences.push(format!("#{index} {file} {}: {difference}", case["calls"]));
                }
            }
            None => unplayed += 1,
        }
    }

    assert_eq!(cases.len(), 583);
    assert!(
        differences.is_empty(),
        "{} differences with the PHP:\n{}",
        differences.len(),
        differences.join("\n")
    );
    assert_eq!(unplayed, UNPLAYED_CASES);
}
