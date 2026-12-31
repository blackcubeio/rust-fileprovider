# API — FileProvider

## Types

The options and the results are typed by the structs and the enums of the crate.

| Type | Description |
|------|-------------|
| `FileProviderOptions` | `filesystems`, `default_alias`, `temp_alias` |
| `FilesystemConfig` | `Local { path }` or `S3(S3FilesystemOptions)` (`bucket`, `key`, `secret`, `region`, `endpoint`, `prefix`, `path_style_endpoint`) |
| `CacheFileOptions` | `file_provider`, `cache_path`, `cache_url` |
| `ListEntry` | an entry of `list_contents()`: `entry_type`, `path`, `file_size`, `last_modified`, `visibility` |
| `FileConfig` | what a write, a directory creation, a move or a copy is told: `visibility`, `directory_visibility`, `retain_visibility` |
| `Visibility` | `Public` or `Private`; `as_str()` gives `public` or `private`, `"public".parse()` gives a `Visibility` |
| `EntryType` | `File` or `Directory`; `as_str()` gives `file` or `dir` |
| `FileStream` | the content of a file as a stream: a pinned, boxed `tokio::io::AsyncRead` |
| `Filesystem` | the trait of the file operations: `FileProvider` and every filesystem implement it |

Every file operation is a future — `FilesystemFuture<T>`, a pinned, boxed future of `Result<T, FileProviderError>`.
They are the methods of the trait `Filesystem`, which has to be in scope:

| Method | Description |
|--------|-------------|
| `file_exists(path: &str) -> FilesystemFuture<bool>` | Check if file exists |
| `directory_exists(path: &str) -> FilesystemFuture<bool>` | Check if directory exists |
| `has(path: &str) -> FilesystemFuture<bool>` | Check if file or directory exists |
| `read(path: &str) -> FilesystemFuture<Vec<u8>>` | Read file contents |
| `read_stream(path: &str) -> FilesystemFuture<FileStream>` | Read file as stream |
| `write(path: &str, contents: &[u8], config: FileConfig) -> FilesystemFuture<()>` | Write file contents |
| `write_stream(path: &str, stream: &mut (dyn AsyncRead + Send + Unpin), config: FileConfig) -> FilesystemFuture<()>` | Write file from stream |
| `delete(path: &str) -> FilesystemFuture<()>` | Delete a file |
| `delete_directory(path: &str) -> FilesystemFuture<()>` | Delete a directory recursively |
| `create_directory(path: &str, config: FileConfig) -> FilesystemFuture<()>` | Create a directory |
| `move_file(source: &str, destination: &str, config: FileConfig) -> FilesystemFuture<()>` | Move a file |
| `copy_file(source: &str, destination: &str, config: FileConfig) -> FilesystemFuture<()>` | Copy a file |
| `mime_type(path: &str) -> FilesystemFuture<String>` | Get MIME type |
| `file_size(path: &str) -> FilesystemFuture<u64>` | Get file size |
| `last_modified(path: &str) -> FilesystemFuture<i64>` | Get last modified timestamp, in seconds |
| `visibility(path: &str) -> FilesystemFuture<Visibility>` | Get file visibility |
| `set_visibility(path: &str, visibility: Visibility) -> FilesystemFuture<()>` | Set file visibility |
| `list_contents(path: &str, recursive: bool) -> FilesystemFuture<Vec<ListEntry>>` | List directory contents |

The lifetimes are left out of the table. `config` is a `FileConfig`: `FileConfig::default()` tells nothing,
`FileConfig { visibility: Some(Visibility::Private), ..FileConfig::default() }` tells a visibility.

## FileProvider

Multi-filesystem manager. Routes operations based on path prefix aliases.

### Constants

| Constant | Value | Description |
|----------|-------|-------------|
| `FileProvider::ALIAS_TMP` | `@bltmp` | Default temporary storage prefix |
| `FileProvider::ALIAS_FS` | `@blfs` | Default permanent storage prefix |

### Constructor

```rust
let provider = FileProvider::new(FileProviderOptions {
    filesystems: Vec::new(),              // (alias, config), in their order
    default_alias: "@blfs".to_string(),   // fallback for paths without prefix
    temp_alias: "@bltmp".to_string(),     // temporary uploads alias
})?;
```

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `filesystems` | `Vec<(String, FilesystemConfig)>` | empty | Filesystem config (alias, config) |
| `default_alias` | `String` | `@blfs` | Default filesystem alias |
| `temp_alias` | `String` | `@bltmp` | Temporary uploads alias |

The defaults are those of `FileProviderOptions::default()`. The image driver is not an option: see
[Driver selection](#driver-selection).

`FileProvider::new()` gives a `Result`. An S3 filesystem without a key and a secret is the error
`InvalidConfigurationException` (`Either credentials or key/secret pair must be provided`), a local folder that
cannot be created the error `UnableToCreateDirectory`, an image driver the environment names and the build does not
hold the error `InvalidArgumentException`.

### Filesystem management

#### add_filesystem

Register a filesystem under an alias prefix: any type that implements the trait `Filesystem`, in an `Arc`.

```rust
use std::sync::Arc;

use blackcube_fileprovider::LocalFilesystem;

provider.add_filesystem("@blcdn", Arc::new(LocalFilesystem::new("/var/www/cdn")?));
```

#### get_filesystem

Retrieve a registered filesystem. The error `UnknownFilesystemException` if not found.

```rust
let filesystem = provider.get_filesystem("@blfs")?;
```

#### has_filesystem

Check if a filesystem is registered under an alias.

```rust
if provider.has_filesystem("@blfs") == true {
    // filesystem is available
}
```

#### get_aliases

List all registered filesystem aliases, in the order of registration.

```rust
let aliases = provider.get_aliases(true);      // ["@blfs", "@bltmp"]
let permanent = provider.get_aliases(false);   // ["@blfs"]
```

### Path resolution

#### extract_paths

Split a prefixed path into alias + relative path.

```rust
let (alias, relative_path) = provider.extract_paths("@blfs/images/photo.jpg");
// alias = "@blfs"
// relative_path = "images/photo.jpg"

let (default_alias, path) = provider.extract_paths("no-prefix.txt");
// default_alias = "@blfs" (default alias)
// path = "no-prefix.txt"
```

An unknown prefix is not an error: `@other/a.jpg` is a folder name on the default filesystem.

#### can_handle

Check if a path prefix matches a registered filesystem.

```rust
provider.can_handle("@blfs/file.jpg");      // true
provider.can_handle("@unknown/file.jpg");   // false
```

`is_temp_path(path)` tells whether a path is on the temporary alias; `get_temp_alias()` and `get_default_alias()`
give the two aliases.

### File operations

#### write / read

```rust
provider.write("@bltmp/upload.jpg", &content, FileConfig::default()).await?;

let content = provider.read("@blfs/images/photo.jpg").await?;   // a Vec<u8>
```

#### write_stream / read_stream

```rust
let mut file = tokio::fs::File::open("/tmp/large-file.zip").await?;

provider.write_stream("@blfs/archive.zip", &mut file, FileConfig::default()).await?;

let stream = provider.read_stream("@blfs/archive.zip").await?;
```

#### move_file

Move a file, including across filesystems. Cross-filesystem moves are read + write + delete (not atomic).

```rust
// Same filesystem
provider.move_file("@blfs/old-name.jpg", "@blfs/new-name.jpg", FileConfig::default()).await?;

// Cross-filesystem (e.g. local → S3)
provider.move_file("@bltmp/upload.jpg", "@blfs/images/photo.jpg", FileConfig::default()).await?;
```

#### copy_file

```rust
provider.copy_file("@blfs/original.jpg", "@bltmp/backup.jpg", FileConfig::default()).await?;
```

#### delete / delete_directory / create_directory

```rust
provider.delete("@blfs/old-file.jpg").await?;

provider.delete_directory("@bltmp/chunks").await?;

provider.create_directory("@blfs/images", FileConfig::default()).await?;
```

#### file_exists / directory_exists / has

```rust
if provider.file_exists("@blfs/image.jpg").await? == true {
    // file exists
}

if provider.directory_exists("@blfs/images").await? == true {
    // directory exists
}

// has() checks both files and directories
if provider.has("@blfs/something").await? == true {
    // file or directory exists
}
```

#### mime_type / file_size / last_modified

```rust
let mime = provider.mime_type("@blfs/photo.jpg").await?;
// "image/jpeg"

let size = provider.file_size("@blfs/photo.jpg").await?;
// 245760

let timestamp = provider.last_modified("@blfs/photo.jpg").await?;
// 1709500000
```

On a local filesystem the MIME type is told by the first bytes of the file, by its extension when they tell nothing;
when neither tells, it is the error `UnableToRetrieveMetadata`. On an S3 it is the type set when the file was written.

#### visibility / set_visibility

```rust
let visibility = provider.visibility("@blfs/photo.jpg").await?;
// Visibility::Public or Visibility::Private

provider.set_visibility("@blfs/photo.jpg", Visibility::Private).await?;
```

#### list_contents

```rust
let entries = provider.list_contents("@blfs", false).await?;
for entry in &entries {
    let path = &entry.path;                // relative path
    let entry_type = entry.entry_type;     // EntryType::File or EntryType::Directory
}
```

### Image processing (fluent)

Requires the feature `image`, on by default. Chain processors before `read()`, `read_stream()`, `write()` or
`write_stream()`. Each call returns a new instance. The chain applies to JPEG, PNG, GIF and WebP images; anything
else passes through untouched.

#### scale

Scale proportionally, to a width, to a height, or inside both.

```rust
let scaled = provider.scale(Some(300), None).read("@blfs/image.jpg").await?;

let by_height = provider.scale(None, Some(200)).read("@blfs/image.jpg").await?;
```

#### cover

Fill area and crop overflow.

```rust
let covered = provider.cover(800, 600).read("@blfs/image.jpg").await?;
```

#### pad

Contain in area with background color: hexadecimal, `rgb()`, `rgba()`, an HTML name or `transparent`.

```rust
let padded = provider.pad(1920, 1080, "#ffffff").read("@blfs/image.jpg").await?;
```

#### crop

Crop to dimensions at a specific position. Without a position, the image is scaled to fill the area first, exactly
like `cover()` — it is not a cut out of the original.

```rust
let centred = provider.crop(200, 200, None, None).read("@blfs/image.jpg").await?;

let cropped = provider.crop(200, 200, Some(50), Some(100)).read("@blfs/image.jpg").await?;
```

#### rotate

Rotate counterclockwise by angle in degrees.

```rust
let rotated = provider.rotate(90.0).read("@blfs/image.jpg").await?;
```

#### flip

Mirror horizontally or vertically: `horizontal` mirrors left and right, any other value top and bottom.

```rust
let mirrored = provider.flip("horizontal").read("@blfs/image.jpg").await?;

let upside_down = provider.flip("vertical").read("@blfs/image.jpg").await?;
```

#### grayscale

Convert to grayscale.

```rust
let grey = provider.grayscale().read("@blfs/image.jpg").await?;
```

#### blur

Apply gaussian blur, `amount` times.

```rust
let blurred = provider.blur(10).read("@blfs/image.jpg").await?;
```

#### watermark

Add watermark image — the path of a local file — at a given position with padding.

```rust
let watermarked = provider
    .watermark("/path/to/logo.png", "bottom-right", 10)
    .read("@blfs/image.jpg")
    .await?;
```

#### quality

Set output quality, `0` to `100` for a JPEG — `90` when it is not called, ignored by PNG and GIF; a WebP is always
written without loss. The first call wins.

```rust
let compressed = provider.quality(75).read("@blfs/image.jpg").await?;
```

#### format

Convert format: `jpg`, `png`, `gif`, `webp`. The first call wins. The format changes the bytes, not the name of the
file written.

```rust
let webp = provider.format("webp").read("@blfs/image.jpg").await?;
```

#### Chaining

Processors are immutable and chainable:

```rust
let processed = provider
    .cover(800, 600)
    .grayscale()
    .quality(85)
    .read("@blfs/image.jpg")
    .await?;

// On write
provider
    .pad(1920, 1080, "#ffffff")
    .watermark("/path/to/logo.png", "bottom-right", 10)
    .write("@blfs/image.jpg", &contents, FileConfig::default())
    .await?;
```

#### Driver selection

One driver: `image`, built with the feature `image`. A provider takes the one the environment variable
`FILESYSTEM_IMAGE_DRIVER` names when it is built, `image` when the variable is not set. Naming it, there or in the
code, makes it required:

```rust
let mut provider = FileProvider::new(options)?;

provider.set_image_driver(Some("image"))?;
```

## Filesystems

A filesystem is declared by a `FilesystemConfig` in `filesystems`, or built and given to `add_filesystem()`.

| Type | Description | Requires |
|------|-------------|----------|
| `FilesystemConfig::Local` | Local filesystem (`LocalFilesystem`) | — |
| `FilesystemConfig::S3` | AWS S3 / MinIO (`S3Filesystem`) | the feature `s3` |

### Local

```rust
let filesystems = vec![
    ("@blfs".to_string(), FilesystemConfig::Local { path: "/var/www/storage".to_string() }),
];
```

### S3

```rust
let filesystems = vec![
    (
        "@blfs".to_string(),
        FilesystemConfig::S3(S3FilesystemOptions {
            bucket: "my-bucket".to_string(),
            key: Some("ACCESS_KEY".to_string()),
            secret: Some("SECRET_KEY".to_string()),
            region: Some("eu-west-1".to_string()),
            ..S3FilesystemOptions::default()
        }),
    ),
    // MinIO (S3-compatible)
    (
        "@blcdn".to_string(),
        FilesystemConfig::S3(S3FilesystemOptions {
            bucket: "my-bucket".to_string(),
            key: Some("minioadmin".to_string()),
            secret: Some("minioadmin".to_string()),
            region: Some("us-east-1".to_string()),
            endpoint: Some("http://localhost:9000".to_string()),
            path_style_endpoint: true,   // Required for MinIO
            ..S3FilesystemOptions::default()
        }),
    ),
];
```

An application that has its own client of `aws-sdk-s3` gives it to
`S3Filesystem::from_client(client, "my-bucket", "prefix")`, then the filesystem to `add_filesystem()`.

## ImageManagerFactory

The choice of the image driver. The provider calls it when it is built; use it directly to know the driver a name
gives.

```rust
use blackcube_fileprovider::{ImageDriver, ImageManagerFactory};

let driver = ImageManagerFactory::create(None)?;            // the environment, `image` without it
let named = ImageManagerFactory::create(Some("image"))?;    // Some(ImageDriver::Image)
let is_read = ImageDriver::Image.supports("image/webp");    // true
```

Without a name and without the feature `image`, it gives `None`: nothing is processed. A name that is not known is
the error `InvalidArgumentException` (`Unknown driver: gd`); a driver the build does not hold too
(`Driver "vips" is not available`).

## Errors

Every error is a `FileProviderError`, an enum; `name()` gives the name of the exception of the PHP package,
`message()` and `to_string()` its message.

| Error | Description |
|-------|-------------|
| `UnknownFilesystem` | Filesystem alias not found (`UnknownFilesystemException`) |
| `Runtime` | No filesystem, cache not configured (`RuntimeException`) |
| `InvalidConfiguration` | An S3 filesystem without a key and a secret (`InvalidConfigurationException`) |
| `PathTraversalDetected` | A path that leaves the root of its filesystem (`@bltmp/../x`) |
| `CorruptedPathDetected` | A path that holds a control, format, private use or unassigned character |
| `InvalidVisibilityProvided` | A visibility that is neither `public` nor `private`, from `parse()` |
| `UnableToReadFile`, `UnableToWriteFile`, `UnableToDeleteFile`, `UnableToDeleteDirectory`, `UnableToCreateDirectory`, `UnableToMoveFile`, `UnableToCopyFile`, `UnableToRetrieveMetadata`, `UnableToSetVisibility`, `UnableToListContents`, `UnableToCheckFileExistence`, `UnableToCheckDirectoryExistence` | An operation its filesystem could not do; the message ends with what the system or the S3 answered |
| `S3` | What an S3 refused when the placeholder of a directory is deleted (`S3Exception`) |
| `InvalidArgument` | An image driver that is not known, or not available (`InvalidArgumentException`) |
| `Decoder`, `Geometry`, `DivisionByZero`, `Value`, `Type`, `NotSupported`, `Encoder` | An image that cannot be processed (`DecoderException`, `GeometryException`, `DivisionByZeroError`, `ValueError`, `TypeError`, `NotSupportedException`, `EncoderException`) |
| `Dom`, `Value` | An attribute of `svg()` whose name XML does not take (`DOMException`), or is empty (`ValueError`) |

The enum is `#[non_exhaustive]`: a `match` on it keeps a `_` arm.

```rust
use blackcube_fileprovider::FileProviderError;

match provider.delete(name).await {
    Err(FileProviderError::PathTraversalDetected(_)) => {
        // the name climbs out of its filesystem: nothing was touched, the request is refused
    }
    result => result?,
}
```
