//! CACHEFILE — `Provider/CacheFileCest` of blackcube/fileprovider, case for case under their names: the URL of a
//! cached SVG and the thumbnails. Where the Cest sets the private `path` of a `CacheFile` it built, the path is told
//! here by `from()`. Then the rules of the port the Cest leaves aside: what `svg_file()` writes and when it writes
//! nothing, a cached file that is not rendered again, the mode of the folders of the cache, the clones.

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
async fn svg_file_returns_url() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider).from("@blfs/simple.svg");

    let result = cache_file.svg_file().await.unwrap();

    assert!(result.contains("/cache/simple.svg") == true);
    assert!(result.contains("<svg") == false);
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
async fn svg_file_uses_the_file_the_cache_holds() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cached_path = format!("{}/simple.svg", cache_dir(&files));

    create_cache_file(&files, &provider)
        .from("@blfs/simple.svg")
        .svg_file()
        .await
        .unwrap();
    std::fs::write(&cached_path, "<svg><text>cached</text></svg>").unwrap();

    let url = create_cache_file(&files, &provider)
        .from("@blfs/simple.svg")
        .svg_file()
        .await
        .unwrap();

    assert_eq!(url, "/cache/simple.svg");
    assert_eq!(std::fs::read(&cached_path).unwrap(), b"<svg><text>cached</text></svg>");
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_file_is_empty_without_a_path_with_an_empty_path_for_a_missing_file() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let cache_file = create_cache_file(&files, &provider);

    assert_eq!(cache_file.svg_file().await.unwrap(), "");
    assert_eq!(cache_file.from("").svg_file().await.unwrap(), "");
    assert_eq!(
        cache_file.from("@blfs/does-not-exist.svg").svg_file().await.unwrap(),
        ""
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn svg_file_is_refused_without_a_cache_path_or_a_cache_url() {
    let files = support::test_files();
    let provider = cache_provider(&files).await;
    let without_path = CacheFile::new(CacheFileOptions {
        file_provider: provider.clone(),
        cache_path: None,
        cache_url: Some("/cache".to_string()),
    });
    let without_url = CacheFile::new(CacheFileOptions {
        file_provider: provider.clone(),
        cache_path: Some(cache_dir(&files)),
        cache_url: None,
    });

    let refused = without_path.from("@blfs/simple.svg").svg_file().await.unwrap_err();
    assert_eq!(refused.name(), "RuntimeException");
    assert_eq!(refused.message(), "cachePath is not configured.");

    let refused = without_url.from("@blfs/simple.svg").svg_file().await.unwrap_err();
    assert_eq!(refused.name(), "RuntimeException");
    assert_eq!(refused.message(), "cacheUrl is not configured.");

    assert_eq!(
        without_path.from("@blfs/does-not-exist.svg").svg_file().await.unwrap(),
        ""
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
