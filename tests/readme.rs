//! THE EXAMPLES OF THE README — the images, the derived files and the inline SVG, played as the README writes them:
//! what it tells in its comments is what comes out here. The two hashes are the ones `sha1()` of the PHP gives for
//! `images/photo.jpg` and for `images/photo.jpg|scale-1600x0`.

mod support;

use blackcube_fileprovider::{
    CacheFile, CacheFileOptions, FileConfig, FileProvider, FileProviderError, FileProviderOptions, Filesystem,
};
use support::TestFiles;

/// `@blfs` on a folder of the test, with the files the README names.
async fn provider(files: &TestFiles) -> Result<FileProvider, FileProviderError> {
    let mut provider = FileProvider::new(FileProviderOptions::default())?;

    provider.add_filesystem("@blfs", files.create_filesystem(Some("storage")));
    for (path, contents) in [
        ("@blfs/images/photo.jpg", support::test_image()),
        ("@blfs/icons/check.svg", support::test_simple_svg()),
        ("@blfs/documents/report.pdf", b"%PDF-1.4".to_vec()),
    ] {
        provider.write(path, &contents, FileConfig::default()).await?;
    }

    Ok(provider)
}

/// The `CacheFile` of the README: its cache in a folder of the test, served at `/assets`.
fn cache_file(files: &TestFiles, provider: &FileProvider) -> CacheFile {
    CacheFile::new(CacheFileOptions {
        file_provider: provider.clone(),
        cache_path: Some(files.path(Some("assets"))),
        cache_url: Some("/assets".to_string()),
    })
}

#[cfg(feature = "image")]
#[tokio::test(flavor = "multi_thread")]
async fn images() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;
    let bytes = support::test_image();

    let thumbnail = provider
        .cover(300, 200)
        .quality(80)
        .read("@blfs/images/photo.jpg")
        .await?;
    let rendered = image::load_from_memory(&thumbnail).expect("what is read is an image");

    assert_eq!(image::guess_format(&thumbnail).ok(), Some(image::ImageFormat::Jpeg));
    assert_eq!((rendered.width(), rendered.height()), (300, 200));
    assert_eq!(provider.read("@blfs/images/photo.jpg").await?, bytes);

    provider
        .scale(Some(1600), None)
        .format("webp")
        .write("@blfs/images/photo.webp", &bytes, FileConfig::default())
        .await?;

    assert_eq!(
        image::guess_format(&provider.read("@blfs/images/photo.webp").await?).ok(),
        Some(image::ImageFormat::WebP)
    );

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn derived_files() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;
    let cache_file = cache_file(&files, &provider);

    let url = cache_file.from("@blfs/images/photo.jpg").get_url().await?;
    assert_eq!(url, "/assets/images/photo-1a9f69.jpg");

    let scaled = cache_file
        .from("@blfs/images/photo.jpg")
        .scale(Some(1600), None)
        .get_url()
        .await?;
    assert_eq!(scaled, "/assets/images/photo-8f75f0.jpg");

    let preview = cache_file
        .from("@blfs/documents/report.pdf")
        .thumbnail(Some(200), None)
        .get_url()
        .await?;
    assert!(preview.starts_with("/assets/documents/report-") == true);
    assert!(preview.ends_with(".png") == true);

    let icon = CacheFile::filetype_icon("pdf");
    let cached = format!("{}{}", files.path(Some("assets")), &preview["/assets".len()..]);
    assert!(icon.starts_with(b"\x89PNG\r\n\x1a\n") == true);
    assert_eq!(std::fs::read(cached).unwrap(), icon);
    assert_eq!(CacheFile::filetype_icon("unknown"), CacheFile::filetype_icon("file"));

    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn inline_svg() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;
    let cache_file = cache_file(&files, &provider);

    let icon = cache_file
        .from("@blfs/icons/check.svg")
        .svg(&[("class", "w-5 h-5"), ("aria-hidden", "true")], true)
        .await?;
    assert!(
        icon.starts_with(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"100\" viewBox=\"0 0 100 100\" \
             class=\"w-5 h-5\" aria-hidden=\"true\">"
        ) == true
    );
    assert!(icon.ends_with("</svg>") == true);

    let url = cache_file.from("@blfs/icons/check.svg").svg_file().await?;
    assert_eq!(url, "/assets/icons/check.svg");

    Ok(())
}
