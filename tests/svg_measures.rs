//! THE INLINE SVG AGAINST THE PHP — `php-svg.json` holds 60 SVG, the options set on each one and what
//! `CacheFile::svg($options)` of blackcube/fileprovider gave back, measured with PHP 8.5 and libxml: namespaces,
//! entities, CDATA, comments, processing instructions, encodings, line ends, and 19 SVG libxml refuses. Each one is
//! stored, then asked here through `CacheFile::svg()`: what comes back is what the PHP gave, byte for byte, and what
//! libxml refuses comes back untouched.
//!
//! `php-svg-names.json` holds what `DOMElement::setAttribute()` does of the name of an option, measured with PHP 8.5
//! and libxml 2.9.13: the code points a name starts and goes on with, the names it refuses and under which error,
//! the characters `saveXML()` writes in a value.

mod support;

use std::sync::Arc;

use blackcube_fileprovider::{CacheFile, CacheFileOptions, FileConfig, FileProvider, FileProviderOptions, Filesystem};
use serde_json::Value;
use support::TestFiles;

/// A `CacheFile` on a local folder of the test, its cache in another one.
fn cache_file(files: &TestFiles) -> (FileProvider, CacheFile) {
    let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

    provider.add_filesystem("@blfs", Arc::new(files.create_local_filesystem(Some("storage"))));

    let cache_file = CacheFile::new(CacheFileOptions {
        file_provider: provider.clone(),
        cache_path: Some(files.path(Some("cache"))),
        cache_url: Some("/cache".to_string()),
    });

    (provider, cache_file)
}

/// The options of a case, in the order the measurement writes them.
fn options(case: &Value) -> Vec<(&str, &str)> {
    case["options"]
        .as_object()
        .expect("a case has options")
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str().expect("an option is a text")))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn every_measured_svg_is_written_as_the_php_writes_it() {
    let files = support::test_files();
    let (provider, cache_file) = cache_file(&files);
    let measurement = support::svg_measurement();
    let cases = measurement.as_array().expect("the measurement is a list");
    let mut differences = Vec::new();
    let mut refused = 0;

    for (index, case) in cases.iter().enumerate() {
        let path = format!("@blfs/svg/{index}.svg");
        let source = case["source"].as_str().expect("a case has a source");
        let output = case["output"].as_str().expect("a case has an output");

        provider
            .write(&path, source.as_bytes(), FileConfig::default())
            .await
            .expect("the SVG is stored");

        let svg = cache_file.from(&path).svg(&options(case), true).await.unwrap();

        if svg != output {
            differences.push(format!("{}:\n  here {svg:?}\n  PHP  {output:?}", case["name"]));
        }
        if case["changed"] == false {
            assert_eq!(
                output, source,
                "{}: what libxml refuses is measured untouched",
                case["name"]
            );
            refused += 1;
        }
    }

    assert_eq!(cases.len(), 60);
    assert_eq!(refused, 19);
    assert!(
        differences.is_empty(),
        "{} differences with the PHP:\n{}",
        differences.len(),
        differences.join("\n")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_svg_comes_back_as_it_is_stored_without_options() {
    let files = support::test_files();
    let (provider, cache_file) = cache_file(&files);
    let measurement = support::svg_measurement();

    for (index, case) in measurement
        .as_array()
        .expect("the measurement is a list")
        .iter()
        .enumerate()
    {
        let path = format!("@blfs/svg/{index}.svg");
        let source = case["source"].as_str().expect("a case has a source");

        provider
            .write(&path, source.as_bytes(), FileConfig::default())
            .await
            .expect("the SVG is stored");

        assert_eq!(
            cache_file.from(&path).svg(&[], true).await.unwrap(),
            source,
            "{}",
            case["name"]
        );
    }
}

/// `<svg/>` stored under `@blfs/root.svg`, for the options the measurement of the names sets on it.
async fn empty_root(provider: &FileProvider, cache_file: &CacheFile) -> CacheFile {
    provider
        .write("@blfs/root.svg", b"<svg/>", FileConfig::default())
        .await
        .expect("the SVG is stored");

    cache_file.from("@blfs/root.svg")
}

/// What `svg()` gives for one option, as the measurement writes it: the SVG, or `Class: message` when it is refused.
async fn told(cache_file: &CacheFile, name: &str, value: &str) -> String {
    match cache_file.svg(&[(name, value)], true).await {
        Ok(svg) => svg,
        Err(refused) => format!("{}: {}", refused.name(), refused.message()),
    }
}

/// The ranges of code points of the measurement under a key.
fn ranges(measurement: &Value, key: &str) -> Vec<(u32, u32)> {
    measurement[key]
        .as_array()
        .expect("the ranges are a list")
        .iter()
        .map(|range| {
            (
                u32::try_from(range[0].as_u64().expect("a range has a first code point")).unwrap(),
                u32::try_from(range[1].as_u64().expect("a range has a last code point")).unwrap(),
            )
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_name_of_an_option_is_taken_where_the_php_takes_it() {
    let files = support::test_files();
    let (provider, cache_file) = cache_file(&files);
    let root = empty_root(&provider, &cache_file).await;
    let measurement = support::svg_names_measurement();
    let mut taken = 0;
    let mut refused = 0;

    for (key, head, count) in [("start", "", 206), ("next", "a", 287)] {
        let ranges = ranges(&measurement, key);

        assert_eq!(ranges.len(), count);
        for (first, last) in &ranges {
            for code in [*first, *last] {
                let name = format!(
                    "{head}{}",
                    char::from_u32(code).expect("a measured code point is a character")
                );

                assert_eq!(
                    told(&root, &name, "v").await,
                    format!("<svg {name}=\"v\"/>"),
                    "{key} U+{code:04X}"
                );
                taken += 1;
            }
            // The code points that stand right before and right after a range are out of it.
            for code in [*first - 1, *last + 1] {
                let inside = ranges.iter().any(|(first, last)| (*first..=*last).contains(&code));

                if let Some(character) = char::from_u32(code).filter(|_| inside == false) {
                    assert_eq!(
                        told(&root, &format!("{head}{character}"), "v").await,
                        "DOMException: Invalid Character Error",
                        "{key} U+{code:04X}"
                    );
                    refused += 1;
                }
            }
        }
    }

    assert_eq!(taken, 2 * (206 + 287));
    assert!(refused > 206 + 287);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_measured_name_is_set_or_refused_as_the_php_does_it() {
    let files = support::test_files();
    let (provider, cache_file) = cache_file(&files);
    let root = empty_root(&provider, &cache_file).await;
    let measurement = support::svg_names_measurement();
    let names = measurement["names"].as_object().expect("the names are measured");

    for (written, expected) in names {
        let name = String::from_utf8(support::hex(written)).expect("a measured name is a text");

        assert_eq!(
            told(&root, &name, "v").await,
            expected.as_str().expect("what the PHP did is a text"),
            "{name:?}"
        );
    }

    assert_eq!(names.len(), 14);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_measured_character_is_written_in_a_value_as_the_php_writes_it() {
    let files = support::test_files();
    let (provider, cache_file) = cache_file(&files);
    let root = empty_root(&provider, &cache_file).await;
    let measurement = support::svg_names_measurement();
    let values = measurement["values"].as_object().expect("the values are measured");

    for (code, expected) in values {
        let character = u32::from_str_radix(code, 16)
            .ok()
            .and_then(char::from_u32)
            .expect("a measured code point is a character");

        assert_eq!(
            told(&root, "a", &format!("x{character}y")).await.into_bytes(),
            support::hex(expected.as_str().expect("what the PHP wrote is in hexadecimal")),
            "U+{code}"
        );
    }

    assert_eq!(values.len(), 11);
}
