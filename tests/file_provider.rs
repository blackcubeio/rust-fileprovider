//! THE FILESYSTEMS UNDER THEIR ALIASES — `Provider/FileProviderCest` of blackcube/fileprovider, case for case under
//! their names: `@bltmp` and `@blfs` each on a real folder of the disk.

mod support;

use std::io::Cursor;
use std::sync::Arc;

use blackcube_fileprovider::{
    FileConfig, FileProvider, FileProviderError, FileProviderOptions, FileStream, Filesystem, Visibility,
};
use tokio::io::AsyncReadExt;

/// `stream_get_contents()` of the PHP.
async fn stream_contents(mut stream: FileStream) -> Vec<u8> {
    let mut contents = Vec::new();

    stream.read_to_end(&mut contents).await.expect("the stream is read");

    contents
}

/// A provider without a filesystem, under the aliases given.
fn custom_provider(default_alias: &str, temp_alias: &str) -> FileProvider {
    FileProvider::new(FileProviderOptions {
        default_alias: default_alias.to_string(),
        temp_alias: temp_alias.to_string(),
        ..FileProviderOptions::default()
    })
    .expect("the provider is built")
}

#[tokio::test]
async fn resolve_path() {
    let files = support::test_files();
    let provider = files.create_provider();

    let (alias, path) = provider.extract_paths("@bltmp/file.txt");
    assert_eq!(alias, "@bltmp");
    assert_eq!(path, "file.txt");

    let (alias, path) = provider.extract_paths("@blfs/dir/file.txt");
    assert_eq!(alias, "@blfs");
    assert_eq!(path, "dir/file.txt");

    let (alias, path) = provider.extract_paths("some/path.txt");
    assert_eq!(alias, "@blfs");
    assert_eq!(path, "some/path.txt");
}

#[tokio::test]
async fn write_and_read_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("@bltmp/upload.txt", b"tmp content", FileConfig::default())
        .await?;
    provider
        .write("@blfs/stored.txt", b"storage content", FileConfig::default())
        .await?;

    assert!(provider.file_exists("@bltmp/upload.txt").await? == true);
    assert!(provider.file_exists("@blfs/stored.txt").await? == true);
    assert_eq!(provider.read("@bltmp/upload.txt").await?, b"tmp content");
    assert_eq!(provider.read("@blfs/stored.txt").await?, b"storage content");

    Ok(())
}

#[tokio::test]
async fn move_across_filesystems() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("@bltmp/to-move.txt", b"moving content", FileConfig::default())
        .await?;
    assert!(provider.file_exists("@bltmp/to-move.txt").await? == true);

    provider
        .move_file("@bltmp/to-move.txt", "@blfs/moved.txt", FileConfig::default())
        .await?;

    assert!(provider.file_exists("@bltmp/to-move.txt").await? == false);
    assert!(provider.file_exists("@blfs/moved.txt").await? == true);
    assert_eq!(provider.read("@blfs/moved.txt").await?, b"moving content");

    Ok(())
}

#[tokio::test]
async fn copy_across_filesystems() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("@bltmp/to-copy.txt", b"copy content", FileConfig::default())
        .await?;

    provider
        .copy_file("@bltmp/to-copy.txt", "@blfs/copied.txt", FileConfig::default())
        .await?;

    assert!(provider.file_exists("@bltmp/to-copy.txt").await? == true);
    assert!(provider.file_exists("@blfs/copied.txt").await? == true);
    assert_eq!(provider.read("@blfs/copied.txt").await?, b"copy content");

    Ok(())
}

#[tokio::test]
async fn move_same_filesystem() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("@blfs/original.txt", b"content", FileConfig::default())
        .await?;
    provider
        .move_file("@blfs/original.txt", "@blfs/renamed.txt", FileConfig::default())
        .await?;

    assert!(provider.file_exists("@blfs/original.txt").await? == false);
    assert!(provider.file_exists("@blfs/renamed.txt").await? == true);

    Ok(())
}

#[tokio::test]
async fn add_filesystem() {
    let files = support::test_files();
    let mut provider = files.create_provider();
    let custom_fs = files.create_filesystem(Some("custom"));

    provider.add_filesystem("@custom", custom_fs);

    assert!(provider.has_filesystem("@custom") == true);
    assert!(provider.get_aliases(true).contains(&"@custom".to_string()) == true);
}

#[tokio::test]
async fn get_filesystem() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    let _fs: Arc<dyn Filesystem> = provider.get_filesystem("@bltmp")?;

    Ok(())
}

#[tokio::test]
async fn unknown_filesystem_throws_exception() {
    let files = support::test_files();
    let provider = files.create_provider();

    let error = provider
        .get_filesystem("@unknown")
        .err()
        .expect("an unknown alias is refused");

    assert_eq!(error.name(), "UnknownFilesystemException");
    assert_eq!(error.message(), "Unknown filesystem alias: @unknown");
}

#[tokio::test]
async fn can_handle() {
    let files = support::test_files();
    let provider = files.create_provider();

    assert!(provider.can_handle("@bltmp/file.txt") == true);
    assert!(provider.can_handle("@blfs/file.txt") == true);
    assert!(provider.can_handle("default/path.txt") == false);
}

#[tokio::test]
async fn can_handle_with_unknown_prefix() {
    let files = support::test_files();
    let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

    provider.add_filesystem("@blfs", files.create_filesystem(Some("storage")));

    assert!(provider.can_handle("@blfs/image.jpg") == true);
    assert!(provider.can_handle("@unknown/file.jpg") == false);
}

#[tokio::test]
async fn delete_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("@bltmp/to-delete.txt", b"content", FileConfig::default())
        .await?;
    assert!(provider.file_exists("@bltmp/to-delete.txt").await? == true);

    provider.delete("@bltmp/to-delete.txt").await?;
    assert!(provider.file_exists("@bltmp/to-delete.txt").await? == false);

    Ok(())
}

#[tokio::test]
async fn create_directory_and_write_file_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("@blfs/new-dir/file.txt", b"content", FileConfig::default())
        .await?;
    assert!(provider.directory_exists("@blfs/new-dir").await? == true);
    assert!(provider.file_exists("@blfs/new-dir/file.txt").await? == true);

    provider.delete("@blfs/new-dir/file.txt").await?;
    assert!(provider.file_exists("@blfs/new-dir/file.txt").await? == false);

    Ok(())
}

#[tokio::test]
async fn metadata_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();
    let content = b"Test content";

    provider.write("@blfs/meta.txt", content, FileConfig::default()).await?;

    assert_eq!(provider.file_size("@blfs/meta.txt").await?, content.len() as u64);
    assert!(provider.last_modified("@blfs/meta.txt").await? > 0);
    assert!(provider.mime_type("@blfs/meta.txt").await?.contains("text") == true);

    Ok(())
}

#[tokio::test]
async fn list_contents_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("@blfs/file1.txt", b"content1", FileConfig::default())
        .await?;
    provider
        .write("@blfs/file2.txt", b"content2", FileConfig::default())
        .await?;

    let contents = provider.list_contents("@blfs", false).await?;
    assert_eq!(contents.len(), 2);

    Ok(())
}

#[tokio::test]
async fn default_alias_used_for_non_prefixed_paths() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("no-prefix.txt", b"default content", FileConfig::default())
        .await?;

    assert!(provider.file_exists("@blfs/no-prefix.txt").await? == true);
    assert!(provider.file_exists("no-prefix.txt").await? == true);
    assert_eq!(provider.read("no-prefix.txt").await?, b"default content");

    Ok(())
}

#[tokio::test]
async fn has_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    assert!(provider.has("@bltmp/nonexistent.txt").await? == false);
    assert!(provider.has("@blfs/nonexistent.txt").await? == false);

    provider
        .write("@bltmp/has-test.txt", b"tmp content", FileConfig::default())
        .await?;
    provider
        .write("@blfs/has-test.txt", b"storage content", FileConfig::default())
        .await?;

    assert!(provider.has("@bltmp/has-test.txt").await? == true);
    assert!(provider.has("@blfs/has-test.txt").await? == true);

    provider
        .create_directory("@blfs/has-dir", FileConfig::default())
        .await?;
    assert!(provider.has("@blfs/has-dir").await? == true);

    Ok(())
}

#[tokio::test]
async fn read_stream_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();
    let content = b"Stream content for testing";

    provider
        .write("@bltmp/stream-read.txt", content, FileConfig::default())
        .await?;
    provider
        .write("@blfs/stream-read.txt", content, FileConfig::default())
        .await?;

    let stream = provider.read_stream("@bltmp/stream-read.txt").await?;
    assert_eq!(stream_contents(stream).await, content);

    let stream = provider.read_stream("@blfs/stream-read.txt").await?;
    assert_eq!(stream_contents(stream).await, content);

    Ok(())
}

#[tokio::test]
async fn write_stream_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();
    let content = b"Stream write content";

    let mut stream = Cursor::new(content.to_vec());
    provider
        .write_stream("@bltmp/stream-write.txt", &mut stream, FileConfig::default())
        .await?;

    assert!(provider.file_exists("@bltmp/stream-write.txt").await? == true);
    assert_eq!(provider.read("@bltmp/stream-write.txt").await?, content);

    let mut stream = Cursor::new(content.to_vec());
    provider
        .write_stream("@blfs/stream-write.txt", &mut stream, FileConfig::default())
        .await?;

    assert!(provider.file_exists("@blfs/stream-write.txt").await? == true);
    assert_eq!(provider.read("@blfs/stream-write.txt").await?, content);

    Ok(())
}

#[tokio::test]
async fn delete_directory_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("@bltmp/delete-dir/file1.txt", b"content1", FileConfig::default())
        .await?;
    provider
        .write("@bltmp/delete-dir/file2.txt", b"content2", FileConfig::default())
        .await?;
    provider
        .write("@blfs/delete-dir/file1.txt", b"content1", FileConfig::default())
        .await?;

    assert!(provider.directory_exists("@bltmp/delete-dir").await? == true);
    assert!(provider.directory_exists("@blfs/delete-dir").await? == true);

    provider.delete_directory("@bltmp/delete-dir").await?;
    provider.delete_directory("@blfs/delete-dir").await?;

    assert!(provider.directory_exists("@bltmp/delete-dir").await? == false);
    assert!(provider.directory_exists("@blfs/delete-dir").await? == false);

    Ok(())
}

#[tokio::test]
async fn create_directory_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .create_directory("@bltmp/explicit-dir", FileConfig::default())
        .await?;
    provider
        .create_directory("@blfs/explicit-dir", FileConfig::default())
        .await?;
    provider
        .create_directory("@blfs/nested/deep/dir", FileConfig::default())
        .await?;

    assert!(provider.directory_exists("@bltmp/explicit-dir").await? == true);
    assert!(provider.directory_exists("@blfs/explicit-dir").await? == true);
    assert!(provider.directory_exists("@blfs/nested/deep/dir").await? == true);
    assert!(provider.directory_exists("@blfs/nested/deep").await? == true);
    assert!(provider.directory_exists("@blfs/nested").await? == true);

    Ok(())
}

#[tokio::test]
async fn visibility_with_alias() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();

    provider
        .write("@bltmp/visibility-test.txt", b"content", FileConfig::default())
        .await?;
    provider
        .write("@blfs/visibility-test.txt", b"content", FileConfig::default())
        .await?;

    let tmp_visibility = provider.visibility("@bltmp/visibility-test.txt").await?;
    let fs_visibility = provider.visibility("@blfs/visibility-test.txt").await?;

    assert!(["public", "private"].contains(&tmp_visibility.as_str()) == true);
    assert!(["public", "private"].contains(&fs_visibility.as_str()) == true);

    Ok(())
}

#[tokio::test]
async fn set_visibility_with_alias() -> Result<(), FileProviderError> {
    // The Cest skips the case off the local disk: "setVisibility is not supported on S3/MinIO".
    if support::is_s3() == false {
        let files = support::test_files();
        let provider = files.create_provider();

        provider
            .write("@bltmp/set-visibility.txt", b"content", FileConfig::default())
            .await?;
        provider
            .write("@blfs/set-visibility.txt", b"content", FileConfig::default())
            .await?;

        provider
            .set_visibility("@bltmp/set-visibility.txt", Visibility::Private)
            .await?;
        provider
            .set_visibility("@blfs/set-visibility.txt", Visibility::Private)
            .await?;

        assert_eq!(
            provider.visibility("@bltmp/set-visibility.txt").await?,
            Visibility::Private
        );
        assert_eq!(
            provider.visibility("@blfs/set-visibility.txt").await?,
            Visibility::Private
        );

        provider
            .set_visibility("@bltmp/set-visibility.txt", Visibility::Public)
            .await?;
        provider
            .set_visibility("@blfs/set-visibility.txt", Visibility::Public)
            .await?;

        assert_eq!(
            provider.visibility("@bltmp/set-visibility.txt").await?,
            Visibility::Public
        );
        assert_eq!(
            provider.visibility("@blfs/set-visibility.txt").await?,
            Visibility::Public
        );
    }

    Ok(())
}

#[tokio::test]
async fn stream_cross_filesystem() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let provider = files.create_provider();
    let content = b"Cross filesystem stream content";

    let mut stream = Cursor::new(content.to_vec());
    provider
        .write_stream("@bltmp/cross-stream.txt", &mut stream, FileConfig::default())
        .await?;

    let mut read_stream = provider.read_stream("@bltmp/cross-stream.txt").await?;
    provider
        .write_stream("@blfs/cross-stream.txt", &mut read_stream, FileConfig::default())
        .await?;
    drop(read_stream);

    assert!(provider.file_exists("@blfs/cross-stream.txt").await? == true);
    assert_eq!(provider.read("@blfs/cross-stream.txt").await?, content);
    assert_eq!(
        provider.read("@bltmp/cross-stream.txt").await?,
        provider.read("@blfs/cross-stream.txt").await?
    );

    Ok(())
}

#[tokio::test]
async fn get_default_and_temp_alias() {
    let files = support::test_files();
    let provider = files.create_provider();

    assert_eq!(provider.get_default_alias(), "@blfs");
    assert_eq!(provider.get_temp_alias(), "@bltmp");

    let custom = custom_provider("@store", "@scratch");
    assert_eq!(custom.get_default_alias(), "@store");
    assert_eq!(custom.get_temp_alias(), "@scratch");
}

#[tokio::test]
async fn get_aliases_filters_temp() {
    let files = support::test_files();
    let provider = files.create_provider();

    let with_tmp = provider.get_aliases(true);
    assert!(with_tmp.contains(&"@bltmp".to_string()) == true);
    assert!(with_tmp.contains(&"@blfs".to_string()) == true);

    let without_tmp = provider.get_aliases(false);
    assert!(without_tmp.contains(&"@bltmp".to_string()) == false);
    assert!(without_tmp.contains(&"@blfs".to_string()) == true);
}

#[tokio::test]
async fn temp_alias_is_configurable_not_hardcoded() {
    let files = support::test_files();
    let mut custom = custom_provider("@blfs", "@scratch");

    custom.add_filesystem("@scratch", files.create_filesystem(Some("tmp")));
    custom.add_filesystem("@blfs", files.create_filesystem(Some("storage")));

    assert_eq!(custom.get_temp_alias(), "@scratch");
    assert!(custom.get_aliases(true).contains(&"@scratch".to_string()) == true);
    assert!(custom.get_aliases(false).contains(&"@scratch".to_string()) == false);
    assert!(custom.get_aliases(false).contains(&"@blfs".to_string()) == true);
}

#[tokio::test]
async fn is_temp_path() {
    let files = support::test_files();
    let provider = files.create_provider();

    assert!(provider.is_temp_path("@bltmp/upload.txt") == true);
    assert!(provider.is_temp_path("@blfs/stored.txt") == false);
    assert!(provider.is_temp_path("no-prefix.txt") == false);

    let custom = custom_provider("@blfs", "@scratch");
    assert!(custom.is_temp_path("@scratch/wip.txt") == true);
    assert!(custom.is_temp_path("@bltmp/wip.txt") == false);
}
