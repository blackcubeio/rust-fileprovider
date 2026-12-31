# fileprovider — `FileProvider`

File: `src/file_provider.rs`. Every value below marked "measured" was read on the build on 2026-12-31, with the
default features, on two local filesystems.

## Options (`FileProviderOptions`, `src/file_provider.rs:36-53`)

```rust
let provider = FileProvider::new(FileProviderOptions {
    filesystems: vec![
        ("@blfs".to_string(), FilesystemConfig::Local { path: "/srv/app/uploads".to_string() }),
        ("@bltmp".to_string(), FilesystemConfig::Local { path: "/srv/app/tmp".to_string() }),
    ],
    ..FileProviderOptions::default()
})?;
```

| Option | Default (`FileProviderOptions::default()`) |
|---|---|
| `filesystems: Vec<(String, FilesystemConfig)>` | empty |
| `default_alias: String` | `@blfs` |
| `temp_alias: String` | `@bltmp` |

The image driver is not an option: the environment variable `FILESYSTEM_IMAGE_DRIVER` when the provider is built,
`set_image_driver(Some(name))` afterwards (`image.md`). `FileProvider::new()` gives a `Result`.

| Filesystem | Keys |
|---|---|
| `FilesystemConfig::Local { path }` | `path` — absolute: a relative path would depend on the working directory; the folder is created, private, when it is missing (`src/local_filesystem.rs:42-61`) |
| `FilesystemConfig::S3(S3FilesystemOptions)`, with the feature `s3` | `bucket`, `key` and `secret` (both mandatory), `region`, `endpoint` (absent: the one of the SDK), `prefix` (`""`), `path_style_endpoint` (`false`; MinIO needs `true`) (`src/s3_filesystem.rs:38-51`); without a key and a secret → `InvalidConfigurationException: Either credentials or key/secret pair must be provided` at construction |
| any other kind | none: `FilesystemConfig` is an enum of these two (`src/file_provider.rs:25-32`); a filesystem of another kind goes through `add_filesystem()` |

Local files are written `0644` (public) or `0600` (private), directories `0755` / `0700`
(`src/local_filesystem.rs:23-26`); a file whose visibility is not told keeps the permissions the system gives it and a
directory created on the way is private (measured: a written file is `public`, its directory `private`).

## Registry

| Method | Behaviour |
|---|---|
| `add_filesystem(&mut self, alias: &str, filesystem: Arc<dyn Filesystem>) -> &mut FileProvider` | registers a filesystem built elsewhere; an alias already registered keeps its place and takes the filesystem |
| `get_filesystem(alias) -> Result<Arc<dyn Filesystem>, FileProviderError>` | `UnknownFilesystemException: Unknown filesystem alias: @zz` |
| `has_filesystem(alias) -> bool` | |
| `get_aliases(with_tmp: bool) -> Vec<String>` | in order of registration: `["@blfs", "@bltmp"]`; `false` leaves out the temporary alias |
| `get_default_alias()`, `get_temp_alias()` | `&str` |

A `FileProvider` is `Clone`; a clone shares the filesystems of its original (`src/file_provider.rs:64-74`).

## Routing

| Call (measured) | Result |
|---|---|
| `extract_paths("@blfs/a/b.jpg")` | `("@blfs", "a/b.jpg")` |
| `extract_paths("a/b.jpg")` | `("@blfs", "a/b.jpg")` — no alias: the default one |
| `extract_paths("@other/a.jpg")` | `("@blfs", "@other/a.jpg")` — an unknown alias is a folder name on the default filesystem |
| `extract_paths("@blfs")` | `("@blfs", "")` |
| `can_handle("@blfs/a")`, `can_handle("a/b")`, `can_handle("@other/a")` | `true`, `false`, `false` |
| `is_temp_path("@bltmp/x")` | `true` |

- An operation on a path whose alias — or the default alias — has no filesystem →
  `UnknownFilesystemException: Unknown filesystem alias: @blfs`.
- A provider without any filesystem → `RuntimeException: No filesystems configured.`
  (`src/file_provider.rs:302-310`).
- A path that leaves the root of its filesystem (`@bltmp/../x`, `@bltmp/sub/../../x`) → the error
  `FileProviderError::PathTraversalDetected`, `Path traversal detected: ../x` — the path without its alias (measured
  on `file_exists`, `write`, `delete`; `normalize_path()`, `src/path.rs:11-30`). `@blfs/a/../y.txt` stays inside:
  written as `y.txt`.
- A path that holds a control, format, private use or unassigned character →
  `FileProviderError::CorruptedPathDetected`.

## Operations

The methods of the trait `Filesystem` (`src/filesystem.rs:120-183`), each a `FilesystemFuture<'a, T>` — a pinned,
boxed future of `Result<T, FileProviderError>`. `FileProvider` implements it: a provider is a filesystem.

| Method | Returns / does |
|---|---|
| `file_exists(path)`, `directory_exists(path)` | `bool` |
| `has(path)` | a file or a directory |
| `read(path)` | `Vec<u8>`; a missing file → `UnableToReadFile: Unable to read file from location: missing.jpg. No such file or directory (os error 2)` (measured); a directory of a local filesystem reads as an empty content, as in PHP (`src/local_filesystem.rs:306-317`) |
| `read_stream(path)` | `FileStream`; dropping it closes it |
| `write(path, contents: &[u8], config: FileConfig)` | parent directories created, an existing file replaced |
| `write_stream(path, stream: &mut (dyn AsyncRead + Send + Unpin), config: FileConfig)` | the stream is read to its end and stays to the caller |
| `delete(path)` | a missing file is not an error |
| `delete_directory(path)` | the directory and everything in it; a missing directory is not an error |
| `create_directory(path, config: FileConfig)` | |
| `move_file(source, destination, config: FileConfig)`, `copy_file(…)` | same filesystem: the filesystem does it; two filesystems: by stream, the destination taking `config.visibility` when it is told and not the visibility of the source; a missing source → `UnableToReadFile: Unable to read file from location: <path>. <reason>` before anything is written (`src/file_provider.rs:454-493`) |
| `mime_type(path)` | on a local filesystem, told by the first 8192 bytes of the file, by the extension when they tell nothing, the error `UnableToRetrieveMetadata` when neither tells (`src/local_filesystem.rs:487-506`, `src/mime_type.rs:24-38`) |
| `file_size(path)` | bytes, `u64` |
| `last_modified(path)` | whole seconds, `i64` |
| `visibility(path)`, `set_visibility(path, visibility: Visibility)` | `Visibility::Public` / `Visibility::Private` |
| `list_contents(path, recursive: bool)` | `Vec<ListEntry>`: `{ entry_type: EntryType, path, file_size: Option<u64>, last_modified: Option<i64>, visibility: Option<Visibility> }`, `path` relative to the root of the filesystem; a missing directory or a file lists nothing |

Measured listing of `@blfs/contents` (recursive):
`{ entry_type: Directory, path: "contents/12", file_size: None, last_modified, visibility: Some(Private) }`,
`{ entry_type: File, path: "contents/12/photo.jpg", file_size: Some(3394), last_modified, visibility: Some(Public) }`.

`config` is a `FileConfig` (`src/filesystem.rs:58-77`): `visibility` (the one of the file written, moved or copied,
of the directory created), `directory_visibility` (the one of the directories created on the way, private when
absent), `retain_visibility` (whether a copy takes the visibility of its source when `visibility` is absent; `true`
by default). `FileConfig::default()` tells nothing; `FileConfig { visibility: Some(Visibility::Private),
..FileConfig::default() }` tells one.

## Filesystems

The two filesystems are written in the crate; each answers as its PHP twin does.

| Filesystem | What it answers |
|---|---|
| `LocalFilesystem::new(path)` (`src/local_filesystem.rs`) | Unix. A file is written under an exclusive lock. `visibility()` of a directory is told as the one of a file: `public` (measured). `list_contents()` gives the error `UnableToListContents` on a symbolic link. `move_file()` moves a file, or a directory with what it holds. `copy_file()` gives the copy the visibility asked, the one of its source otherwise, unless `retain_visibility` is `false` |
| `S3Filesystem::new(options)`, `S3Filesystem::from_client(client, bucket, prefix)` — a client of `aws-sdk-s3` configured by the application (`src/s3_filesystem.rs:86-120`) | A file is an object under the prefix. A directory is what keys share at their head, or its placeholder: an empty object whose key ends with a slash, the one `create_directory()` writes. A shallow listing tells both, a deep listing the directories that have a placeholder alone; the visibility of an entry is not told. `delete_directory()` deletes the files under the directory and its own placeholder, not the placeholders under it. A visibility is an ACL, `public-read` or `private`, read back from the grants of the object; a file written without one is private. `write()` sets the MIME type from the first 8192 bytes then from the extension, `write_stream()` from the extension alone, `application/octet-stream` when nothing tells; `mime_type()` answers what was set. `write_stream()` sends one request up to 16 MiB, parts of 5 MiB beyond. The reason at the end of an error message is the code and the message of the S3 |

## Upload flow

An upload lands on the temporary alias, then is moved where it stays:

```rust
provider.move_file("@bltmp/upload.jpg", "@blfs/contents/12/photo.jpg", FileConfig::default()).await?;
```
