//! A FILESYSTEM ON THE LOCAL DISK — `Local/FlysystemLocalCest` of blackcube/fileprovider, case for case under their
//! names, on a real folder of the disk.

mod support;

use blackcube_fileprovider::{FileConfig, FileProviderError};
use tokio::io::AsyncReadExt;

#[tokio::test]
async fn write_and_read() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);

    fs.write("test.txt", b"Hello World", FileConfig::default()).await?;

    assert!(fs.file_exists("test.txt").await? == true);
    assert_eq!(fs.read("test.txt").await?, b"Hello World");

    Ok(())
}

#[tokio::test]
async fn delete() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);

    fs.write("to-delete.txt", b"content", FileConfig::default()).await?;
    assert!(fs.file_exists("to-delete.txt").await? == true);

    fs.delete("to-delete.txt").await?;
    assert!(fs.file_exists("to-delete.txt").await? == false);

    Ok(())
}

#[tokio::test]
async fn create_directory_and_write_file() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);

    fs.write("subdir/file.txt", b"content", FileConfig::default()).await?;
    assert!(fs.directory_exists("subdir").await? == true);
    assert!(fs.file_exists("subdir/file.txt").await? == true);

    fs.delete("subdir/file.txt").await?;
    assert!(fs.file_exists("subdir/file.txt").await? == false);

    Ok(())
}

#[tokio::test]
async fn copy() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);

    fs.write("original.txt", b"original content", FileConfig::default())
        .await?;
    fs.copy_file("original.txt", "copy.txt", FileConfig::default()).await?;

    assert!(fs.file_exists("original.txt").await? == true);
    assert!(fs.file_exists("copy.txt").await? == true);
    assert_eq!(fs.read("copy.txt").await?, b"original content");

    Ok(())
}

#[tokio::test]
async fn r#move() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);

    fs.write("source.txt", b"moved content", FileConfig::default()).await?;
    fs.move_file("source.txt", "destination.txt", FileConfig::default())
        .await?;

    assert!(fs.file_exists("source.txt").await? == false);
    assert!(fs.file_exists("destination.txt").await? == true);
    assert_eq!(fs.read("destination.txt").await?, b"moved content");

    Ok(())
}

#[tokio::test]
async fn file_size() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);
    let content = b"Test content for size";

    fs.write("sized.txt", content, FileConfig::default()).await?;

    assert_eq!(fs.file_size("sized.txt").await?, content.len() as u64);

    Ok(())
}

#[tokio::test]
async fn mime_type() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);

    fs.write("text.txt", b"plain text", FileConfig::default()).await?;
    let mime_type = fs.mime_type("text.txt").await?;

    assert!(mime_type.contains("text") == true, "{mime_type}");

    Ok(())
}

#[tokio::test]
async fn list_contents() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);

    fs.write("file1.txt", b"content1", FileConfig::default()).await?;
    fs.write("file2.txt", b"content2", FileConfig::default()).await?;
    fs.create_directory("subdir", FileConfig::default()).await?;
    fs.write("subdir/file3.txt", b"content3", FileConfig::default()).await?;

    let contents = fs.list_contents("", false).await?;
    assert_eq!(contents.len(), 3);

    let recursive_contents = fs.list_contents("", true).await?;
    assert_eq!(recursive_contents.len(), 4);

    Ok(())
}

#[tokio::test]
async fn read_stream() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);
    let mut contents = Vec::new();

    fs.write("stream.txt", b"stream content", FileConfig::default()).await?;
    let mut stream = fs.read_stream("stream.txt").await?;

    stream.read_to_end(&mut contents).await.expect("the stream is read");
    assert_eq!(contents, b"stream content");

    Ok(())
}

#[tokio::test]
async fn write_stream() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);
    let temp_file = files.path(Some("outside.tmp"));

    tokio::fs::write(&temp_file, b"stream write content")
        .await
        .expect("the source is written");
    let mut stream = tokio::fs::File::open(&temp_file).await.expect("the source is opened");

    fs.write_stream("from-stream.txt", &mut stream, FileConfig::default())
        .await?;
    drop(stream);
    tokio::fs::remove_file(&temp_file).await.expect("the source is removed");

    assert!(fs.file_exists("from-stream.txt").await? == true);
    assert_eq!(fs.read("from-stream.txt").await?, b"stream write content");

    Ok(())
}

#[tokio::test]
async fn has() -> Result<(), FileProviderError> {
    let files = support::test_files();
    let fs = files.create_filesystem(None);

    fs.write("exists.txt", b"content", FileConfig::default()).await?;
    fs.create_directory("existing-dir", FileConfig::default()).await?;

    assert!(fs.has("exists.txt").await? == true);
    assert!(fs.has("existing-dir").await? == true);
    assert!(fs.has("does-not-exist.txt").await? == false);

    Ok(())
}
