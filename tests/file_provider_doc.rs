//! THE EXAMPLES OF THE DOCUMENTATION — `DocExamples/FileProviderDocCest` of blackcube/fileprovider, the cases on the
//! files, under their names: the quickstart of the README and the API of the provider. `@blfs/image.jpg`, the image
//! of the tests of the PHP, is written before each case.

mod support;

use std::io::Cursor;
use std::sync::Arc;

use blackcube_fileprovider::{
    FileConfig, FileProvider, FileProviderError, FileProviderOptions, Filesystem, LocalFilesystem,
};
use tokio::io::AsyncReadExt;

/// `_before()` of the Cest: the provider on its two filesystems, and its image.
async fn provider(files: &support::TestFiles) -> Result<FileProvider, FileProviderError> {
    let provider = files.create_provider();

    provider
        .write("@blfs/image.jpg", &support::test_image(), FileConfig::default())
        .await?;

    Ok(provider)
}

#[tokio::test]
async fn readme_quickstart() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;
    let content = b"binary data";

    provider
        .write("@bltmp/upload.jpg", content, FileConfig::default())
        .await?;

    provider
        .move_file("@bltmp/upload.jpg", "@blfs/images/photo.jpg", FileConfig::default())
        .await?;

    let result = provider.read("@blfs/images/photo.jpg").await?;
    assert_eq!(result, content);

    Ok(())
}

#[tokio::test]
async fn constructor_with_defaults() -> Result<(), FileProviderError> {
    let provider = FileProvider::new(FileProviderOptions {
        filesystems: Vec::new(),
        default_alias: "@blfs".to_string(),
        ..FileProviderOptions::default()
    })?;

    let _filesystem: &dyn Filesystem = &provider;

    Ok(())
}

#[tokio::test]
async fn add_and_get_filesystem() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    let _fs: Arc<dyn Filesystem> = provider.get_filesystem("@blfs")?;

    Ok(())
}

#[tokio::test]
async fn has_filesystem() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    assert!(provider.has_filesystem("@blfs") == true);
    assert!(provider.has_filesystem("@unknown") == false);

    Ok(())
}

#[tokio::test]
async fn get_aliases() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    let aliases = provider.get_aliases(true);
    assert!(aliases.contains(&"@bltmp".to_string()) == true);
    assert!(aliases.contains(&"@blfs".to_string()) == true);

    Ok(())
}

#[tokio::test]
async fn get_filesystem_throws_on_unknown() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    let error = provider
        .get_filesystem("@unknown")
        .err()
        .expect("an unknown alias is refused");
    assert_eq!(error.name(), "UnknownFilesystemException");

    Ok(())
}

#[tokio::test]
async fn resolve_path() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    let (alias, relative_path) = provider.extract_paths("@blfs/images/photo.jpg");
    assert_eq!(alias, "@blfs");
    assert_eq!(relative_path, "images/photo.jpg");

    let (alias, relative_path) = provider.extract_paths("no-prefix.txt");
    assert_eq!(alias, "@blfs");
    assert_eq!(relative_path, "no-prefix.txt");

    Ok(())
}

#[tokio::test]
async fn can_handle() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    assert!(provider.can_handle("@blfs/file.jpg") == true);

    assert!(provider.can_handle("@unknown/file.jpg") == false);

    Ok(())
}

#[tokio::test]
async fn write_and_read() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;
    let content = b"test content";

    provider
        .write("@bltmp/upload.jpg", content, FileConfig::default())
        .await?;

    assert_eq!(provider.read("@bltmp/upload.jpg").await?, content);

    Ok(())
}

#[tokio::test]
async fn write_stream_and_read_stream() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;
    let content = b"stream content";
    let mut result = Vec::new();

    let mut stream = Cursor::new(content.to_vec());
    provider
        .write_stream("@blfs/archive.zip", &mut stream, FileConfig::default())
        .await?;

    let mut stream = provider.read_stream("@blfs/archive.zip").await?;
    stream.read_to_end(&mut result).await.expect("the stream is read");
    assert_eq!(result, content);

    Ok(())
}

#[tokio::test]
async fn move_same_filesystem() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    provider
        .write("@blfs/old-name.jpg", b"data", FileConfig::default())
        .await?;
    provider
        .move_file("@blfs/old-name.jpg", "@blfs/new-name.jpg", FileConfig::default())
        .await?;

    assert!(provider.file_exists("@blfs/old-name.jpg").await? == false);
    assert!(provider.file_exists("@blfs/new-name.jpg").await? == true);

    Ok(())
}

#[tokio::test]
async fn move_cross_filesystem() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    provider
        .write("@bltmp/upload.jpg", b"cross data", FileConfig::default())
        .await?;
    provider
        .move_file("@bltmp/upload.jpg", "@blfs/moved-photo.jpg", FileConfig::default())
        .await?;

    assert!(provider.file_exists("@bltmp/upload.jpg").await? == false);
    assert!(provider.file_exists("@blfs/moved-photo.jpg").await? == true);
    assert_eq!(provider.read("@blfs/moved-photo.jpg").await?, b"cross data");

    Ok(())
}

#[tokio::test]
async fn copy() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    provider
        .write("@blfs/original.jpg", b"original", FileConfig::default())
        .await?;
    provider
        .copy_file("@blfs/original.jpg", "@bltmp/backup.jpg", FileConfig::default())
        .await?;

    assert!(provider.file_exists("@blfs/original.jpg").await? == true);
    assert!(provider.file_exists("@bltmp/backup.jpg").await? == true);
    assert_eq!(provider.read("@bltmp/backup.jpg").await?, b"original");

    Ok(())
}

#[tokio::test]
async fn delete_and_directory_ops() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    provider
        .write("@blfs/old-file.jpg", b"to delete", FileConfig::default())
        .await?;
    assert!(provider.file_exists("@blfs/old-file.jpg").await? == true);
    provider.delete("@blfs/old-file.jpg").await?;
    assert!(provider.file_exists("@blfs/old-file.jpg").await? == false);

    provider.create_directory("@blfs/images", FileConfig::default()).await?;
    assert!(provider.directory_exists("@blfs/images").await? == true);

    provider
        .write("@bltmp/chunks/part1.bin", b"chunk", FileConfig::default())
        .await?;
    provider.delete_directory("@bltmp/chunks").await?;
    assert!(provider.directory_exists("@bltmp/chunks").await? == false);

    Ok(())
}

#[tokio::test]
async fn file_exists_directory_exists_has() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    assert!(provider.file_exists("@blfs/image.jpg").await? == true);
    assert!(provider.file_exists("@blfs/missing.jpg").await? == false);

    provider.create_directory("@blfs/subdir", FileConfig::default()).await?;
    assert!(provider.directory_exists("@blfs/subdir").await? == true);

    assert!(provider.has("@blfs/image.jpg").await? == true);
    assert!(provider.has("@blfs/subdir").await? == true);
    assert!(provider.has("@blfs/nothing").await? == false);

    Ok(())
}

#[tokio::test]
async fn metadata() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    let mime = provider.mime_type("@blfs/image.jpg").await?;
    assert!(mime.contains("image") == true, "{mime}");

    let size = provider.file_size("@blfs/image.jpg").await?;
    assert!(size > 0);

    let timestamp = provider.last_modified("@blfs/image.jpg").await?;
    assert!(timestamp > 0);

    Ok(())
}

#[tokio::test]
async fn visibility() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    let visibility = provider.visibility("@blfs/image.jpg").await?;
    assert!(["public", "private"].contains(&visibility.as_str()) == true);

    Ok(())
}

#[tokio::test]
async fn list_contents() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = provider(&files).await?;

    provider.write("@blfs/list-a.txt", b"a", FileConfig::default()).await?;
    provider.write("@blfs/list-b.txt", b"b", FileConfig::default()).await?;

    let contents = provider.list_contents("@blfs", false).await?;
    assert!(contents.len() >= 2);

    Ok(())
}

#[tokio::test]
async fn constants() {
    assert_eq!(FileProvider::ALIAS_TMP, "@bltmp");
    assert_eq!(FileProvider::ALIAS_FS, "@blfs");
}

#[tokio::test]
async fn flysystem_local_constructor() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local = LocalFilesystem::new(&files.path(Some("doctest-local")))?;

    let _filesystem: &dyn Filesystem = &local;

    Ok(())
}
