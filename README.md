# blackcube-fileprovider

Several filesystems under aliases, one API: a path carries its alias (`@blfs/images/photo.jpg`, `@bltmp/upload.jpg`)
and the operation goes to the filesystem that serves it — reading, writing, listing, moving and copying, from one
filesystem to another included. The Rust port of `blackcube/fileprovider`: the same aliases, the same operations, the
same errors under the same names — each filesystem measured against its PHP twin. Asynchronous, on tokio.

## Installation

```toml
[dependencies]
blackcube-fileprovider = "1.0"
```

The S3 filesystem comes with the feature `s3`, off by default — as the PHP leaves `league/flysystem-aws-s3-v3` to the
application:

```toml
[dependencies]
blackcube-fileprovider = { version = "1.0", features = ["s3"] }
```

## Usage

A provider is built from its filesystems by alias; a filesystem can be added afterwards:

```rust
use std::sync::Arc;

use blackcube_fileprovider::{
    FileConfig, FileProvider, FileProviderOptions, Filesystem, FilesystemConfig, LocalFilesystem,
};

let mut provider = FileProvider::new(FileProviderOptions {
    filesystems: vec![
        ("@bltmp".to_string(), FilesystemConfig::Local { path: "/var/app/tmp".to_string() }),
        ("@blfs".to_string(), FilesystemConfig::Local { path: "/var/app/storage".to_string() }),
    ],
    ..FileProviderOptions::default()
})?;

provider.add_filesystem("@archive", Arc::new(LocalFilesystem::new("/var/app/archive")?));
```

The operations are those of the trait `Filesystem` — the provider answers it as each filesystem does:

```rust
provider.write("@bltmp/upload.jpg", &bytes, FileConfig::default()).await?;
provider.move_file("@bltmp/upload.jpg", "@blfs/images/photo.jpg", FileConfig::default()).await?; // across filesystems
let contents = provider.read("@blfs/images/photo.jpg").await?;
let mime_type = provider.mime_type("@blfs/images/photo.jpg").await?;
let entries = provider.list_contents("@blfs/images", false).await?;
```

A path without a known alias goes to the default filesystem (`@blfs`).

| Topic | |
|---|---|
| Provider | `FileProvider`: `add_filesystem()`, `get_filesystem()`, `has_filesystem()`, `get_aliases()`, `get_default_alias()`, `get_temp_alias()`, `extract_paths()`, `can_handle()`, `is_temp_path()`; `FileProviderOptions`, `FilesystemConfig` |
| Operations | `Filesystem`: `file_exists()`, `directory_exists()`, `has()`, `read()`, `read_stream()`, `write()`, `write_stream()`, `delete()`, `delete_directory()`, `create_directory()`, `move_file()`, `copy_file()`, `mime_type()`, `file_size()`, `last_modified()`, `visibility()`, `set_visibility()`, `list_contents()` |
| Writing | `FileConfig`: the visibility of the file, the one of the directories created on the way, whether a copy keeps the visibility of its source |
| Local disk | `LocalFilesystem`, under a root folder (Unix): public `0644` / `0755`, private `0600` / `0700` |
| S3 | `S3Filesystem`, under a prefix of a bucket of an S3 or of an S3-compatible store (MinIO); `S3FilesystemOptions` — feature `s3` |
| Listing | `ListEntry`, `EntryType`: the path, the size, the date and the visibility of each entry |
| Paths | `normalize_path()`: a traversal out of the root and a control or unassigned character are refused |
| Errors | `FileProviderError`, under the names and with the messages of the PHP |

## S3

With the feature `s3`, a filesystem is a prefix of a bucket, reached with a key and a secret:

```rust
use blackcube_fileprovider::{FileProvider, FileProviderOptions, FilesystemConfig, S3FilesystemOptions};

let provider = FileProvider::new(FileProviderOptions {
    filesystems: vec![(
        "@blfs".to_string(),
        FilesystemConfig::S3(S3FilesystemOptions {
            bucket: "my-bucket".to_string(),
            key: Some(key),
            secret: Some(secret),
            region: Some("eu-west-3".to_string()),
            endpoint: Some("https://s3.example.com".to_string()), // an S3-compatible service
            prefix: "storage".to_string(),
            path_style_endpoint: true, // required for MinIO
        }),
    )],
    ..FileProviderOptions::default()
})?;
```

Without a key and a secret the options are refused (`InvalidConfigurationException`). An application that has its own
client of `aws-sdk-s3` — its credentials, its region, its endpoint — hands it over:
`S3Filesystem::from_client(client, "my-bucket", "storage")`.

What it answers is what `FlysystemAwsS3` of the PHP was measured to answer:

- A directory is what keys share at their head, or an empty object whose key ends with a slash — its placeholder,
  the one `create_directory()` writes. A shallow listing tells both; a deep listing tells the directories that have a
  placeholder alone.
- `delete_directory()` deletes the files under the directory and its own placeholder; the placeholders of the
  directories under it are left. On the root (`""`) and on a path that opens with a slash, the files are deleted and
  the key of the placeholder is refused by the store: the error `S3Exception`.
- A visibility is an ACL, `public-read` or `private`, and is read back from the grants of the object. A store that
  ignores the ACLs answers `private` whatever was written. A listing does not tell the visibility of its entries.
- `write_stream()` sends the stream in one request up to 16 MiB, in parts of 5 MiB beyond.
- `copy_file()` is one request: the S3 limits it to an object of 5 GB.
- The reason at the end of the message of an error is the code and the message of the S3 (`NoSuchKey: The specified
  key does not exist.`), where the PHP has the sentence of its SDK.

## From the PHP to Rust

- `move()` and `copy()` are `move_file()` and `copy_file()`: `move` is a keyword of Rust.
- The arguments the PHP defaults are told: `FileConfig::default()`, `list_contents(path, false)`, `get_aliases(true)`.
- A visibility is a `Visibility`, not a string: `"public".parse()` gives one, or the error of the PHP.
- The MIME type of a file follows the rules below; they differ from the PHP on the texts libmagic names from their
  content.

## MIME type

`mime_type()` of the local filesystem reads the first 8192 bytes of the file and applies these rules, in this order;
the first that tells gives the type:

1. The content opens with `<svg` or `<!DOCTYPE svg`: `image/svg+xml`.
2. The content opens with `<?xml version=`: `image/svg+xml` when `<svg` is found in the 4096 bytes that follow the
   byte 19, `text/xml` otherwise.
3. The content carries the signature of a binary format (JPEG, PNG, GIF, PDF, gzip, zip…, read by the crate `infer`):
   the type of that format, whatever the name of the file — `image.txt` holding a JPEG is `image/jpeg`.
4. The extension of the file, lowercased, is in the table of `league/mime-type-detection` (1277 extensions): the type
   of the table — `text/plain` for `.txt`, `application/json` for `.json`, `image/png` for an empty `.png`.
5. Otherwise the error `UnableToRetrieveMetadata`: an empty file, a text or unknown bytes without an extension the
   table knows. A path that is not a file is the same error, `No such file exists.`

The rules 1 and 2 are the ones of libmagic as they were measured on the PHP. The PHP asks libmagic for every content,
and libmagic also names texts; no rule reads a text here. Of the 65 files measured on the PHP, 8 are told otherwise:

| File | Content | PHP | Rust |
|---|---|---|---|
| `page.txt` | an HTML page | `text/html` | `text/plain` (rule 4) |
| `script.txt` | a PHP script | `text/x-php` | `text/plain` (rule 4) |
| `script.php` | a PHP script | `text/x-php` | `application/x-httpd-php` (rule 4) |
| `run.sh` | a shell script | `text/x-shellscript` | `application/x-sh` (rule 4) |
| `page` | an HTML page | `text/html` | error (rule 5) |
| `run` | a shell script | `text/x-shellscript` | error (rule 5) |
| `doc` | a JSON | `application/json` | error (rule 5) |
| `archive` | a truncated zip | error | `application/zip` (rule 3) |

On the S3 the type is set when the file is written, and `mime_type()` answers what was set. `write()` applies the
rules 1 to 4 to the first 8192 bytes it is given; `write_stream()` applies the rule 4 alone — the PHP does not read
the content of a stream either. Where no rule tells, the type is `application/octet-stream`, the one the SDK of the
PHP sets. Of the 45 files measured on the PHP, none is told otherwise by `write_stream()`, and 8 by `write()`:

| File | Content | PHP | Rust |
|---|---|---|---|
| `page.txt` | an HTML page | `text/html` | `text/plain` |
| `script.txt` | a PHP script | `text/x-php` | `text/plain` |
| `script.php` | a PHP script | `text/x-php` | `application/x-httpd-php` |
| `run.sh` | a shell script | `text/x-shellscript` | `application/x-sh` |
| `page` | an HTML page | `text/html` | `application/octet-stream` |
| `run` | a shell script | `text/x-shellscript` | `application/octet-stream` |
| `doc` | a JSON | `application/json` | `application/octet-stream` |
| `archive` | a truncated zip | `application/octet-stream` | `application/zip` |

## Related packages

| Package | |
|---|---|
| [`blackcube/fileprovider`](https://packagist.org/packages/blackcube/fileprovider) ([GitHub](https://github.com/blackcubeio/fileprovider)) | the provider for a Yii3 application, on League Flysystem — the reference of this crate |
| [`@blackcube/fileprovider`](https://www.npmjs.com/package/@blackcube/fileprovider) ([GitHub](https://github.com/blackcubeio/nodejs-fileprovider)) | the same provider for Node |

## Tests

```bash
cargo test --all-features
```

Real folders of the disk (`FILESYSTEM_LOCAL_PATH`, see `.env.example`; the temporary folder of the build otherwise),
the cases of the Cests of `blackcube/fileprovider`, and what its `FlysystemLocal` measured —
`tests/support/php-flysystem-local.json`: 82 cases on the edges, 42 paths to normalize, 65 files to type. No mock.

`FILESYSTEM_TYPE` is the one of the PHP. With `local`, the default, every case runs on the disk and the cases that
need an S3 are left aside. With `s3` — and the `FILESYSTEM_S3_*` of `.env.example` — the Cests run on a real bucket,
each test under a prefix of its own, emptied when it ends, along with what `FlysystemAwsS3` measured —
`tests/support/php-flysystem-aws-s3.json`: 100 cases on the edges, 45 files to type.

## License

BSD-3-Clause, see [LICENSE.md](LICENSE.md).
