//! THE SAME CONTENT ON BOTH FILESYSTEMS — `Integration/CrossFilesystemCest` of blackcube/fileprovider, case for
//! case under their names: a real folder of the disk and a real bucket, played when `FILESYSTEM_TYPE` is `s3`.
//! Where the Cest compares the SHA-256 of two contents, the contents themselves are compared.

#![cfg(feature = "s3")]

mod support;

use blackcube_fileprovider::{FileConfig, FileProviderError, FileStream, Filesystem};
use tokio::io::AsyncReadExt;

/// `stream_get_contents()` of the PHP.
async fn stream_contents(mut stream: FileStream) -> Vec<u8> {
    let mut contents = Vec::new();

    stream.read_to_end(&mut contents).await.expect("the stream is read");

    contents
}

#[tokio::test]
async fn file_integrity_across_filesystems() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let local_fs = files.create_local_filesystem(None);
        let s3_fs = files.create_s3_filesystem(None);
        let original_content = format!(
            "Hello World!\nThis is an integrity test.\nSpecial characters: éàü@#$%^&*()\n{}",
            support::bin2hex(&support::random_bytes(32))
        );

        s3_fs
            .write("a.txt", original_content.as_bytes(), FileConfig::default())
            .await?;

        assert!(s3_fs.file_exists("a.txt").await? == true);

        local_fs
            .write("a.txt", original_content.as_bytes(), FileConfig::default())
            .await?;

        assert!(local_fs.file_exists("a.txt").await? == true);

        let local_content = local_fs.read("a.txt").await?;
        let s3_content = s3_fs.read("a.txt").await?;

        assert_eq!(local_content, original_content.as_bytes());
        assert_eq!(s3_content, original_content.as_bytes());
        assert_eq!(local_content, s3_content);
    }

    Ok(())
}

#[tokio::test]
async fn binary_file_integrity() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let local_fs = files.create_local_filesystem(None);
        let s3_fs = files.create_s3_filesystem(None);
        let original_content = support::random_bytes(1024);

        s3_fs
            .write("binary.bin", &original_content, FileConfig::default())
            .await?;
        local_fs
            .write("binary.bin", &original_content, FileConfig::default())
            .await?;

        assert!(s3_fs.file_exists("binary.bin").await? == true);
        assert!(local_fs.file_exists("binary.bin").await? == true);

        assert_eq!(local_fs.read("binary.bin").await?, original_content);
        assert_eq!(s3_fs.read("binary.bin").await?, original_content);
    }

    Ok(())
}

#[tokio::test]
async fn stream_integrity() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let local_fs = files.create_local_filesystem(None);
        let s3_fs = files.create_s3_filesystem(None);
        let original_content = "Test stream integrity\n".repeat(100);
        let temp_file = support::temp_file();

        tokio::fs::write(&temp_file, &original_content)
            .await
            .expect("the source is written");
        let mut stream = tokio::fs::File::open(&temp_file).await.expect("the source is opened");
        s3_fs
            .write_stream("stream.txt", &mut stream, FileConfig::default())
            .await?;
        drop(stream);

        let mut stream = tokio::fs::File::open(&temp_file).await.expect("the source is opened");
        local_fs
            .write_stream("stream.txt", &mut stream, FileConfig::default())
            .await?;
        drop(stream);
        tokio::fs::remove_file(&temp_file).await.expect("the source is removed");

        let s3_content = stream_contents(s3_fs.read_stream("stream.txt").await?).await;
        let local_content = stream_contents(local_fs.read_stream("stream.txt").await?).await;

        assert_eq!(s3_content, original_content.as_bytes());
        assert_eq!(local_content, original_content.as_bytes());
    }

    Ok(())
}

#[tokio::test]
async fn cross_filesystem_copy_integrity() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let local_fs = files.create_local_filesystem(None);
        let s3_fs = files.create_s3_filesystem(None);
        let original_content = format!(
            "Cross-filesystem copy test\n{}",
            support::bin2hex(&support::random_bytes(64))
        );

        s3_fs
            .write("source.txt", original_content.as_bytes(), FileConfig::default())
            .await?;

        let mut stream = s3_fs.read_stream("source.txt").await?;
        local_fs
            .write_stream("copied.txt", &mut stream, FileConfig::default())
            .await?;
        drop(stream);

        assert_eq!(local_fs.read("copied.txt").await?, original_content.as_bytes());
    }

    Ok(())
}
