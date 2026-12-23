//! THE S3 FILESYSTEM, WHAT THE CESTS DO NOT PLAY — how it is built (a key and a secret, or a client of the
//! application; under an alias of a provider) and a stream too long for one request, uploaded in parts. The cases
//! that reach the bucket are played when `FILESYSTEM_TYPE` is `s3`.

#![cfg(feature = "s3")]

mod support;

use std::io::Cursor;

use blackcube_fileprovider::{
    FileConfig, FileProvider, FileProviderError, FileProviderOptions, Filesystem, FilesystemConfig, S3Filesystem,
    S3FilesystemOptions,
};

fn refusal(built: Result<S3Filesystem, FileProviderError>) -> Option<(String, String)> {
    built
        .err()
        .map(|error| (error.name().to_string(), error.message().to_string()))
}

#[test]
fn refuses_options_without_a_key_and_a_secret() {
    let refused = Some((
        "InvalidConfigurationException".to_string(),
        "Either credentials or key/secret pair must be provided".to_string(),
    ));
    let without_both = S3FilesystemOptions {
        bucket: "bucket".to_string(),
        ..S3FilesystemOptions::default()
    };
    let without_secret = S3FilesystemOptions {
        key: Some("key".to_string()),
        ..without_both.clone()
    };
    let without_key = S3FilesystemOptions {
        secret: Some("secret".to_string()),
        ..without_both.clone()
    };
    let provider = FileProvider::new(FileProviderOptions {
        filesystems: vec![("@blfs".to_string(), FilesystemConfig::S3(without_both.clone()))],
        ..FileProviderOptions::default()
    });

    assert_eq!(refusal(S3Filesystem::new(without_both)), refused);
    assert_eq!(refusal(S3Filesystem::new(without_secret)), refused);
    assert_eq!(refusal(S3Filesystem::new(without_key)), refused);
    assert_eq!(
        provider.err().map(|error| error.name().to_string()),
        Some("InvalidConfigurationException".to_string())
    );
}

#[test]
fn hides_the_secret_when_its_options_are_printed() {
    let options = S3FilesystemOptions {
        bucket: "bucket".to_string(),
        key: Some("the-key".to_string()),
        secret: Some("the-secret".to_string()),
        ..S3FilesystemOptions::default()
    };
    let printed = format!("{:?}", FilesystemConfig::S3(options));

    assert!(printed.contains("the-key") == true);
    assert!(printed.contains("***") == true);
    assert!(printed.contains("the-secret") == false);
}

#[tokio::test]
async fn serves_an_alias_of_a_provider() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let provider = FileProvider::new(FileProviderOptions {
            filesystems: vec![
                (
                    "@bltmp".to_string(),
                    FilesystemConfig::Local {
                        path: files.path(Some("tmp")),
                    },
                ),
                (
                    "@blfs".to_string(),
                    FilesystemConfig::S3(files.s3_options(Some("storage"))),
                ),
            ],
            ..FileProviderOptions::default()
        })?;

        provider
            .write("@bltmp/upload.txt", b"uploaded", FileConfig::default())
            .await?;
        provider
            .move_file("@bltmp/upload.txt", "@blfs/documents/upload.txt", FileConfig::default())
            .await?;

        assert!(provider.file_exists("@bltmp/upload.txt").await? == false);
        assert_eq!(provider.read("@blfs/documents/upload.txt").await?, b"uploaded");
        assert_eq!(files.keys(Some("storage")).await, ["documents/upload.txt"]);
    }

    Ok(())
}

#[tokio::test]
async fn is_built_from_a_client_of_the_application() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let (client, bucket) = support::s3_client();
        let from_client = S3Filesystem::from_client(client, &bucket, &files.prefix(Some("client")));
        let from_key = files.create_s3_filesystem(Some("client"));

        from_client
            .write("dir/file.txt", b"content", FileConfig::default())
            .await?;

        assert_eq!(from_key.read("dir/file.txt").await?, b"content");
        assert!(from_client.directory_exists("dir").await? == true);
        assert_eq!(files.keys(Some("client")).await, ["dir/file.txt"]);
    }

    Ok(())
}

#[tokio::test]
async fn ends_the_message_of_an_error_with_the_code_and_the_message_of_the_s3() {
    if support::is_s3() == true {
        let files = support::test_files();
        let fs = files.create_s3_filesystem(Some("errors"));
        let read = fs.read("missing.txt").await.expect_err("a missing file is not read");
        let sized = fs
            .file_size("missing.txt")
            .await
            .expect_err("a missing file has no size");

        assert_eq!(read.name(), "UnableToReadFile");
        assert_eq!(
            read.message(),
            "Unable to read file from location: missing.txt. NoSuchKey: The specified key does not exist."
        );
        assert_eq!(sized.name(), "UnableToRetrieveMetadata");
        assert_eq!(
            sized.message(),
            "Unable to retrieve the file_size for file at location: missing.txt. NotFound"
        );
    }
}

#[tokio::test]
async fn uploads_in_parts_a_stream_beyond_sixteen_mebibytes() -> Result<(), FileProviderError> {
    if support::is_s3() == true {
        let files = support::test_files();
        let fs = files.create_s3_filesystem(Some("parts"));
        let contents = support::random_bytes(17 * 1024 * 1024 + 3);
        let mut stream = Cursor::new(contents.clone());

        fs.write_stream("long.txt", &mut stream, FileConfig::default()).await?;

        assert_eq!(fs.file_size("long.txt").await?, contents.len() as u64);
        assert_eq!(fs.mime_type("long.txt").await?, "text/plain");
        assert!(fs.read("long.txt").await? == contents);
        assert_eq!(files.keys(Some("parts")).await, ["long.txt"]);
    }

    Ok(())
}
