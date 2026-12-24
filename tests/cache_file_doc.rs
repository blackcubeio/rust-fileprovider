//! THE EXAMPLES OF THE DOCUMENTATION — `DocExamples/CacheFileDocCest` of blackcube/fileprovider, case for case
//! under their names. `@blfs/images/photo.jpg`, the image of the tests of the PHP, and the two
//! SVG, `@blfs/icons/check.svg` and `@blfs/icons/weather.svg`, are written before each case. Where the Cest sets the
//! private `path` of a `CacheFile` it built, the path is told here by `from()`; where it casts the `CacheFile` to a
//! string, `get_url()` is awaited.

mod support;

use blackcube_fileprovider::{
    CacheFile, CacheFileOptions, FileConfig, FileProvider, FileProviderError, FileProviderOptions, Filesystem,
};
use support::TestFiles;

/// `_before()` of the Cest: `@blfs` on a folder of the test, its image and its two SVG.
async fn provider(files: &TestFiles) -> Result<FileProvider, FileProviderError> {
    let mut provider = FileProvider::new(FileProviderOptions::default())?;

    provider.add_filesystem("@blfs", files.create_filesystem(Some("storage")));
    provider
        .write("@blfs/images/photo.jpg", &support::test_image(), FileConfig::default())
        .await?;
    provider
        .write(
            "@blfs/icons/check.svg",
            &support::test_simple_svg(),
            FileConfig::default(),
        )
        .await?;
    provider
        .write(
            "@blfs/icons/weather.svg",
            &support::test_svgrepo_svg(),
            FileConfig::default(),
        )
        .await?;

    Ok(provider)
}

/// `createCacheFile()` of the Cest, then its `setPath()`: the cache in a folder of the test, served at `/cache`.
async fn cache_file(files: &TestFiles, path: &str) -> Result<CacheFile, FileProviderError> {
    let cache_file = CacheFile::new(CacheFileOptions {
        file_provider: provider(files).await?,
        cache_path: Some(files.path(Some("cache"))),
        cache_url: Some("/cache".to_string()),
    });

    Ok(cache_file.from(path))
}

#[tokio::test]
async fn constructor() -> Result<(), FileProviderError> {
    let files = support::test_files();

    let cache_file = CacheFile::new(CacheFileOptions {
        file_provider: provider(&files).await?,
        cache_path: Some(files.path(Some("cache"))),
        cache_url: Some("/cache".to_string()),
    });

    assert_eq!(cache_file.get_url().await?, "");

    Ok(())
}

#[tokio::test]
async fn to_string_returns_url() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.get_url().await?;
    assert!(url.contains("/cache/") == true);
    assert!(url.contains("photo") == true);
    assert!(url.contains(".jpg") == true);

    Ok(())
}

#[tokio::test]
async fn to_string_empty_on_missing_file() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/missing.jpg").await?;

    assert_eq!(cache_file.get_url().await?, "");

    Ok(())
}

#[tokio::test]
async fn scale() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.scale(Some(100), None).get_url().await?;
    assert!(url.contains("/cache/") == true);
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn cover() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.cover(100, 75).get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn pad() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.pad(100, 100, "#ffffff").get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn crop() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.crop(50, 50, None, None).get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn rotate() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.rotate(90.0).get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn flip() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.flip("horizontal").get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn greyscale() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.grayscale().get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn blur() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.blur(10).get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn quality() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.quality(75).get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn format() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.format("webp").get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn webp_shortcut() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.webp().get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn png_shortcut() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.png().get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn jpg_shortcut() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.jpg().get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn chaining() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file
        .cover(100, 75)
        .grayscale()
        .quality(85)
        .webp()
        .get_url()
        .await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn thumbnail_image() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;

    let url = cache_file.thumbnail(Some(100), Some(100)).get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn thumbnail_svg() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/icons/check.svg").await?;

    let url = cache_file.thumbnail(Some(100), Some(100)).get_url().await?;
    assert!(url.is_empty() == false);

    Ok(())
}

#[tokio::test]
async fn svg_inline() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/icons/check.svg").await?;

    let svg_content = cache_file.svg(&[], true).await?;
    assert!(svg_content.contains("<svg") == true);
    assert!(svg_content.contains("<circle") == true);

    Ok(())
}

#[tokio::test]
async fn svg_with_class() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/icons/check.svg").await?;

    let svg_content = cache_file.svg(&[("class", "w-5 h-5 text-primary-700")], true).await?;
    assert!(svg_content.contains("class=\"w-5 h-5 text-primary-700\"") == true);

    Ok(())
}

#[tokio::test]
async fn svg_with_multiple_attributes() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/icons/check.svg").await?;

    let svg_content = cache_file
        .svg(
            &[
                ("class", "icon"),
                ("aria-hidden", "true"),
                ("width", "24px"),
                ("height", "24px"),
            ],
            true,
        )
        .await?;
    assert!(svg_content.contains("class=\"icon\"") == true);
    assert!(svg_content.contains("aria-hidden=\"true\"") == true);
    assert!(svg_content.contains("width=\"24px\"") == true);
    assert!(svg_content.contains("height=\"24px\"") == true);

    Ok(())
}

#[tokio::test]
async fn svg_inline_false() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/icons/check.svg").await?;

    let url = cache_file.svg(&[], false).await?;
    assert!(url.contains("/cache/") == true);
    assert!(url.contains("<svg") == false);

    Ok(())
}

#[tokio::test]
async fn svg_file() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/icons/check.svg").await?;

    let url = cache_file.svg_file().await?;
    assert!(url.contains("/cache/") == true);
    assert!(url.contains("<svg") == false);

    Ok(())
}

#[tokio::test]
async fn svg_with_real_world_svg() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/icons/weather.svg").await?;

    let svg_content = cache_file
        .svg(&[("class", "w-5 h-5 text-primary-700 dark:text-primary-400")], true)
        .await?;
    assert!(svg_content.contains("class=\"w-5 h-5 text-primary-700 dark:text-primary-400\"") == true);
    assert!(svg_content.contains("iconify iconify--twemoji") == false);
    assert!(svg_content.contains("aria-hidden=\"true\"") == true);
    assert!(svg_content.contains("role=\"img\"") == true);

    Ok(())
}

/// The Cest tells three instances apart; here a clone is a value of its own, and the one it was taken from answers
/// after as it answered before.
#[tokio::test]
async fn fluent_immutability() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = cache_file(&files, "@blfs/images/photo.jpg").await?;
    let url = cache_file.get_url().await?;

    let scaled = cache_file.scale(Some(100), None);
    let covered = cache_file.cover(100, 75);

    assert_eq!(cache_file.get_url().await?, url);
    assert_ne!(scaled.get_url().await?, url);
    assert_ne!(covered.get_url().await?, url);
    assert_ne!(scaled.get_url().await?, covered.get_url().await?);

    Ok(())
}

#[tokio::test]
async fn throws_without_cache_path() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = CacheFile::new(CacheFileOptions {
        file_provider: provider(&files).await?,
        cache_path: None,
        cache_url: Some("/cache".to_string()),
    })
    .from("@blfs/images/photo.jpg");

    let refused = cache_file.get_url().await.unwrap_err();

    assert_eq!(refused.name(), "RuntimeException");

    Ok(())
}

#[tokio::test]
async fn throws_without_cache_url() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let cache_file = CacheFile::new(CacheFileOptions {
        file_provider: provider(&files).await?,
        cache_path: Some(files.path(Some("cache"))),
        cache_url: None,
    })
    .from("@blfs/images/photo.jpg");

    let refused = cache_file.get_url().await.unwrap_err();

    assert_eq!(refused.name(), "RuntimeException");

    Ok(())
}
