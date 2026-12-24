//! CACHEFILE AGAINST THE PHP — `php-cache-file.json` holds what `CacheFile` of blackcube/fileprovider answered, PHP
//! 8.5 and GD 2.3.3, on 129 chains of calls over 21 stored files (an image under several names and folders, a file
//! without an extension, a hidden one, texts, an SVG, a PNG, a path without an alias): the URL it gives, what it
//! writes in its cache folder (length, head, SHA-1, size), or the error raised. Each chain is played again here, in
//! the order of the measurement and on one cache folder as the PHP played them, the stored files on local
//! filesystems as the measurement was taken.
//!
//! What is compared: the URLs and the errors as they are; what is written as it is — a stored file nothing is done
//! to, a file type icon — byte for byte, by its length and its SHA-1; an image that is rendered by its format and
//! its size, the pixels being the matter of `image_measures.rs`. Where the PHP ends the message of a missing setting
//! with where its configuration is set (`params.php`), the message stops here before it.

#![cfg(feature = "image")]

mod support;

use std::collections::BTreeSet;
use std::sync::Arc;

use blackcube_fileprovider::{
    CacheFile, CacheFileOptions, FileConfig, FileProvider, FileProviderError, FileProviderOptions, Filesystem,
};
use serde_json::Value;
use sha1::{Digest, Sha1};
use support::TestFiles;

/// The URL the cache folder of the measurement is served at.
const CACHE_URL: &str = "/cache";

/// `sha1()` of the PHP.
fn sha1(contents: &[u8]) -> String {
    support::bin2hex(Sha1::digest(contents).as_slice())
}

/// The content of a kind of stored file of the measurement.
fn content(measurement: &Value, kind: &str) -> Vec<u8> {
    match kind {
        "photo" => support::test_image(),
        "text" => measurement["text"]
            .as_str()
            .expect("the measurement has a text")
            .as_bytes()
            .to_vec(),
        kind => support::hex(measurement[kind].as_str().expect("a content of the measurement")),
    }
}

/// The provider of the measurement: `@blfs` and `@bltmp` on local folders of the test, its files written.
async fn measured_provider(files: &TestFiles, measurement: &Value) -> FileProvider {
    let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

    provider.add_filesystem("@blfs", Arc::new(files.create_local_filesystem(Some("storage"))));
    provider.add_filesystem("@bltmp", Arc::new(files.create_local_filesystem(Some("tmp"))));
    for (path, kind) in measurement["files"].as_object().expect("the measurement has files") {
        provider
            .write(
                path,
                &content(measurement, kind.as_str().expect("a kind of content")),
                FileConfig::default(),
            )
            .await
            .expect("a file of the measurement is written");
    }

    provider
}

/// A size of the measurement, `None` for `null` and for a size left out.
fn size(arguments: &[Value], index: usize) -> Option<u32> {
    arguments
        .get(index)
        .and_then(Value::as_u64)
        .map(|size| u32::try_from(size).expect("a size of the measurement"))
}

/// The `CacheFile` with one more call of the measurement, its arguments left out taking the defaults of the PHP.
fn stack(cache_file: &CacheFile, call: &Value) -> CacheFile {
    let arguments = call.as_array().expect("a call is a list");
    let text = |index: usize| arguments.get(index).and_then(Value::as_str);
    let integer = |index: usize| arguments.get(index).and_then(Value::as_i64);
    let required = |index: usize| size(arguments, index).expect("a size is told");

    match text(0).expect("a call has a name") {
        "scale" => cache_file.scale(size(arguments, 1), size(arguments, 2)),
        "cover" => cache_file.cover(required(1), required(2)),
        "pad" => cache_file.pad(required(1), required(2), text(3).unwrap_or("#000000")),
        "crop" => cache_file.crop(required(1), required(2), integer(3), integer(4)),
        "rotate" => cache_file.rotate(arguments[1].as_f64().expect("a rotation has an angle")),
        "flip" => cache_file.flip(text(1).unwrap_or("horizontal")),
        "grayscale" => cache_file.grayscale(),
        "blur" => cache_file.blur(integer(1).unwrap_or(5)),
        "watermark" => cache_file.watermark(
            text(1).expect("a watermark has a file"),
            text(2).unwrap_or("bottom-right"),
            integer(3).unwrap_or(10),
        ),
        "quality" => cache_file.quality(integer(1).expect("a quality is a number")),
        "format" => cache_file.format(text(1).expect("a format is a text")),
        "webp" => cache_file.webp(),
        "png" => cache_file.png(),
        "jpg" => cache_file.jpg(),
        "thumbnail" => cache_file.thumbnail(size(arguments, 1), size(arguments, 2)),
        name => panic!("the measurement tells a call this test does not know: {name}"),
    }
}

/// The `CacheFile` of a case: the configured one for a case without a file, a clone for its file otherwise, its
/// calls stacked.
fn stacked(cache_file: &CacheFile, case: &Value) -> CacheFile {
    let from = match case["file"].as_str() {
        Some(file) => cache_file.from(file),
        None => cache_file.clone(),
    };

    case["calls"]
        .as_array()
        .expect("a case has calls")
        .iter()
        .fold(from, |cache_file, call| stack(&cache_file, call))
}

/// The SHA-1 of what the PHP writes as it is: the stored contents, and whatever a text or an SVG gives — itself or
/// a file type icon.
fn untouched(measurement: &Value) -> BTreeSet<String> {
    let files = measurement["files"].as_object().expect("the measurement has files");
    let mut untouched: BTreeSet<String> = ["photo", "text", "svg", "png"]
        .iter()
        .map(|kind| sha1(&content(measurement, kind)))
        .collect();

    for case in measurement["cases"].as_array().expect("the measurement has cases") {
        let kind = case["file"].as_str().and_then(|file| files.get(file));

        if let (Some(kind), Some(written)) = (kind, case["sha1"].as_str())
            && (kind == "text" || kind == "svg")
        {
            untouched.insert(written.to_string());
        }
    }

    untouched
}

/// What differs between a file of the cache folder and what the PHP measured of its own.
fn compare_cached(case: &Value, untouched: &BTreeSet<String>, cached: &[u8]) -> Vec<String> {
    let mut differences = Vec::new();
    let measured = case["sha1"].as_str().expect("a cached file has a SHA-1");

    if untouched.contains(measured) == true {
        if sha1(cached) != measured || Some(cached.len() as u64) != case["length"].as_u64() {
            differences.push(format!(
                "{} bytes {}, the PHP {} bytes {measured}",
                cached.len(),
                sha1(cached),
                case["length"]
            ));
        }
    } else {
        let head = support::hex(case["head"].as_str().expect("a cached file has a head"));
        let format = image::guess_format(cached).ok();

        if format.is_none() == true || format != image::guess_format(&head).ok() {
            differences.push(format!("format {format:?}, head of the PHP {}", case["head"]));
        } else {
            let size = image::load_from_memory(cached)
                .map(|image| [u64::from(image.width()), u64::from(image.height())])
                .ok();

            if size
                != Some([
                    case["width"].as_u64().unwrap_or(0),
                    case["height"].as_u64().unwrap_or(0),
                ])
            {
                differences.push(format!("size {size:?}, the PHP {}x{}", case["width"], case["height"]));
            }
        }
    }

    differences
}

/// What differs between an answer and the case of the measurement. `cache_path` is the cache folder of the test.
fn compare(
    case: &Value,
    untouched: &BTreeSet<String>,
    cache_path: &str,
    answer: Result<String, FileProviderError>,
) -> Vec<String> {
    let error = case.get("error").filter(|error| error.is_null() == false);

    match (error, answer) {
        (Some(error), Err(refused)) => {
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
        (Some(error), Ok(url)) => vec![format!("URL {url:?}, the PHP raises {error}")],
        (None, Err(refused)) => vec![format!(
            "error {}: {}, the PHP gives {}",
            refused.name(),
            refused.message(),
            case["url"]
        )],
        (None, Ok(url)) if case["url"] != url.as_str() => vec![format!("URL {url:?}, the PHP {}", case["url"])],
        (None, Ok(url)) if url.is_empty() == true => Vec::new(),
        (None, Ok(url)) => match std::fs::read(format!("{cache_path}{}", &url[CACHE_URL.len()..])) {
            Ok(cached) => compare_cached(case, untouched, &cached),
            Err(error) => vec![format!("nothing in the cache folder for {url:?}: {error}")],
        },
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_case_of_the_measurement_answers_as_the_php() {
    let files = support::test_files();
    let measurement = support::cache_file_measurement();
    let provider = measured_provider(&files, &measurement).await;
    let cache_path = files.path(Some("cache"));
    let cache_file = CacheFile::new(CacheFileOptions {
        file_provider: provider,
        cache_path: Some(cache_path.clone()),
        cache_url: Some(CACHE_URL.to_string()),
    });
    let untouched = untouched(&measurement);
    let cases = measurement["cases"].as_array().expect("the measurement has cases");
    let mut differences = Vec::new();

    for (index, case) in cases.iter().enumerate() {
        let answer = stacked(&cache_file, case).get_url().await;

        for difference in compare(case, &untouched, &cache_path, answer) {
            differences.push(format!("#{index} {} {}: {difference}", case["file"], case["calls"]));
        }
    }

    assert_eq!(cases.len(), 129);
    assert!(
        differences.is_empty(),
        "{} differences with the PHP:\n{}",
        differences.len(),
        differences.join("\n")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_setting_is_refused_as_the_php_refuses_it() {
    let files = support::test_files();
    let measurement = support::cache_file_measurement();
    let provider = measured_provider(&files, &measurement).await;
    let settings = measurement["settings"]
        .as_array()
        .expect("the measurement has settings");

    for case in settings {
        let cache_file = CacheFile::new(CacheFileOptions {
            file_provider: provider.clone(),
            cache_path: (case["cachePath"] == true).then_some(files.path(Some("cache"))),
            cache_url: (case["cacheUrl"] == true).then_some(CACHE_URL.to_string()),
        });
        let answer = stacked(&cache_file, case).get_url().await;

        match (case.get("error"), answer) {
            (Some(error), Err(refused)) => {
                let message = error[1].as_str().expect("an error has a message");

                assert_eq!(error[0], refused.name(), "{case}");
                assert!(message.starts_with(refused.message()) == true, "{case}");
                assert!(
                    message[refused.message().len()..].starts_with(" Set cache.") == true,
                    "{case}"
                );
            }
            (None, Ok(url)) => assert_eq!(case["url"], url.as_str(), "{case}"),
            (_, answer) => panic!("{answer:?}, the PHP {case}"),
        }
    }

    assert_eq!(settings.len(), 6);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_trailing_slashes_of_the_settings_are_trimmed_as_the_php_trims_them() {
    let files = support::test_files();
    let measurement = support::cache_file_measurement();
    let provider = measured_provider(&files, &measurement).await;
    let cache_file = CacheFile::new(CacheFileOptions {
        file_provider: provider,
        cache_path: Some(format!("{}///", files.path(Some("cache")))),
        cache_url: Some("https://cdn.example.test/cache//".to_string()),
    });

    let url = cache_file
        .from("@blfs/contents/12/photo.jpg")
        .cover(10, 10)
        .get_url()
        .await
        .unwrap();

    assert_eq!(measurement["trailingSlashes"]["url"], url.as_str());
    assert!(
        std::fs::metadata(files.path(Some("cache/contents/12/photo-290bba.jpg"))).is_ok() == true,
        "the derived file is in the cache folder"
    );
}
