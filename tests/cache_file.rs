//! CACHEFILE — `Provider/CacheFileCest` of blackcube/fileprovider, case for case under their names: the inline SVG
//! and its options, the URL of a cached SVG, the thumbnails. Where the Cest sets the private `path` of a `CacheFile`
//! it built, the path is told here by `from()`; where it calls `svg()` with its defaults, `svg(&[], true)` is called.
//! Then the rules of the port the Cest leaves aside: the SVG written as it is under its relative path, a cached file
//! that is not rendered again, the mode of the folders of the cache, the clones.

mod support;

use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

use blackcube_fileprovider::{CacheFile, CacheFileOptions, FileConfig, FileProvider, FileProviderOptions, Filesystem};
use support::TestFiles;

/// The `_before()` of the Cest: `@blfs` on a folder of the test, the two SVG and the image of the tests written in
/// it.
async fn cache_provider(files: &TestFiles) -> FileProvider {
    let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

    provider.add_filesystem("@blfs", files.create_filesystem(Some("storage")));
    for (path, contents) in [
        ("@blfs/simple.svg", support::test_simple_svg()),
        ("@blfs/svgrepo.svg", support::test_svgrepo_svg()),
        ("@blfs/image.jpg", support::test_image()),
    ] {
        provider
            .write(path, &contents, FileConfig::default())
            .await
            .expect("a file of the tests is written");
    }

    provider
}

/// The folder of the cache of a test.
fn cache_dir(files: &TestFiles) -> String {
    files.path(Some("cache"))
}

/// `createCacheFile()` of the Cest: the cache in a folder of the test, served at `/cache`.
fn create_cache_file(files: &TestFiles, provider: &FileProvider) -> CacheFile {
    CacheFile::new(CacheFileOptions {
        file_provider: provider.clone(),
        cache_path: Some(cache_dir(files)),
        cache_url: Some("/cache".to_string()),
    })
}

/// `basename()` of the PHP, on a URL.
fn basename(url: &str) -> &str {
    url.rsplit('/').next().unwrap_or(url)
}

/// `cachedImageSize()` of the Cest: the dimensions of the file written in the cache folder for the given URL.
#[cfg(feature = "image")]
fn cached_image_size(files: &TestFiles, url: &str) -> (u32, u32) {
    let image = image::load_from_memory(
        &std::fs::read(format!("{}/{}", cache_dir(files), basename(url))).expect("the cached file is read"),
    )
    .expect("the cached file is an image");

    (image.width(), image.height())
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_returns_inline_content() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/simple.svg");

    let result = cache_file.svg(&[], true).await.unwrap();

    assert!(result.contains("<svg") == true);
    assert!(result.contains("<circle") == true);
    assert!(result.contains("fill=\"red\"") == true);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_with_class_option() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/simple.svg");

    let result = cache_file
        .svg(&[("class", "w-5 h-5 text-primary")], true)
        .await
        .unwrap();

    assert!(result.contains("class=\"w-5 h-5 text-primary\"") == true);
    assert!(result.contains("<circle") == true);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_with_multiple_options() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/simple.svg");

    let result = cache_file
        .svg(&[("class", "icon"), ("id", "my-icon"), ("data-tooltip", "Hello")], true)
        .await
        .unwrap();

    assert!(result.contains("class=\"icon\"") == true);
    assert!(result.contains("id=\"my-icon\"") == true);
    assert!(result.contains("data-tooltip=\"Hello\"") == true);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_without_options_returns_original() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/simple.svg");

    let result = cache_file.svg(&[], true).await.unwrap();

    assert!(result.contains("<circle cx=\"50\" cy=\"50\" r=\"40\" fill=\"red\"/>") == true);
    assert!(result.contains("viewBox=\"0 0 100 100\"") == true);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_file_returns_url() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/simple.svg");

    let result = cache_file.svg_file().await.unwrap();

    assert!(result.contains("/cache/simple.svg") == true);
    assert!(result.contains("<svg") == false);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_inline_false_returns_url() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/simple.svg");

    let result = cache_file.svg(&[], false).await.unwrap();

    assert_eq!(cache_file.svg_file().await.unwrap(), result);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_repo_returns_inline_content() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/svgrepo.svg");

    let result = cache_file.svg(&[], true).await.unwrap();

    assert!(result.contains("<svg") == true);
    assert!(result.contains("viewBox=\"0 0 36 36\"") == true);
    assert!(result.contains("fill=\"#F4900C\"") == true);
    assert!(result.contains("fill=\"#E1E8ED\"") == true);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_repo_with_class_overrides_existing() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/svgrepo.svg");

    let result = cache_file
        .svg(&[("class", "w-5 h-5 text-primary-700")], true)
        .await
        .unwrap();

    assert!(result.contains("class=\"w-5 h-5 text-primary-700\"") == true);
    assert!(result.contains("iconify iconify--twemoji") == false);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_repo_with_options_preserves_existing_attributes() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/svgrepo.svg");

    let result = cache_file.svg(&[("class", "custom")], true).await.unwrap();

    assert!(result.contains("aria-hidden=\"true\"") == true);
    assert!(result.contains("role=\"img\"") == true);
    assert!(result.contains("preserveAspectRatio=\"xMidYMid meet\"") == true);
    assert!(result.contains("<path") == true);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_repo_with_multiple_options_overrides_and_adds() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/svgrepo.svg");

    let result = cache_file
        .svg(
            &[
                ("class", "icon-small"),
                ("width", "24px"),
                ("height", "24px"),
                ("aria-label", "Weather icon"),
            ],
            true,
        )
        .await
        .unwrap();

    assert!(result.contains("class=\"icon-small\"") == true);
    assert!(result.contains("width=\"24px\"") == true);
    assert!(result.contains("height=\"24px\"") == true);
    assert!(result.contains("aria-label=\"Weather icon\"") == true);
    assert!(result.contains("800px") == false);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_repo_file_returns_url() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/svgrepo.svg");

    let result = cache_file.svg_file().await.unwrap();

    assert!(result.contains("/cache/svgrepo.svg") == true);
    assert!(result.contains("<svg") == false);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_with_empty_path_returns_empty() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("");

    assert_eq!(cache_file.svg(&[], true).await.unwrap(), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_with_null_path_returns_empty() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider);

    assert_eq!(cache_file.svg(&[], true).await.unwrap(), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_with_non_existent_file_returns_empty() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/does-not-exist.svg");

    assert_eq!(cache_file.svg(&[], true).await.unwrap(), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_without_cache_path_throws() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = CacheFile::new(CacheFileOptions {
        file_provider: provider.clone(),
        cache_path: None,
        cache_url: Some("/cache".to_string()),
    })
    .from("@blfs/simple.svg");

    let refused = cache_file.svg(&[], true).await.unwrap_err();

    assert_eq!(refused.name(), "RuntimeException");
    assert_eq!(refused.message(), "cachePath is not configured.");
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_without_cache_url_throws() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = CacheFile::new(CacheFileOptions {
        file_provider: provider.clone(),
        cache_path: Some(cache_dir(&files)),
        cache_url: None,
    })
    .from("@blfs/simple.svg");

    let refused = cache_file.svg(&[], true).await.unwrap_err();

    assert_eq!(refused.name(), "RuntimeException");
    assert_eq!(refused.message(), "cacheUrl is not configured.");
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_caches_file_on_disk() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/simple.svg");

    cache_file.svg(&[], true).await.unwrap();

    assert!(std::fs::metadata(format!("{}/simple.svg", cache_dir(&files))).is_ok() == true);
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_uses_existing_cache() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;

    create_cache_file(&files, &provider)
        .from("@blfs/simple.svg")
        .svg(&[], true)
        .await
        .unwrap();
    std::fs::write(
        format!("{}/simple.svg", cache_dir(&files)),
        "<svg><text>cached</text></svg>",
    )
    .unwrap();

    let result = create_cache_file(&files, &provider)
        .from("@blfs/simple.svg")
        .svg(&[], true)
        .await
        .unwrap();

    assert!(result.contains("<text>cached</text>") == true);
}

#[cfg(feature = "image")]
#[tokio::test(flavor = "multi_thread")]
async fn thumbnail_with_width_only_is_square() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/image.jpg");

    let url = cache_file.thumbnail(Some(120), None).get_url().await.unwrap();

    assert_ne!(url, "");
    assert_eq!(cached_image_size(&files, &url), (120, 120));
}

#[cfg(feature = "image")]
#[tokio::test(flavor = "multi_thread")]
async fn thumbnail_with_height_only_is_square() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/image.jpg");

    let url = cache_file.thumbnail(None, Some(90)).get_url().await.unwrap();

    assert_ne!(url, "");
    assert_eq!(cached_image_size(&files, &url), (90, 90));
}

// What the port rules and the Cest does not measure.

/// Measured on `applySvgOptions()` of the PHP 8.5 with `['class' => 'icon', 'a b' => 'v']`: `<html/>` and
/// `<svg><a></svg>` come back untouched, `<svg/>` throws `DOMException: Invalid Character Error`.
#[tokio::test(flavor = "multi_thread")]
async fn an_option_name_xml_does_not_take_is_refused_only_where_there_is_a_root_to_set_it_on() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider);
    let options = [("class", "icon"), ("a b", "v")];

    for svg in ["<html/>", "<svg><a></svg>"] {
        provider
            .write("@blfs/untouched.svg", svg.as_bytes(), FileConfig::default())
            .await
            .unwrap();
        std::fs::remove_file(format!("{}/untouched.svg", cache_dir(&files))).unwrap_or_default();

        assert_eq!(
            cache_file
                .from("@blfs/untouched.svg")
                .svg(&options, true)
                .await
                .unwrap(),
            svg
        );
    }

    provider
        .write("@blfs/root.svg", b"<svg/>", FileConfig::default())
        .await
        .unwrap();

    let refused = cache_file.from("@blfs/root.svg").svg(&options, true).await.unwrap_err();

    assert_eq!(refused.name(), "DOMException");
    assert_eq!(refused.message(), "Invalid Character Error");
    assert_eq!(
        cache_file.from("@blfs/root.svg").svg(&options, false).await.unwrap(),
        "/cache/root.svg"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_file_writes_the_stored_svg_as_it_is_under_its_relative_path() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;

    provider
        .write(
            "@blfs/icons/simple.svg",
            &support::test_simple_svg(),
            FileConfig::default(),
        )
        .await
        .unwrap();

    let url = create_cache_file(&files, &provider)
        .from("@blfs/icons/simple.svg")
        .grayscale()
        .svg_file()
        .await
        .unwrap();

    assert_eq!(url, "/cache/icons/simple.svg");
    assert_eq!(
        std::fs::read(format!("{}/icons/simple.svg", cache_dir(&files))).unwrap(),
        support::test_simple_svg()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_is_in_the_cache_is_not_rendered_again() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let url = create_cache_file(&files, &provider)
        .from("@blfs/image.jpg")
        .scale(Some(100), None)
        .get_url()
        .await
        .unwrap();
    let cached_path = format!("{}/{}", cache_dir(&files), basename(&url));

    std::fs::write(&cached_path, "cached").unwrap();

    let again = create_cache_file(&files, &provider)
        .from("@blfs/image.jpg")
        .scale(Some(100), None)
        .get_url()
        .await
        .unwrap();

    assert_eq!(again, url);
    assert_eq!(std::fs::read(&cached_path).unwrap(), b"cached");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_folders_of_the_cache_are_created_with_the_0775_mode_the_umask_applied() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let reference = files.path(Some("reference"));

    provider
        .write(
            "@blfs/images/2026/photo.jpg",
            &support::test_image(),
            FileConfig::default(),
        )
        .await
        .unwrap();
    create_cache_file(&files, &provider)
        .from("@blfs/images/2026/photo.jpg")
        .get_url()
        .await
        .unwrap();
    std::fs::DirBuilder::new().mode(0o775).create(&reference).unwrap();

    let mode = |path: &str| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;

    assert_eq!(mode(&format!("{}/images", cache_dir(&files))), mode(&reference));
    assert_eq!(mode(&format!("{}/images/2026", cache_dir(&files))), mode(&reference));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_configured_instance_and_the_chain_in_progress_do_not_change() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let configured = create_cache_file(&files, &provider);
    let image = configured.from("@blfs/image.jpg");
    let scaled = image.scale(Some(1600), None);
    let thumbnail = scaled.thumbnail(Some(40), None);

    let plain_url = image.get_url().await.unwrap();
    let scaled_url = scaled.get_url().await.unwrap();

    assert_eq!(configured.get_url().await.unwrap(), "");
    // substr(sha1('image.jpg'), 0, 6) and substr(sha1('image.jpg|scale-1600x0'), 0, 6) of the PHP.
    assert_eq!(plain_url, "/cache/image-42573d.jpg");
    assert_eq!(scaled_url, "/cache/image-1617b7.jpg");
    assert_ne!(thumbnail.get_url().await.unwrap(), scaled_url);
    assert_eq!(scaled.get_url().await.unwrap(), scaled_url);
    assert_eq!(thumbnail.from("@blfs/image.jpg").get_url().await.unwrap(), plain_url);
}
