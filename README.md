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
| Listing | `ListEntry`, `EntryType`: the path, the size, the date and the visibility of each entry |
| Paths | `normalize_path()`: a traversal out of the root and a control or unassigned character are refused |
| Errors | `FileProviderError`, under the names and with the messages of the PHP |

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

## Related packages

| Package | |
|---|---|
| [`blackcube/fileprovider`](https://packagist.org/packages/blackcube/fileprovider) ([GitHub](https://github.com/blackcubeio/fileprovider)) | the provider for a Yii3 application, on League Flysystem — the reference of this crate |
| [`@blackcube/fileprovider`](https://www.npmjs.com/package/@blackcube/fileprovider) ([GitHub](https://github.com/blackcubeio/nodejs-fileprovider)) | the same provider for Node |

## Tests

```bash
cargo test
```

Real folders of the disk (`FILESYSTEM_LOCAL_PATH`, see `.env.example`; the temporary folder of the build otherwise),
the cases of the Cests of `blackcube/fileprovider`, and what its `FlysystemLocal` measured —
`tests/support/php-flysystem-local.json`: 82 cases on the edges, 42 paths to normalize, 65 files to type. No mock.

## License

BSD-3-Clause, see [LICENSE.md](LICENSE.md).
