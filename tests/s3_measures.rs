//! THE S3 FILESYSTEM AGAINST THE PHP — `php-flysystem-aws-s3.json` holds what `FlysystemAwsS3` of
//! blackcube/fileprovider answered, PHP 8.2, League Flysystem 3.36 and the AWS SDK 3.411, on 100 cases the Cests
//! leave aside (a directory read as a file, the placeholders a deletion leaves, the keys a write really sets, a
//! missing source, the listings…) and on 45 files to type, written as bytes then as a stream. Each case is played
//! again here on a real bucket, in the order the PHP played it, when `FILESYSTEM_TYPE` is `s3`.

#![cfg(feature = "s3")]

mod support;

use std::io::Cursor;

use blackcube_fileprovider::{
    FileConfig, FileProviderError, FileStream, Filesystem, ListEntry, S3Filesystem, Visibility,
};
use serde_json::{Value, json};
use support::TestFiles;
use tokio::io::AsyncReadExt;

/// The cases whose message ends, in the PHP, with the sentence of its SDK (`Error executing "GetObject" on …`) and,
/// here, with the code and the message of the S3: the name of the error, the head of its message and the code of
/// the S3 are compared.
const S3_REASONS: [(&str, &str, &str); 18] = [
    ("readDirectory", "Unable to read file from location: dir. ", "NoSuchKey"),
    (
        "readStreamDirectory",
        "Unable to read file from location: dir. ",
        "NoSuchKey",
    ),
    (
        "readMissing",
        "Unable to read file from location: missing.txt. ",
        "NoSuchKey",
    ),
    (
        "readStreamMissing",
        "Unable to read file from location: missing.txt. ",
        "NoSuchKey",
    ),
    (
        "fileSizeDirectory",
        "Unable to retrieve the file_size for file at location: m. ",
        "NotFound",
    ),
    (
        "fileSizePlaceholder",
        "Unable to retrieve the file_size for file at location: placeholder. ",
        "NotFound",
    ),
    (
        "fileSizeMissing",
        "Unable to retrieve the file_size for file at location: missing.txt. ",
        "NotFound",
    ),
    (
        "lastModifiedDirectory",
        "Unable to retrieve the last_modified for file at location: m. ",
        "NotFound",
    ),
    (
        "lastModifiedMissing",
        "Unable to retrieve the last_modified for file at location: missing.txt. ",
        "NotFound",
    ),
    (
        "mimeTypeDirectory",
        "Unable to retrieve the mime_type for file at location: m. ",
        "NotFound",
    ),
    (
        "mimeTypePlaceholder",
        "Unable to retrieve the mime_type for file at location: placeholder. ",
        "NotFound",
    ),
    (
        "mimeTypeMissing",
        "Unable to retrieve the mime_type for file at location: missing.txt. ",
        "NotFound",
    ),
    ("deleteDirectoryLeadingSlash", "", "InvalidArgument"),
    ("deleteDirectoryRoot", "", "InvalidArgument"),
    (
        "visibilityDirectory",
        "Unable to retrieve the visibility for file at location: v. ",
        "NoSuchKey",
    ),
    (
        "visibilityMissing",
        "Unable to retrieve the visibility for file at location: missing.txt. ",
        "NoSuchKey",
    ),
    (
        "setVisibilityMissing",
        "Unable to set visibility for file missing.txt. ",
        "NoSuchKey",
    ),
    (
        "setVisibilityDirectory",
        "Unable to set visibility for file v. ",
        "NoSuchKey",
    ),
];

/// The files of the measurement the PHP types from their content with libmagic when they are written as bytes, and
/// that are typed here by their extension alone, `application/octet-stream` without one: what is answered here.
const TYPED_BY_EXTENSION: [(&str, &str); 8] = [
    ("doc", "application/octet-stream"),
    ("page", "application/octet-stream"),
    ("page.txt", "text/plain"),
    ("script.php", "application/x-httpd-php"),
    ("script.txt", "text/plain"),
    ("run.sh", "application/x-sh"),
    ("run", "application/octet-stream"),
    ("archive", "application/zip"),
];

/// Plays a case and files what it gives under its name.
macro_rules! case {
    ($cases:ident, $name:literal, $body:block) => {
        let outcome: Result<Value, FileProviderError> = async $body.await;

        $cases.push(($name, measured(outcome)));
    };
}

/// What a case gives, as the measurement writes it: its result, or the error it raised.
fn measured(outcome: Result<Value, FileProviderError>) -> Value {
    match outcome {
        Ok(result) => json!({ "result": result }),
        Err(error) => json!({
            "error": {
                "name": error.name(),
                "message": error.message(),
            },
        }),
    }
}

fn config() -> FileConfig {
    FileConfig::default()
}

fn with_visibility(visibility: Visibility) -> FileConfig {
    FileConfig {
        visibility: Some(visibility),
        ..FileConfig::default()
    }
}

/// The visibility `invalid` of the measurement: the PHP hands it to the S3 as the private ACL, and a visibility
/// that is not one cannot be told here.
fn invalid_visibility() -> Visibility {
    Visibility::Private
}

fn text(contents: Vec<u8>) -> String {
    String::from_utf8(contents).expect("a text")
}

async fn stream_contents(mut stream: FileStream) -> Vec<u8> {
    let mut contents = Vec::new();

    stream.read_to_end(&mut contents).await.expect("the stream is read");

    contents
}

async fn write_stream(
    fs: &S3Filesystem,
    path: &str,
    contents: &[u8],
    config: FileConfig,
) -> Result<(), FileProviderError> {
    let mut stream = Cursor::new(contents.to_vec());

    fs.write_stream(path, &mut stream, config).await
}

/// A listing as the measurement writes it, sorted by path.
fn entries(mut listing: Vec<ListEntry>) -> Value {
    listing.sort_by(|a, b| a.path.cmp(&b.path));

    Value::Array(
        listing
            .iter()
            .map(|entry| {
                json!({
                    "type": entry.entry_type.as_str(),
                    "path": entry.path,
                    "visibility": entry.visibility.map(|visibility| visibility.as_str()),
                    "fileSize": entry.file_size,
                    "lastModifiedIsInt": entry.last_modified.is_some(),
                })
            })
            .collect(),
    )
}

async fn reading_and_writing(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let fs = files.create_s3_filesystem(Some("reading"));
    let mut cases = Vec::new();

    fs.write("dir/file.txt", b"content", config())
        .await
        .expect("the file is written");
    case!(cases, "readFile", { Ok(json!(text(fs.read("dir/file.txt").await?))) });
    case!(cases, "readDirectory", { Ok(json!(text(fs.read("dir").await?))) });
    case!(cases, "readStreamDirectory", {
        fs.read_stream("dir").await?;
        Ok(json!(true))
    });
    case!(cases, "readMissing", { Ok(json!(text(fs.read("missing.txt").await?))) });
    case!(cases, "readStreamMissing", {
        fs.read_stream("missing.txt").await?;
        Ok(json!(true))
    });
    case!(cases, "writeUnderFile", {
        fs.write("dir/file.txt/child.txt", b"x", config()).await?;
        Ok(json!([
            fs.file_exists("dir/file.txt").await?,
            fs.file_exists("dir/file.txt/child.txt").await?,
            fs.directory_exists("dir/file.txt").await?
        ]))
    });
    case!(cases, "writeOverDirectory", {
        fs.write("dir", b"x", config()).await?;
        Ok(json!([
            fs.file_exists("dir").await?,
            fs.directory_exists("dir").await?,
            text(fs.read("dir").await?)
        ]))
    });
    case!(cases, "writeEmptyPath", {
        fs.write("", b"x", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, "writeEmptyPathKeys", {
        Ok(json!(files.keys(Some("reading")).await))
    });
    case!(cases, "writeOverExisting", {
        fs.write("over.txt", b"longer content", config()).await?;
        fs.write("over.txt", b"short", config()).await?;
        Ok(json!(text(fs.read("over.txt").await?)))
    });
    case!(cases, "writeEmptyContents", {
        fs.write("empty.txt", b"", config()).await?;
        Ok(json!([
            fs.file_exists("empty.txt").await?,
            fs.file_size("empty.txt").await?
        ]))
    });
    case!(cases, "writeStream", {
        write_stream(&fs, "stream.txt", b"stream content", config()).await?;
        Ok(json!(text(fs.read("stream.txt").await?)))
    });
    case!(cases, "readStream", {
        Ok(json!(text(stream_contents(fs.read_stream("stream.txt").await?).await)))
    });
    case!(cases, "writeBinary", {
        let contents = (0..=255).collect::<Vec<u8>>();

        fs.write("binary.bin", &contents, config()).await?;
        Ok(json!(fs.read("binary.bin").await? == contents))
    });

    cases
}

async fn existing_and_telling_metadata(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let fs = files.create_s3_filesystem(Some("existing"));
    let mut cases = Vec::new();

    case!(cases, "directoryExistsRootEmpty", {
        Ok(json!(fs.directory_exists("").await?))
    });
    fs.write("m/file.txt", b"12345", config())
        .await
        .expect("the file is written");
    fs.create_directory("placeholder", config())
        .await
        .expect("the directory is created");
    case!(cases, "directoryExistsRoot", {
        Ok(json!(fs.directory_exists("").await?))
    });
    case!(cases, "fileExistsFile", {
        Ok(json!(fs.file_exists("m/file.txt").await?))
    });
    case!(cases, "fileExistsMissing", {
        Ok(json!(fs.file_exists("missing.txt").await?))
    });
    case!(cases, "fileExistsOnDirectory", {
        Ok(json!(fs.file_exists("m").await?))
    });
    case!(cases, "fileExistsOnPlaceholder", {
        Ok(json!(fs.file_exists("placeholder").await?))
    });
    case!(cases, "directoryExistsImplicit", {
        Ok(json!(fs.directory_exists("m").await?))
    });
    case!(cases, "directoryExistsPlaceholder", {
        Ok(json!(fs.directory_exists("placeholder").await?))
    });
    case!(cases, "directoryExistsOnFile", {
        Ok(json!(fs.directory_exists("m/file.txt").await?))
    });
    case!(cases, "directoryExistsMissing", {
        Ok(json!(fs.directory_exists("missing").await?))
    });
    case!(cases, "directoryExistsNamePrefix", {
        Ok(json!(fs.directory_exists("place").await?))
    });
    case!(cases, "has", {
        Ok(json!([
            fs.has("m/file.txt").await?,
            fs.has("m").await?,
            fs.has("placeholder").await?,
            fs.has("missing.txt").await?
        ]))
    });
    case!(cases, "fileSizeFile", { Ok(json!(fs.file_size("m/file.txt").await?)) });
    case!(cases, "fileSizeDirectory", { Ok(json!(fs.file_size("m").await?)) });
    case!(cases, "fileSizePlaceholder", {
        Ok(json!(fs.file_size("placeholder").await?))
    });
    case!(cases, "fileSizeMissing", {
        Ok(json!(fs.file_size("missing.txt").await?))
    });
    case!(cases, "lastModifiedFileIsInt", {
        Ok(json!(fs.last_modified("m/file.txt").await? > 0))
    });
    case!(cases, "lastModifiedDirectory", {
        Ok(json!(fs.last_modified("m").await?))
    });
    case!(cases, "lastModifiedMissing", {
        Ok(json!(fs.last_modified("missing.txt").await?))
    });
    case!(cases, "mimeTypeDirectory", { Ok(json!(fs.mime_type("m").await?)) });
    case!(cases, "mimeTypePlaceholder", {
        Ok(json!(fs.mime_type("placeholder").await?))
    });
    case!(cases, "mimeTypeMissing", {
        Ok(json!(fs.mime_type("missing.txt").await?))
    });

    cases
}

async fn deleting(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let fs = files.create_s3_filesystem(Some("deleting"));
    let mut cases = Vec::new();

    fs.write("dir/file.txt", b"content", config())
        .await
        .expect("the file is written");
    case!(cases, "deleteFile", {
        fs.write("gone.txt", b"x", config()).await?;
        fs.delete("gone.txt").await?;
        Ok(json!(fs.file_exists("gone.txt").await?))
    });
    case!(cases, "deleteMissing", {
        fs.delete("missing.txt").await?;
        Ok(json!(fs.file_exists("dir/file.txt").await?))
    });
    case!(cases, "deleteDirectoryAsFile", {
        fs.delete("dir").await?;
        Ok(json!([
            fs.directory_exists("dir").await?,
            fs.file_exists("dir/file.txt").await?
        ]))
    });
    case!(cases, "deleteDirectoryMissing", {
        fs.delete_directory("missing").await?;
        Ok(json!(true))
    });
    case!(cases, "deleteDirectoryOnFile", {
        fs.delete_directory("dir/file.txt").await?;
        Ok(json!(fs.file_exists("dir/file.txt").await?))
    });
    case!(cases, "deleteDirectoryNested", {
        fs.write("a/b/c.txt", b"c", config()).await?;
        fs.write("a/d.txt", b"d", config()).await?;
        fs.delete_directory("a").await?;
        Ok(json!([
            fs.directory_exists("a").await?,
            fs.file_exists("a/b/c.txt").await?,
            fs.file_exists("dir/file.txt").await?
        ]))
    });
    case!(cases, "deleteDirectoryPlaceholder", {
        fs.create_directory("p", config()).await?;
        fs.write("p/f.txt", b"f", config()).await?;
        fs.delete_directory("p").await?;
        Ok(json!([
            fs.directory_exists("p").await?,
            fs.file_exists("p/f.txt").await?
        ]))
    });
    case!(cases, "deleteDirectoryNestedPlaceholders", {
        fs.create_directory("q/e/f", config()).await?;
        fs.create_directory("q/g", config()).await?;
        fs.write("q/h.txt", b"h", config()).await?;
        fs.delete_directory("q").await?;
        Ok(json!([
            fs.directory_exists("q").await?,
            fs.directory_exists("q/e/f").await?,
            fs.directory_exists("q/g").await?,
            fs.file_exists("q/h.txt").await?
        ]))
    });
    case!(cases, "deleteDirectoryNestedPlaceholdersKeys", {
        Ok(json!(files.keys(Some("deleting")).await))
    });
    case!(cases, "deleteDirectoryTrailingSlash", {
        fs.create_directory("t", config()).await?;
        fs.write("t/f.txt", b"f", config()).await?;
        fs.delete_directory("t/").await?;
        Ok(json!([
            fs.directory_exists("t").await?,
            fs.file_exists("t/f.txt").await?
        ]))
    });
    case!(cases, "deleteDirectoryLeadingSlash", {
        fs.create_directory("u", config()).await?;
        fs.write("u/f.txt", b"f", config()).await?;
        fs.delete_directory("/u").await?;
        Ok(json!([
            fs.directory_exists("u").await?,
            fs.file_exists("u/f.txt").await?
        ]))
    });
    case!(cases, "deleteDirectoryLeadingSlashKeys", {
        Ok(json!(files.keys(Some("deleting")).await))
    });
    case!(cases, "deleteDirectoryRoot", {
        fs.delete_directory("").await?;
        Ok(json!([
            fs.directory_exists("").await?,
            fs.file_exists("dir/file.txt").await?
        ]))
    });
    case!(cases, "deleteDirectoryRootKeys", {
        Ok(json!(files.keys(Some("deleting")).await))
    });

    cases
}

async fn creating_directories(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let fs = files.create_s3_filesystem(Some("directories"));
    let mut cases = Vec::new();

    case!(cases, "createDirectory", {
        fs.create_directory("one", config()).await?;
        Ok(json!([fs.directory_exists("one").await?, fs.file_exists("one").await?]))
    });
    case!(cases, "createDirectoryNested", {
        fs.create_directory("n1/n2/n3", config()).await?;
        Ok(json!([
            fs.directory_exists("n1").await?,
            fs.directory_exists("n1/n2").await?,
            fs.directory_exists("n1/n2/n3").await?
        ]))
    });
    case!(cases, "createDirectoryExisting", {
        fs.create_directory("one", config()).await?;
        Ok(json!(fs.directory_exists("one").await?))
    });
    case!(cases, "createDirectoryTrailingSlash", {
        fs.create_directory("slash/", config()).await?;
        Ok(json!(fs.directory_exists("slash").await?))
    });
    case!(cases, "createDirectoryOverFile", {
        fs.write("f.txt", b"x", config()).await?;
        fs.create_directory("f.txt", config()).await?;
        Ok(json!([
            fs.file_exists("f.txt").await?,
            fs.directory_exists("f.txt").await?
        ]))
    });
    case!(cases, "createDirectoryInvalidVisibility", {
        fs.create_directory("invalid", with_visibility(invalid_visibility()))
            .await?;
        Ok(json!(fs.directory_exists("invalid").await?))
    });
    case!(cases, "createDirectoryKeys", {
        Ok(json!(files.keys(Some("directories")).await))
    });
    case!(cases, "createDirectoryListShallow", {
        Ok(entries(fs.list_contents("", false).await?))
    });
    case!(cases, "createDirectoryListDeep", {
        Ok(entries(fs.list_contents("", true).await?))
    });

    cases
}

async fn telling_visibility(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let fs = files.create_s3_filesystem(Some("visibility"));
    let mut cases = Vec::new();

    fs.write("v/file.txt", b"x", config())
        .await
        .expect("the file is written");
    case!(cases, "visibilityFile", {
        Ok(json!(fs.visibility("v/file.txt").await?.as_str()))
    });
    case!(cases, "visibilityDirectory", {
        Ok(json!(fs.visibility("v").await?.as_str()))
    });
    case!(cases, "visibilityMissing", {
        Ok(json!(fs.visibility("missing.txt").await?.as_str()))
    });
    case!(cases, "writePublic", {
        fs.write("v/public.txt", b"x", with_visibility(Visibility::Public))
            .await?;
        Ok(json!(fs.visibility("v/public.txt").await?.as_str()))
    });
    case!(cases, "writePrivate", {
        fs.write("v/private.txt", b"x", with_visibility(Visibility::Private))
            .await?;
        Ok(json!(fs.visibility("v/private.txt").await?.as_str()))
    });
    case!(cases, "writeInvalidVisibility", {
        fs.write("v/invalid.txt", b"x", with_visibility(invalid_visibility()))
            .await?;
        Ok(json!(fs.visibility("v/invalid.txt").await?.as_str()))
    });
    case!(cases, "writeStreamPublic", {
        write_stream(&fs, "v/stream.txt", b"stream", with_visibility(Visibility::Public)).await?;
        Ok(json!(fs.visibility("v/stream.txt").await?.as_str()))
    });
    case!(cases, "setVisibilityPublic", {
        fs.set_visibility("v/file.txt", Visibility::Public).await?;
        Ok(json!(fs.visibility("v/file.txt").await?.as_str()))
    });
    case!(cases, "setVisibilityPrivate", {
        fs.set_visibility("v/file.txt", Visibility::Private).await?;
        Ok(json!(fs.visibility("v/file.txt").await?.as_str()))
    });
    case!(cases, "setVisibilityInvalid", {
        fs.set_visibility("v/file.txt", invalid_visibility()).await?;
        Ok(json!(fs.visibility("v/file.txt").await?.as_str()))
    });
    case!(cases, "setVisibilityMissing", {
        fs.set_visibility("missing.txt", Visibility::Private).await?;
        Ok(Value::Null)
    });
    case!(cases, "setVisibilityDirectory", {
        fs.set_visibility("v", Visibility::Public).await?;
        Ok(Value::Null)
    });

    cases
}

async fn moving_and_copying(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let fs = files.create_s3_filesystem(Some("moving"));
    let mut cases = Vec::new();

    fs.write("src.txt", b"source", config())
        .await
        .expect("the file is written");
    case!(cases, "moveFile", {
        fs.write("mf.txt", b"moved", config()).await?;
        fs.move_file("mf.txt", "mf2.txt", config()).await?;
        Ok(json!([
            fs.file_exists("mf.txt").await?,
            text(fs.read("mf2.txt").await?)
        ]))
    });
    case!(cases, "moveMissing", {
        fs.move_file("missing.txt", "dst.txt", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, "moveOverExisting", {
        fs.write("a.txt", b"A", config()).await?;
        fs.write("b.txt", b"B", config()).await?;
        fs.move_file("a.txt", "b.txt", config()).await?;
        Ok(json!([fs.file_exists("a.txt").await?, text(fs.read("b.txt").await?)]))
    });
    case!(cases, "moveIntoNewDirectory", {
        fs.write("m.txt", b"M", config()).await?;
        fs.move_file("m.txt", "deep/er/m.txt", config()).await?;
        Ok(json!([
            text(fs.read("deep/er/m.txt").await?),
            fs.directory_exists("deep").await?,
            fs.directory_exists("deep/er").await?
        ]))
    });
    case!(cases, "moveDirectory", {
        fs.write("md/f.txt", b"F", config()).await?;
        fs.move_file("md", "md2", config()).await?;
        Ok(json!([
            fs.directory_exists("md").await?,
            fs.file_exists("md2/f.txt").await?
        ]))
    });
    case!(cases, "moveSamePath", {
        fs.write("same.txt", b"S", config()).await?;
        fs.move_file("same.txt", "same.txt", config()).await?;
        Ok(json!(text(fs.read("same.txt").await?)))
    });
    case!(cases, "moveSamePathMissing", {
        fs.move_file("nowhere.txt", "nowhere.txt", config()).await?;
        Ok(json!(fs.file_exists("nowhere.txt").await?))
    });
    case!(cases, "moveWithVisibility", {
        fs.write("mv.txt", b"x", config()).await?;
        fs.move_file("mv.txt", "mv2.txt", with_visibility(Visibility::Public))
            .await?;
        Ok(json!(fs.visibility("mv2.txt").await?.as_str()))
    });
    case!(cases, "copyFile", {
        fs.copy_file("src.txt", "cf.txt", config()).await?;
        Ok(json!([text(fs.read("src.txt").await?), text(fs.read("cf.txt").await?)]))
    });
    case!(cases, "copyMissing", {
        fs.copy_file("missing.txt", "dst.txt", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, "copyMissingWithoutRetain", {
        let without_retain = FileConfig {
            retain_visibility: false,
            ..FileConfig::default()
        };

        fs.copy_file("missing.txt", "dst.txt", without_retain).await?;
        Ok(Value::Null)
    });
    case!(cases, "copyDirectory", {
        fs.copy_file("md", "md3", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, "copySamePath", {
        fs.copy_file("same.txt", "same.txt", config()).await?;
        Ok(json!(text(fs.read("same.txt").await?)))
    });
    case!(cases, "copySamePathMissing", {
        fs.copy_file("nowhere.txt", "nowhere.txt", config()).await?;
        Ok(json!(fs.file_exists("nowhere.txt").await?))
    });
    case!(cases, "copyOverExisting", {
        fs.write("c1.txt", b"one", config()).await?;
        fs.write("c2.txt", b"two two", config()).await?;
        fs.copy_file("c1.txt", "c2.txt", config()).await?;
        Ok(json!(text(fs.read("c2.txt").await?)))
    });
    case!(cases, "copyIntoNewDirectory", {
        fs.copy_file("src.txt", "cd/sub/src.txt", config()).await?;
        Ok(json!([
            text(fs.read("cd/sub/src.txt").await?),
            fs.directory_exists("cd").await?,
            fs.directory_exists("cd/sub").await?
        ]))
    });
    case!(cases, "copyWithVisibility", {
        fs.copy_file("src.txt", "cv.txt", with_visibility(Visibility::Public))
            .await?;
        Ok(json!(fs.visibility("cv.txt").await?.as_str()))
    });
    case!(cases, "copyKeepsMimeType", {
        fs.write("typed.json", b"{\"a\":1}", config()).await?;
        fs.copy_file("typed.json", "typed-copy", config()).await?;
        Ok(json!([
            fs.mime_type("typed.json").await?,
            fs.mime_type("typed-copy").await?
        ]))
    });

    cases
}

async fn listing(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let fs = files.create_s3_filesystem(Some("listing"));
    let mut cases = Vec::new();

    case!(cases, "listEmptyRoot", {
        Ok(entries(fs.list_contents("", false).await?))
    });
    fs.write("file1.txt", b"content1", config())
        .await
        .expect("the file is written");
    fs.write("file2.txt", b"content22", with_visibility(Visibility::Public))
        .await
        .expect("the file is written");
    fs.create_directory("subdir", config())
        .await
        .expect("the directory is created");
    fs.write("subdir/file3.txt", b"content3", config())
        .await
        .expect("the file is written");
    fs.create_directory("pubdir", config())
        .await
        .expect("the directory is created");
    fs.write("subdir/deep/file4.txt", b"content4", config())
        .await
        .expect("the file is written");
    fs.write("implicit/file5.txt", b"content5", config())
        .await
        .expect("the file is written");
    case!(cases, "listShallow", {
        Ok(entries(fs.list_contents("", false).await?))
    });
    case!(cases, "listDeep", { Ok(entries(fs.list_contents("", true).await?)) });
    case!(cases, "listSubdirectory", {
        Ok(entries(fs.list_contents("subdir", false).await?))
    });
    case!(cases, "listSubdirectoryDeep", {
        Ok(entries(fs.list_contents("subdir", true).await?))
    });
    case!(cases, "listPlaceholder", {
        Ok(entries(fs.list_contents("pubdir", false).await?))
    });
    case!(cases, "listImplicit", {
        Ok(entries(fs.list_contents("implicit", true).await?))
    });
    case!(cases, "listMissing", {
        Ok(entries(fs.list_contents("missing", false).await?))
    });
    case!(cases, "listFile", {
        Ok(entries(fs.list_contents("file1.txt", false).await?))
    });
    case!(cases, "listTrailingSlash", {
        Ok(entries(fs.list_contents("subdir/", false).await?))
    });
    case!(cases, "listNamePrefix", {
        Ok(entries(fs.list_contents("sub", true).await?))
    });

    cases
}

/// Whether a case refused here as the PHP refused it: the same error, the same head of message, the same code of
/// the S3.
fn is_same_refusal(php: &Value, computed: &Value, head: &str, code: &str) -> bool {
    let php_message = php["error"]["message"].as_str().unwrap_or_default();
    let computed_message = computed["error"]["message"].as_str().unwrap_or_default();

    php["error"]["name"].is_string() == true
        && php["error"]["name"] == computed["error"]["name"]
        && php_message.starts_with(head) == true
        && computed_message.starts_with(head) == true
        && php_message.contains(code) == true
        && computed_message.contains(code) == true
}

#[tokio::test]
async fn answers_on_every_measured_case_what_the_php_answers() {
    if support::is_s3() == true {
        let php = support::s3_measurement();
        let files = support::test_files();
        let mut computed = Vec::new();
        let mut gaps = Vec::new();

        computed.extend(reading_and_writing(&files).await);
        computed.extend(existing_and_telling_metadata(&files).await);
        computed.extend(deleting(&files).await);
        computed.extend(creating_directories(&files).await);
        computed.extend(telling_visibility(&files).await);
        computed.extend(moving_and_copying(&files).await);
        computed.extend(listing(&files).await);

        for (name, value) in &computed {
            let measured = &php["cases"][name];
            let is_same = match S3_REASONS.iter().find(|(case, _, _)| case == name) {
                Some((_, head, code)) => is_same_refusal(measured, value, head, code),
                None => measured == value,
            };

            if is_same == false {
                gaps.push(format!("{name}: the PHP gives {measured}, here {value}"));
            }
        }

        assert_eq!(gaps, Vec::<String>::new());
        assert_eq!(php["cases"].as_object().expect("the cases").len(), 100);
        assert_eq!(computed.len(), 100);
    }
}

#[tokio::test]
async fn types_every_measured_file_as_the_php_does() {
    if support::is_s3() == true {
        let php = support::s3_measurement();
        let typed = php["mimeTypes"].as_array().expect("the files");
        let files = support::test_files();
        let fs = files.create_s3_filesystem(Some("types"));
        let mut gaps = Vec::new();
        let mut by_extension = 0;

        for measured_file in typed {
            let file = measured_file["file"].as_str().expect("a file");
            let contents = support::hex(measured_file["contents"].as_str().expect("a content"));
            let streamed = format!("stream/{file}");

            fs.write(file, &contents, config()).await.expect("the file is written");
            let written = measured(fs.mime_type(file).await.map(Value::String));
            write_stream(&fs, &streamed, &contents, config())
                .await
                .expect("the file is written");
            let written_as_stream = measured(fs.mime_type(&streamed).await.map(Value::String));

            match TYPED_BY_EXTENSION.iter().find(|(known, _)| *known == file) {
                Some((_, answered)) => {
                    by_extension += 1;
                    if written != json!({ "result": answered }) || written == measured_file["write"] {
                        gaps.push(format!(
                            "{file}: typed by its extension, {answered} is expected, here {written}; the PHP gives {}",
                            measured_file["write"]
                        ));
                    }
                }
                None if written != measured_file["write"] => {
                    gaps.push(format!(
                        "{file}: the PHP gives {}, here {written}",
                        measured_file["write"]
                    ));
                }
                None => {}
            }
            if written_as_stream != measured_file["writeStream"] {
                gaps.push(format!(
                    "{file} as a stream: the PHP gives {}, here {written_as_stream}",
                    measured_file["writeStream"]
                ));
            }
        }

        assert_eq!(gaps, Vec::<String>::new());
        assert_eq!(typed.len(), 45);
        assert_eq!(by_extension, TYPED_BY_EXTENSION.len());
    }
}
