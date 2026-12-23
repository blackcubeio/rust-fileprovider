//! THE LOCAL FILESYSTEM AGAINST THE PHP — `php-flysystem-local.json` holds what `FlysystemLocal` of
//! blackcube/fileprovider answered, PHP 8.2 and League Flysystem 3.36, on 82 cases the Cests leave aside (a directory
//! read as a file, a missing source, the permissions a write, a move and a copy leave, a symbolic link in a
//! listing…), on 42 paths to normalize and on 65 files to type. Each case is played again here on a real folder, in
//! the order the PHP played it.

mod support;

use std::os::unix::fs::PermissionsExt;

use blackcube_fileprovider::{
    FileConfig, FileProviderError, FileStream, Filesystem, ListEntry, LocalFilesystem, Visibility, normalize_path,
};
use serde_json::{Value, json};
use support::TestFiles;
use tokio::io::AsyncReadExt;

/// The cases whose message ends, in the PHP, with the warning of the function that failed and, here, with what the
/// system answered: the name of the error and the head of its message are compared.
const SYSTEM_REASONS: [(&str, &str); 13] = [
    ("readMissing", "Unable to read file from location: missing.txt. "),
    ("readStreamMissing", "Unable to read file from location: missing.txt. "),
    (
        "writeUnderFile",
        "Unable to create a directory at {root}/dir/file.txt. ",
    ),
    ("writeOverDirectory", "Unable to write file at location: dir. "),
    ("writeEmptyPath", "Unable to write file at location: . "),
    (
        "deleteDirectoryAsFile",
        "Unable to delete file located at: {root}/dir. ",
    ),
    ("createDirectoryOverFile", "Unable to create a directory at f.txt. "),
    (
        "visibilityMissing",
        "Unable to retrieve the visibility for file at location: missing.txt. ",
    ),
    (
        "setVisibilityMissing",
        "Unable to set visibility for file missing.txt. ",
    ),
    (
        "moveMissing",
        "Unable to move file from missing.txt to dst.txt, because ",
    ),
    (
        "copyMissing",
        "Unable to copy file from missing.txt to dst.txt, because ",
    ),
    ("copyDirectory", "Unable to copy file from md2 to md3, because "),
    (
        "lastModifiedMissing",
        "Unable to retrieve the last_modified for file at location: missing.txt. ",
    ),
];

/// The case of the measurement that cannot be played: the PHP writes the file before it refuses the visibility
/// `invalid`, and a visibility that is not one cannot be handed to a write here.
const TYPED_AWAY: [&str; 1] = ["writeInvalidVisibilityFileWritten"];

/// The files of the measurement the PHP types from their content with libmagic, and that are typed here by their
/// extension alone: what is answered here, `None` for the error of a file nothing tells the type of.
const TYPED_BY_EXTENSION: [(&str, Option<&str>); 8] = [
    ("page", None),
    ("page.txt", Some("text/plain")),
    ("script.txt", Some("text/plain")),
    ("script.php", Some("application/x-httpd-php")),
    ("run.sh", Some("application/x-sh")),
    ("run", None),
    ("doc", None),
    ("archive", Some("application/zip")),
];

/// Plays a case and files what it gives under its name.
macro_rules! case {
    ($cases:ident, $root:expr, $name:literal, $body:block) => {
        let outcome: Result<Value, FileProviderError> = async $body.await;

        $cases.push(($name, measured($root, outcome)));
    };
}

/// What a case gives, as the measurement writes it: its result, or the error it raised, the root of the filesystem
/// written `{root}`.
fn measured(root: &str, outcome: Result<Value, FileProviderError>) -> Value {
    match outcome {
        Ok(result) => json!({ "result": result }),
        Err(error) => json!({
            "error": {
                "name": error.name(),
                "message": error.message().replace(root, "{root}"),
            },
        }),
    }
}

/// A filesystem of its own for a group of cases, and its root.
fn fresh(files: &TestFiles, name: &str) -> (LocalFilesystem, String) {
    let root = files.path(Some(name));

    (files.create_local_filesystem(Some(name)), root)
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

fn with_directory_visibility(visibility: Visibility) -> FileConfig {
    FileConfig {
        directory_visibility: Some(visibility),
        ..FileConfig::default()
    }
}

fn text(contents: Vec<u8>) -> String {
    String::from_utf8(contents).expect("a text")
}

async fn stream_contents(mut stream: FileStream) -> Vec<u8> {
    let mut contents = Vec::new();

    stream.read_to_end(&mut contents).await.expect("the stream is read");

    contents
}

/// The permissions of a path, in octal on four digits.
fn perms(path: &str) -> String {
    let metadata = std::fs::metadata(path).expect("the path is on the disk");

    format!("{:04o}", metadata.permissions().mode() & 0o7777)
}

fn chmod(path: &str, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("the permissions are set");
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
    let (fs, root) = fresh(files, "reading");
    let root = root.as_str();
    let mut cases = Vec::new();

    fs.write("dir/file.txt", b"content", config())
        .await
        .expect("the file is written");
    case!(cases, root, "readDirectory", { Ok(json!(text(fs.read("dir").await?))) });
    case!(cases, root, "readStreamDirectory", {
        Ok(json!(text(stream_contents(fs.read_stream("dir").await?).await)))
    });
    case!(cases, root, "readMissing", {
        Ok(json!(text(fs.read("missing.txt").await?)))
    });
    case!(cases, root, "readStreamMissing", {
        fs.read_stream("missing.txt").await?;
        Ok(json!(true))
    });
    case!(cases, root, "writeUnderFile", {
        fs.write("dir/file.txt/child.txt", b"x", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "writeOverDirectory", {
        fs.write("dir", b"x", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "writeEmptyPath", {
        fs.write("", b"x", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "writeOverExisting", {
        fs.write("dir/file.txt", b"longer content", config()).await?;
        fs.write("dir/file.txt", b"short", config()).await?;
        Ok(json!(text(fs.read("dir/file.txt").await?)))
    });
    case!(cases, root, "writeEmptyContents", {
        fs.write("dir/empty.txt", b"", config()).await?;
        Ok(json!([
            fs.file_exists("dir/empty.txt").await?,
            fs.file_size("dir/empty.txt").await?
        ]))
    });

    cases
}

async fn deleting(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let (fs, root) = fresh(files, "deleting");
    let root = root.as_str();
    let mut cases = Vec::new();

    fs.write("dir/file.txt", b"content", config())
        .await
        .expect("the file is written");
    case!(cases, root, "deleteMissing", {
        fs.delete("missing.txt").await?;
        Ok(json!(fs.file_exists("dir/file.txt").await?))
    });
    case!(cases, root, "deleteDirectoryAsFile", {
        fs.delete("dir").await?;
        Ok(json!(fs.directory_exists("dir").await?))
    });
    case!(cases, root, "deleteDirectoryMissing", {
        fs.delete_directory("missing").await?;
        Ok(json!(true))
    });
    case!(cases, root, "deleteDirectoryOnFile", {
        fs.delete_directory("dir/file.txt").await?;
        Ok(json!(fs.file_exists("dir/file.txt").await?))
    });
    case!(cases, root, "deleteDirectoryNested", {
        fs.write("a/b/c.txt", b"c", config()).await?;
        fs.write("a/d.txt", b"d", config()).await?;
        fs.create_directory("a/e/f", config()).await?;
        fs.delete_directory("a").await?;
        Ok(json!([
            fs.directory_exists("a").await?,
            fs.file_exists("a/b/c.txt").await?,
            fs.file_exists("dir/file.txt").await?
        ]))
    });
    case!(cases, root, "deleteDirectoryRoot", {
        fs.delete_directory("").await?;
        Ok(json!(std::path::Path::new(root).is_dir()))
    });

    cases
}

async fn creating_directories(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let (fs, root) = fresh(files, "directories");
    let root = root.as_str();
    let mut cases = Vec::new();

    case!(cases, root, "rootPermissions", { Ok(json!(perms(root))) });
    case!(cases, root, "createDirectoryDefault", {
        fs.create_directory("one", config()).await?;
        Ok(json!(perms(&format!("{root}/one"))))
    });
    case!(cases, root, "createDirectoryNested", {
        fs.create_directory("n1/n2/n3", config()).await?;
        Ok(json!([
            perms(&format!("{root}/n1")),
            perms(&format!("{root}/n1/n2")),
            perms(&format!("{root}/n1/n2/n3"))
        ]))
    });
    case!(cases, root, "createDirectoryPublic", {
        fs.create_directory("pub", with_visibility(Visibility::Public)).await?;
        Ok(json!(perms(&format!("{root}/pub"))))
    });
    case!(cases, root, "createDirectoryDirectoryVisibility", {
        fs.create_directory("pub2", with_directory_visibility(Visibility::Public))
            .await?;
        Ok(json!(perms(&format!("{root}/pub2"))))
    });
    case!(cases, root, "createDirectoryBothVisibilities", {
        let both = FileConfig {
            visibility: Some(Visibility::Private),
            directory_visibility: Some(Visibility::Public),
            ..FileConfig::default()
        };

        fs.create_directory("both", both).await?;
        Ok(json!(perms(&format!("{root}/both"))))
    });
    case!(cases, root, "createDirectoryExisting", {
        fs.create_directory("pub", config()).await?;
        Ok(json!(perms(&format!("{root}/pub"))))
    });
    case!(cases, root, "createDirectoryOverFile", {
        fs.write("f.txt", b"x", config()).await?;
        fs.create_directory("f.txt", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "createDirectoryInvalidVisibility", {
        fs.create_directory("invalid", with_visibility("invalid".parse()?))
            .await?;
        Ok(Value::Null)
    });

    cases
}

async fn writing_permissions(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let (fs, root) = fresh(files, "permissions");
    let root = root.as_str();
    let mut cases = Vec::new();

    case!(cases, root, "writePermissions", {
        fs.write("w/default.txt", b"x", config()).await?;
        Ok(json!([
            perms(&format!("{root}/w")),
            perms(&format!("{root}/w/default.txt"))
        ]))
    });
    case!(cases, root, "writePrivate", {
        fs.write("wp/private.txt", b"x", with_visibility(Visibility::Private))
            .await?;
        Ok(json!([
            perms(&format!("{root}/wp")),
            perms(&format!("{root}/wp/private.txt"))
        ]))
    });
    case!(cases, root, "writeDirectoryVisibility", {
        fs.write("wd/sub/file.txt", b"x", with_directory_visibility(Visibility::Public))
            .await?;
        Ok(json!([
            perms(&format!("{root}/wd")),
            perms(&format!("{root}/wd/sub")),
            perms(&format!("{root}/wd/sub/file.txt"))
        ]))
    });
    case!(cases, root, "writeOverExistingPrivate", {
        fs.write("w/default.txt", b"y", with_visibility(Visibility::Private))
            .await?;
        Ok(json!(perms(&format!("{root}/w/default.txt"))))
    });
    case!(cases, root, "writeOverPrivateKeepsPermissions", {
        fs.write("w/default.txt", b"z", config()).await?;
        Ok(json!(perms(&format!("{root}/w/default.txt"))))
    });
    case!(cases, root, "writeInvalidVisibility", {
        fs.write("wi.txt", b"x", with_visibility("invalid".parse()?)).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "writeStreamPrivate", {
        let mut stream = std::io::Cursor::new(b"stream".to_vec());

        fs.write_stream("ws/private.txt", &mut stream, with_visibility(Visibility::Private))
            .await?;
        Ok(json!([
            perms(&format!("{root}/ws/private.txt")),
            text(fs.read("ws/private.txt").await?)
        ]))
    });

    cases
}

async fn telling_visibility(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let (fs, root) = fresh(files, "visibility");
    let root = root.as_str();
    let mut cases = Vec::new();

    fs.write("v/file.txt", b"x", config())
        .await
        .expect("the file is written");
    case!(cases, root, "visibilityFile", {
        Ok(json!(fs.visibility("v/file.txt").await?.as_str()))
    });
    case!(cases, root, "visibilityDirectory", {
        Ok(json!(fs.visibility("v").await?.as_str()))
    });
    case!(cases, root, "visibilityMissing", {
        Ok(json!(fs.visibility("missing.txt").await?.as_str()))
    });
    case!(cases, root, "setVisibilityPrivate", {
        fs.set_visibility("v/file.txt", Visibility::Private).await?;
        Ok(json!([
            fs.visibility("v/file.txt").await?.as_str(),
            perms(&format!("{root}/v/file.txt"))
        ]))
    });
    case!(cases, root, "setVisibilityPublic", {
        fs.set_visibility("v/file.txt", Visibility::Public).await?;
        Ok(json!([
            fs.visibility("v/file.txt").await?.as_str(),
            perms(&format!("{root}/v/file.txt"))
        ]))
    });
    case!(cases, root, "setVisibilityDirectoryPublic", {
        fs.set_visibility("v", Visibility::Public).await?;
        Ok(json!([fs.visibility("v").await?.as_str(), perms(&format!("{root}/v"))]))
    });
    case!(cases, root, "setVisibilityDirectoryPrivate", {
        fs.set_visibility("v", Visibility::Private).await?;
        Ok(json!([fs.visibility("v").await?.as_str(), perms(&format!("{root}/v"))]))
    });
    case!(cases, root, "setVisibilityInvalid", {
        fs.set_visibility("v/file.txt", "invalid".parse()?).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "setVisibilityMissing", {
        fs.set_visibility("missing.txt", Visibility::Private).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "visibilityOddPermissions", {
        let mut visibilities = serde_json::Map::new();

        for mode in [0o664, 0o640, 0o600, 0o644, 0o400, 0o755, 0o700] {
            chmod(&format!("{root}/v/file.txt"), mode);
            visibilities.insert(
                format!("{mode:04o}"),
                json!(fs.visibility("v/file.txt").await?.as_str()),
            );
        }

        Ok(Value::Object(visibilities))
    });

    cases
}

async fn moving_and_copying(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let (fs, root) = fresh(files, "moving");
    let root = root.as_str();
    let mut cases = Vec::new();

    fs.write("src.txt", b"source", config())
        .await
        .expect("the file is written");
    case!(cases, root, "moveMissing", {
        fs.move_file("missing.txt", "dst.txt", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "moveOverExisting", {
        fs.write("a.txt", b"A", config()).await?;
        fs.write("b.txt", b"B", config()).await?;
        fs.move_file("a.txt", "b.txt", config()).await?;
        Ok(json!([fs.file_exists("a.txt").await?, text(fs.read("b.txt").await?)]))
    });
    case!(cases, root, "moveIntoNewDirectory", {
        fs.write("m.txt", b"M", config()).await?;
        fs.move_file("m.txt", "deep/er/m.txt", config()).await?;
        Ok(json!([
            text(fs.read("deep/er/m.txt").await?),
            perms(&format!("{root}/deep")),
            perms(&format!("{root}/deep/er"))
        ]))
    });
    case!(cases, root, "moveDirectory", {
        fs.write("md/f.txt", b"F", config()).await?;
        fs.move_file("md", "md2", config()).await?;
        Ok(json!([
            fs.directory_exists("md").await?,
            fs.file_exists("md2/f.txt").await?
        ]))
    });
    case!(cases, root, "moveSamePath", {
        fs.write("same.txt", b"S", config()).await?;
        fs.move_file("same.txt", "same.txt", config()).await?;
        Ok(json!(text(fs.read("same.txt").await?)))
    });
    case!(cases, root, "moveWithVisibility", {
        fs.write("mv.txt", b"x", config()).await?;
        fs.move_file("mv.txt", "mv2.txt", with_visibility(Visibility::Private))
            .await?;
        Ok(json!(perms(&format!("{root}/mv2.txt"))))
    });
    case!(cases, root, "movePrivate", {
        fs.write("mp.txt", b"x", with_visibility(Visibility::Private)).await?;
        fs.move_file("mp.txt", "mp2.txt", config()).await?;
        Ok(json!(perms(&format!("{root}/mp2.txt"))))
    });
    case!(cases, root, "copyMissing", {
        fs.copy_file("missing.txt", "dst.txt", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "copyDirectory", {
        fs.copy_file("md2", "md3", config()).await?;
        Ok(Value::Null)
    });
    case!(cases, root, "copySamePath", {
        fs.copy_file("same.txt", "same.txt", config()).await?;
        Ok(json!(text(fs.read("same.txt").await?)))
    });
    case!(cases, root, "copyOverExisting", {
        fs.write("c1.txt", b"one", config()).await?;
        fs.write("c2.txt", b"two two", config()).await?;
        fs.copy_file("c1.txt", "c2.txt", config()).await?;
        Ok(json!(text(fs.read("c2.txt").await?)))
    });
    case!(cases, root, "copyRetainsPrivate", {
        fs.write("cp.txt", b"x", with_visibility(Visibility::Private)).await?;
        fs.copy_file("cp.txt", "cp2.txt", config()).await?;
        Ok(json!(perms(&format!("{root}/cp2.txt"))))
    });
    case!(cases, root, "copyOddPermissions", {
        fs.write("co.txt", b"x", config()).await?;
        chmod(&format!("{root}/co.txt"), 0o664);
        fs.copy_file("co.txt", "co2.txt", config()).await?;
        Ok(json!([
            perms(&format!("{root}/co.txt")),
            perms(&format!("{root}/co2.txt"))
        ]))
    });
    case!(cases, root, "copyWithVisibility", {
        fs.copy_file("src.txt", "cv.txt", with_visibility(Visibility::Private))
            .await?;
        Ok(json!(perms(&format!("{root}/cv.txt"))))
    });
    case!(cases, root, "copyPrivateWithoutRetain", {
        let without_retain = FileConfig {
            retain_visibility: false,
            ..FileConfig::default()
        };

        fs.copy_file("cp.txt", "cp3.txt", without_retain).await?;
        Ok(json!(perms(&format!("{root}/cp3.txt"))))
    });
    case!(cases, root, "copyPrivateOverPublic", {
        fs.write("cpub.txt", b"public", config()).await?;
        fs.copy_file("cp.txt", "cpub.txt", config()).await?;
        Ok(json!(perms(&format!("{root}/cpub.txt"))))
    });
    case!(cases, root, "copyIntoNewDirectory", {
        fs.copy_file("src.txt", "cd/sub/src.txt", config()).await?;
        Ok(json!([
            text(fs.read("cd/sub/src.txt").await?),
            perms(&format!("{root}/cd")),
            perms(&format!("{root}/cd/sub"))
        ]))
    });

    cases
}

async fn telling_metadata(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let (fs, root) = fresh(files, "metadata");
    let root = root.as_str();
    let mut cases = Vec::new();

    fs.write("m/file.txt", b"12345", config())
        .await
        .expect("the file is written");
    case!(cases, root, "fileSizeFile", {
        Ok(json!(fs.file_size("m/file.txt").await?))
    });
    case!(cases, root, "fileSizeDirectory", {
        Ok(json!(fs.file_size("m").await?))
    });
    case!(cases, root, "fileSizeMissing", {
        Ok(json!(fs.file_size("missing.txt").await?))
    });
    case!(cases, root, "lastModifiedFileIsInt", {
        Ok(json!(fs.last_modified("m/file.txt").await? > 0))
    });
    case!(cases, root, "lastModifiedDirectoryIsInt", {
        Ok(json!(fs.last_modified("m").await? > 0))
    });
    case!(cases, root, "lastModifiedMissing", {
        Ok(json!(fs.last_modified("missing.txt").await?))
    });
    case!(cases, root, "mimeTypeDirectory", {
        Ok(json!(fs.mime_type("m").await?))
    });
    case!(cases, root, "mimeTypeMissing", {
        Ok(json!(fs.mime_type("missing.txt").await?))
    });
    case!(cases, root, "fileExistsOnDirectory", {
        Ok(json!(fs.file_exists("m").await?))
    });
    case!(cases, root, "directoryExistsOnFile", {
        Ok(json!(fs.directory_exists("m/file.txt").await?))
    });
    case!(cases, root, "directoryExistsRoot", {
        Ok(json!(fs.directory_exists("").await?))
    });
    case!(cases, root, "has", {
        Ok(json!([
            fs.has("m/file.txt").await?,
            fs.has("m").await?,
            fs.has("missing.txt").await?
        ]))
    });

    cases
}

async fn listing(files: &TestFiles) -> Vec<(&'static str, Value)> {
    let (fs, root) = fresh(files, "listing");
    let root = root.as_str();
    let mut cases = Vec::new();

    fs.write("file1.txt", b"content1", config())
        .await
        .expect("the file is written");
    fs.write("file2.txt", b"content22", with_visibility(Visibility::Private))
        .await
        .expect("the file is written");
    fs.create_directory("subdir", config())
        .await
        .expect("the directory is created");
    fs.write("subdir/file3.txt", b"content3", config())
        .await
        .expect("the file is written");
    fs.create_directory("pubdir", with_visibility(Visibility::Public))
        .await
        .expect("the directory is created");
    fs.write("subdir/deep/file4.txt", b"content4", config())
        .await
        .expect("the file is written");
    case!(cases, root, "listShallow", {
        Ok(entries(fs.list_contents("", false).await?))
    });
    case!(cases, root, "listDeep", {
        Ok(entries(fs.list_contents("", true).await?))
    });
    case!(cases, root, "listSubdirectory", {
        Ok(entries(fs.list_contents("subdir", false).await?))
    });
    case!(cases, root, "listSubdirectoryDeep", {
        Ok(entries(fs.list_contents("subdir", true).await?))
    });
    case!(cases, root, "listMissing", {
        Ok(entries(fs.list_contents("missing", false).await?))
    });
    case!(cases, root, "listFile", {
        Ok(entries(fs.list_contents("file1.txt", false).await?))
    });
    case!(cases, root, "listSymbolicLink", {
        std::os::unix::fs::symlink(format!("{root}/file1.txt"), format!("{root}/pubdir/link.txt"))
            .expect("the link is created");
        Ok(entries(fs.list_contents("pubdir", false).await?))
    });
    case!(cases, root, "listSymbolicLinkDeep", {
        Ok(entries(fs.list_contents("", true).await?))
    });
    case!(cases, root, "fileExistsSymbolicLink", {
        Ok(json!(fs.file_exists("pubdir/link.txt").await?))
    });
    case!(cases, root, "readSymbolicLink", {
        Ok(json!(text(fs.read("pubdir/link.txt").await?)))
    });
    case!(cases, root, "deleteDirectoryWithSymbolicLink", {
        fs.delete_directory("pubdir").await?;
        Ok(json!([
            fs.directory_exists("pubdir").await?,
            text(fs.read("file1.txt").await?)
        ]))
    });

    cases
}

/// Whether a case refused here as the PHP refused it: the same error, the same head of message.
fn is_same_refusal(php: &Value, computed: &Value, head: &str) -> bool {
    let php_message = php["error"]["message"].as_str().unwrap_or_default();
    let computed_message = computed["error"]["message"].as_str().unwrap_or_default();

    php["error"]["name"].is_string() == true
        && php["error"]["name"] == computed["error"]["name"]
        && php_message.starts_with(head) == true
        && computed_message.starts_with(head) == true
}

#[tokio::test]
async fn answers_on_every_measured_case_what_the_php_answers() {
    let php = support::measurement();
    let files = support::test_files();
    let mut computed = Vec::new();
    let mut gaps = Vec::new();

    computed.extend(reading_and_writing(&files).await);
    computed.extend(deleting(&files).await);
    computed.extend(creating_directories(&files).await);
    computed.extend(writing_permissions(&files).await);
    computed.extend(telling_visibility(&files).await);
    computed.extend(moving_and_copying(&files).await);
    computed.extend(telling_metadata(&files).await);
    computed.extend(listing(&files).await);

    for (name, value) in &computed {
        let measured = &php["cases"][name];
        let is_same = match SYSTEM_REASONS.iter().find(|(case, _)| case == name) {
            Some((_, head)) => is_same_refusal(measured, value, head),
            None => measured == value,
        };

        if is_same == false {
            gaps.push(format!("{name}: the PHP gives {measured}, here {value}"));
        }
    }

    assert_eq!(gaps, Vec::<String>::new());
    assert_eq!(php["cases"].as_object().expect("the cases").len(), 82);
    assert_eq!(computed.len() + TYPED_AWAY.len(), 82);
}

#[test]
fn normalizes_every_measured_path_as_the_php_does() {
    let php = support::measurement();
    let paths = php["normalize"].as_array().expect("the paths");
    let mut gaps = Vec::new();

    for measured_path in paths {
        let path = measured_path["path"].as_str().expect("a path");
        let computed = match normalize_path(path) {
            Ok(normalized) => json!({ "result": normalized }),
            Err(error) => json!({ "error": { "name": error.name(), "message": error.message() } }),
        };

        if computed["result"] != measured_path["result"] || computed["error"] != measured_path["error"] {
            gaps.push(format!("{path:?}: the PHP gives {measured_path}, here {computed}"));
        }
    }

    assert_eq!(gaps, Vec::<String>::new());
    assert_eq!(paths.len(), 42);
}

#[tokio::test]
async fn types_every_measured_file_as_the_php_does() {
    let php = support::measurement();
    let typed = php["mimeTypes"].as_array().expect("the files");
    let files = support::test_files();
    let (fs, root) = fresh(&files, "types");
    let mut gaps = Vec::new();
    let mut by_extension = 0;

    for measured_file in typed {
        let file = measured_file["file"].as_str().expect("a file");
        let contents = support::hex(measured_file["contents"].as_str().expect("a content"));

        fs.write(file, &contents, config()).await.expect("the file is written");
        let computed = measured(&root, fs.mime_type(file).await.map(Value::String));
        let is_same = computed["result"] == measured_file["result"] && computed["error"] == measured_file["error"];

        match TYPED_BY_EXTENSION.iter().find(|(known, _)| *known == file) {
            Some((_, answered)) => {
                let expected = match answered {
                    Some(mime_type) => json!({ "result": mime_type }),
                    None => measured(&root, Err(FileProviderError::unable_to_retrieve_mime_type(file, ""))),
                };

                by_extension += 1;
                if computed != expected || is_same == true {
                    gaps.push(format!(
                        "{file}: typed by its extension, {expected} is expected, here {computed}; the PHP gives \
                         {measured_file}"
                    ));
                }
            }
            None if is_same == false => {
                gaps.push(format!("{file}: the PHP gives {measured_file}, here {computed}"));
            }
            None => {}
        }
    }

    assert_eq!(gaps, Vec::<String>::new());
    assert_eq!(typed.len(), 65);
    assert_eq!(by_extension, TYPED_BY_EXTENSION.len());
}
