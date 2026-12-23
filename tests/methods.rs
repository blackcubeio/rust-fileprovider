//! THE OPERATIONS ON BOTH FILESYSTEMS — `Integration/MethodsCest` of blackcube/fileprovider, case for case under
//! their names: a real folder of the disk and a real bucket. The cases on the S3 are played when `FILESYSTEM_TYPE`
//! is `s3`. Where the Cest compares the SHA-256 of two contents, the contents themselves are compared.

#![cfg(feature = "s3")]

mod support;

use std::io::Cursor;

use blackcube_fileprovider::{FileConfig, FileProviderError, FileStream, Filesystem, Visibility};
use tokio::io::AsyncReadExt;

/// `stream_get_contents()` of the PHP.
async fn stream_contents(mut stream: FileStream) -> Vec<u8> {
    let mut contents = Vec::new();

    stream.read_to_end(&mut contents).await.expect("the stream is read");

    contents
}

#[tokio::test]
async fn read_stream_local() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);
    let content = b"Test readStream local content";

    local_fs.write("readstream.txt", content, FileConfig::default()).await?;

    let stream = local_fs.read_stream("readstream.txt").await?;
    assert_eq!(stream_contents(stream).await, content);

    Ok(())
}

#[tokio::test]
async fn read_stream_s3() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let s3_fs = files.create_s3_filesystem(None);
        let content = b"Test readStream S3 content";

        s3_fs.write("readstream.txt", content, FileConfig::default()).await?;

        let stream = s3_fs.read_stream("readstream.txt").await?;
        assert_eq!(stream_contents(stream).await, content);
    }

    Ok(())
}

#[tokio::test]
async fn write_stream_local() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);
    let content = b"Test writeStream local content";
    let mut stream = Cursor::new(content.to_vec());

    local_fs
        .write_stream("writestream.txt", &mut stream, FileConfig::default())
        .await?;

    assert!(local_fs.file_exists("writestream.txt").await? == true);
    assert_eq!(local_fs.read("writestream.txt").await?, content);

    Ok(())
}

#[tokio::test]
async fn write_stream_s3() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let s3_fs = files.create_s3_filesystem(None);
        let content = b"Test writeStream S3 content";
        let mut stream = Cursor::new(content.to_vec());

        s3_fs
            .write_stream("writestream.txt", &mut stream, FileConfig::default())
            .await?;

        assert!(s3_fs.file_exists("writestream.txt").await? == true);
        assert_eq!(s3_fs.read("writestream.txt").await?, content);
    }

    Ok(())
}

#[tokio::test]
async fn has_file_local() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);

    assert!(local_fs.has("hastest.txt").await? == false);

    local_fs.write("hastest.txt", b"content", FileConfig::default()).await?;
    assert!(local_fs.has("hastest.txt").await? == true);

    local_fs.delete("hastest.txt").await?;
    assert!(local_fs.has("hastest.txt").await? == false);

    Ok(())
}

#[tokio::test]
async fn has_file_s3() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let s3_fs = files.create_s3_filesystem(None);

        assert!(s3_fs.has("hastest.txt").await? == false);

        s3_fs.write("hastest.txt", b"content", FileConfig::default()).await?;
        assert!(s3_fs.has("hastest.txt").await? == true);

        s3_fs.delete("hastest.txt").await?;
        assert!(s3_fs.has("hastest.txt").await? == false);
    }

    Ok(())
}

#[tokio::test]
async fn has_directory_local() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);

    local_fs
        .write("subdir/file.txt", b"content", FileConfig::default())
        .await?;
    assert!(local_fs.has("subdir").await? == true);
    assert!(local_fs.has("subdir/file.txt").await? == true);

    Ok(())
}

#[tokio::test]
async fn has_directory_s3() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let s3_fs = files.create_s3_filesystem(None);

        s3_fs
            .write("subdir/file.txt", b"content", FileConfig::default())
            .await?;
        assert!(s3_fs.has("subdir").await? == true);
        assert!(s3_fs.has("subdir/file.txt").await? == true);
    }

    Ok(())
}

#[tokio::test]
async fn create_directory_local() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);

    local_fs.create_directory("newdir", FileConfig::default()).await?;
    assert!(local_fs.directory_exists("newdir").await? == true);

    local_fs
        .write("newdir/file.txt", b"content", FileConfig::default())
        .await?;
    assert!(local_fs.file_exists("newdir/file.txt").await? == true);

    Ok(())
}

#[tokio::test]
async fn create_directory_s3() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let s3_fs = files.create_s3_filesystem(None);

        s3_fs.create_directory("newdir", FileConfig::default()).await?;
        s3_fs
            .write("newdir/file.txt", b"content", FileConfig::default())
            .await?;
        assert!(s3_fs.file_exists("newdir/file.txt").await? == true);
        assert!(s3_fs.directory_exists("newdir").await? == true);
    }

    Ok(())
}

#[tokio::test]
async fn create_nested_directory_local() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);

    local_fs
        .create_directory("level1/level2/level3", FileConfig::default())
        .await?;
    assert!(local_fs.directory_exists("level1/level2/level3").await? == true);

    local_fs
        .write("level1/level2/level3/deep.txt", b"deep content", FileConfig::default())
        .await?;
    assert!(local_fs.file_exists("level1/level2/level3/deep.txt").await? == true);

    Ok(())
}

#[tokio::test]
async fn create_nested_directory_s3() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let s3_fs = files.create_s3_filesystem(None);

        s3_fs
            .write("level1/level2/level3/deep.txt", b"deep content", FileConfig::default())
            .await?;
        assert!(s3_fs.file_exists("level1/level2/level3/deep.txt").await? == true);
        assert!(s3_fs.directory_exists("level1").await? == true);
        assert!(s3_fs.directory_exists("level1/level2").await? == true);
        assert!(s3_fs.directory_exists("level1/level2/level3").await? == true);
    }

    Ok(())
}

#[tokio::test]
async fn copy_local() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);
    let content = b"Original content for copy";

    local_fs.write("original.txt", content, FileConfig::default()).await?;

    local_fs
        .copy_file("original.txt", "copied.txt", FileConfig::default())
        .await?;

    assert!(local_fs.file_exists("original.txt").await? == true);
    assert!(local_fs.file_exists("copied.txt").await? == true);
    assert_eq!(local_fs.read("copied.txt").await?, content);

    Ok(())
}

#[tokio::test]
async fn copy_s3() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let s3_fs = files.create_s3_filesystem(None);
        let content = b"Original content for copy on S3";

        s3_fs.write("original.txt", content, FileConfig::default()).await?;

        s3_fs
            .copy_file("original.txt", "copied.txt", FileConfig::default())
            .await?;

        assert!(s3_fs.file_exists("original.txt").await? == true);
        assert!(s3_fs.file_exists("copied.txt").await? == true);
        assert_eq!(s3_fs.read("copied.txt").await?, content);
    }

    Ok(())
}

#[tokio::test]
async fn copy_to_subdirectory_local() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);
    let content = b"Copy to subdir";

    local_fs.write("source.txt", content, FileConfig::default()).await?;
    local_fs.create_directory("target", FileConfig::default()).await?;

    local_fs
        .copy_file("source.txt", "target/destination.txt", FileConfig::default())
        .await?;

    assert!(local_fs.file_exists("target/destination.txt").await? == true);
    assert_eq!(local_fs.read("target/destination.txt").await?, content);

    Ok(())
}

#[tokio::test]
async fn copy_to_subdirectory_s3() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let s3_fs = files.create_s3_filesystem(None);
        let content = b"Copy to subdir on S3";

        s3_fs.write("source.txt", content, FileConfig::default()).await?;

        s3_fs
            .copy_file("source.txt", "target/destination.txt", FileConfig::default())
            .await?;

        assert!(s3_fs.file_exists("target/destination.txt").await? == true);
        assert_eq!(s3_fs.read("target/destination.txt").await?, content);
    }

    Ok(())
}

#[tokio::test]
async fn copy_preserves_content() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);
    let content = support::random_bytes(512);

    local_fs.write("binary.bin", &content, FileConfig::default()).await?;
    local_fs
        .copy_file("binary.bin", "binary-copy.bin", FileConfig::default())
        .await?;

    assert_eq!(local_fs.read("binary-copy.bin").await?, content);

    if support::is_s3() == true {
        let s3_fs = files.create_s3_filesystem(None);

        s3_fs.write("binary.bin", &content, FileConfig::default()).await?;
        s3_fs
            .copy_file("binary.bin", "binary-copy.bin", FileConfig::default())
            .await?;

        assert_eq!(s3_fs.read("binary-copy.bin").await?, content);
    }

    Ok(())
}

#[tokio::test]
async fn visibility_local() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let local_fs = files.create_local_filesystem(None);

    local_fs.write("visible.txt", b"content", FileConfig::default()).await?;

    let visibility = local_fs.visibility("visible.txt").await?;
    assert!(visibility.as_str().is_empty() == false);

    local_fs.set_visibility("visible.txt", Visibility::Private).await?;
    assert_eq!(local_fs.visibility("visible.txt").await?, Visibility::Private);

    local_fs.set_visibility("visible.txt", Visibility::Public).await?;
    assert_eq!(local_fs.visibility("visible.txt").await?, Visibility::Public);

    Ok(())
}

#[tokio::test]
async fn visibility_s3() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let s3_fs = files.create_s3_filesystem(None);

        s3_fs.write("visible.txt", b"content", FileConfig::default()).await?;

        let visibility = s3_fs.visibility("visible.txt").await?;
        assert!(visibility.as_str().is_empty() == false);
    }

    Ok(())
}

#[tokio::test]
async fn stream_cross_filesystem() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let local_fs = files.create_local_filesystem(None);
        let s3_fs = files.create_s3_filesystem(None);
        let content = format!(
            "Cross filesystem stream test {}",
            support::bin2hex(&support::random_bytes(16))
        );

        local_fs
            .write("source.txt", content.as_bytes(), FileConfig::default())
            .await?;

        let mut stream = local_fs.read_stream("source.txt").await?;
        s3_fs
            .write_stream("from-local.txt", &mut stream, FileConfig::default())
            .await?;
        drop(stream);

        assert_eq!(s3_fs.read("from-local.txt").await?, content.as_bytes());

        let mut stream = s3_fs.read_stream("from-local.txt").await?;
        local_fs
            .write_stream("from-s3.txt", &mut stream, FileConfig::default())
            .await?;
        drop(stream);

        assert_eq!(local_fs.read("from-s3.txt").await?, content.as_bytes());
    }

    Ok(())
}
