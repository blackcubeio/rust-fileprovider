# blackcube-fileprovider

Several filesystems under aliases, one API: a path carries its alias (`@blfs/images/photo.jpg`, `@bltmp/upload.jpg`)
and the operation goes to the filesystem that serves it — reading, writing, listing, moving and copying, from one
filesystem to another included. An image is scaled, cropped, turned or converted on the way, and `CacheFile` gives the
URL of a derived file, written once in a cache folder. The Rust port of `blackcube/fileprovider`: the same aliases, the
same operations, the same errors under the same names, the same names of cached files — each part measured against
its PHP twin. Asynchronous, on tokio.

Documentation: [docs/](https://github.com/blackcubeio/rust-fileprovider/blob/main/docs/index.md) for developers,
[llm-doc/](https://github.com/blackcubeio/rust-fileprovider/blob/main/llm-doc/index.md) for LLMs — both shipped in the
crate as well.

## Installation

```toml
[dependencies]
blackcube-fileprovider = "1.2"
```

The S3 filesystem comes with the feature `s3`, off by default — as the PHP leaves `league/flysystem-aws-s3-v3` to the
application:

```toml
[dependencies]
blackcube-fileprovider = { version = "1.2", features = ["s3"] }
```

The image driver comes with the feature `image`, on by default. Without it — `default-features = false` — the image
methods are still there and nothing is rendered: an image comes out as it was stored, as in the PHP without
`intervention/image`.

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
| Paths | `normalize_path()`: a traversal out of the root and a control, format, private use or unassigned character are refused |
| Images | `FileProvider`: `scale()`, `cover()`, `pad()`, `crop()`, `rotate()`, `flip()`, `grayscale()`, `blur()`, `watermark()`, `quality()`, `format()` — see [Images](#images) |
| Image driver | `ImageManagerFactory`, `ImageDriver`; `set_image_driver()`, `get_image_driver()`; the environment variable `FILESYSTEM_IMAGE_DRIVER` — feature `image`, a default one |
| Derived files | `CacheFile`, `CacheFileOptions`: `from()`, the image methods, `webp()`, `png()`, `jpg()`, `thumbnail()`, `get_url()`, `svg()`, `svg_file()`, `filetype_icon()` — see [Derived files](#derived-files) |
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

## Images

Each image method gives a clone of the provider with one more operation; the clone applies them, in the order they
were asked, to the images it reads and writes — the provider it was taken from is left as it was:

```rust
// Read: the stored file is left as it is, the image comes out rendered.
let thumbnail = provider.cover(300, 200).quality(80).read("@blfs/images/photo.jpg").await?;

// Write: the image is rendered, then stored.
provider.scale(Some(1600), None).format("webp").write("@blfs/images/photo.webp", &bytes, FileConfig::default()).await?;
```

| Method | |
|---|---|
| `scale(width, height)` | inside a width, a height or both, the proportions kept |
| `cover(width, height)` | the area filled: scaled, then cropped at its center |
| `pad(width, height, background)` | the whole image inside the area, at its center, on a background (`#rgb`, `#rrggbb`, with an alpha or not, `rgb()`, `rgba()`, an HTML name, `transparent`) |
| `crop(width, height, x, y)` | an area cut out from the offset `(x, y)`; without `x`, the same as `cover()` |
| `rotate(angle)` | counter-clockwise, in degrees |
| `flip(direction)` | `horizontal`, or any other direction for top to bottom |
| `grayscale()` | shades of gray |
| `blur(amount)` | blurred `amount` times |
| `watermark(image, position, padding)` | an image of the local disk laid over, at a named position (`top-left`, `top`, `top-right`, `left`, `center`, `right`, `bottom-left`, `bottom`, `bottom-right`) |
| `quality(quality)` | the quality the image is encoded at, `90` when none is told; the first one told is kept |
| `format(format)` | `jpg`, `png`, `gif` or `webp`, the format of the source when none is told; the first one told is kept |

The driver reads and writes JPEG, PNG, GIF — animated ones included — and WebP, in Rust alone: no library to install.
Any other content goes through untouched. It renders as the GD driver of Intervention Image 3 does: the sizes, the
positions, the transparency and the orientation an EXIF tells are the ones measured on the PHP, and the pixels of a
PNG rendered from a PNG, a GIF or a WebP are the same ones.

The driver is told by the environment variable `FILESYSTEM_IMAGE_DRIVER`, `image` when it is not set — the driver
above, the only one for now. A name that is not known is refused when the provider is built (`Unknown driver: gd`), a
driver the build does not hold too. `set_image_driver(Some("image"))` tells it in the code, as the `$imageDriver` of
the constructor of the PHP does.

Where it leaves the PHP:

- A WebP is always written without loss: `quality()` does not change it.
- `bmp`, `avif`, `tiff` and `tif` are not written — `format("avif")` is the error `NotSupportedException` — and a BMP,
  an AVIF or a TIFF that is stored goes through untouched.
- A GIF takes the palette of the crate `image`, not the one GD computes; a JPEG and a WebP are written by the encoders
  of the crate `image`: their pixels are close to the ones of the PHP, not the same ones.
- A colour written `cmyk()`, `hsv()` or `hsl()` is not read (`DecoderException`).
- `watermark()` takes the path of a file of the local disk.

## Derived files

`CacheFile` gives the URL of a file derived from a stored one. The derived file is written in a cache folder the first
time its URL is asked, and served from there afterwards. Its name is the one the PHP gives for the same calls —
`<folder>/<name>-<hash>.<extension>`, the hash being the first 6 characters of the SHA-1 of the relative path followed
by the calls:

```rust
use blackcube_fileprovider::{CacheFile, CacheFileOptions};

let cache_file = CacheFile::new(CacheFileOptions {
    file_provider: provider.clone(),
    cache_path: Some("/var/www/public/assets".to_string()), // the cache folder
    cache_url: Some("/assets".to_string()),                 // the URL it is served at
});

let url = cache_file.from("@blfs/images/photo.jpg").get_url().await?;
// "/assets/images/photo-1a9f69.jpg"

let scaled = cache_file.from("@blfs/images/photo.jpg").scale(Some(1600), None).get_url().await?;
// "/assets/images/photo-8f75f0.jpg", in PHP and here
```

`from()` gives a clone for a stored file; the image methods are those of the provider, with `webp()`, `png()` and
`jpg()` for `format()`, and each gives a clone too. `get_url()` is empty without a path and for a file that does not
exist; it is the error `RuntimeException` when `cache_path` or `cache_url` is not told. The cache is not emptied: a
file that is there is served as it is.

`thumbnail(width, height)` is a preview of any file — one size alone makes it square:

- an image (`png`, `jpg`, `jpeg`, `gif`, `webp`): `cover()` at that size; an `avif` as it is stored, the image driver
  does not read it;
- an SVG: the file as it is;
- any other file: the icon of its extension, a PNG the crate carries (31 of them), `file` for an extension without one.

```rust
let preview = cache_file.from("@blfs/documents/report.pdf").thumbnail(Some(200), None).get_url().await?;
```

The same icons are given without a cache folder, for a route that answers one itself — where the PHP reads the
folder `CacheFile::FILETYPE_ICONS_PATH`:

```rust
let icon = CacheFile::filetype_icon("pdf"); // the PNG of `pdf`; the one of `file` for an extension without one
```

### Inline SVG

`svg()` gives the content of a stored SVG, to put in a page, with attributes set on its root — an existing attribute
is replaced, the others and the children are kept:

```rust
let icon = cache_file.from("@blfs/icons/check.svg").svg(&[("class", "w-5 h-5"), ("aria-hidden", "true")], true).await?;
// <svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100" class="w-5 h-5" aria-hidden="true">…</svg>

let url = cache_file.from("@blfs/icons/check.svg").svg_file().await?; // svg(&[], false)
// "/assets/icons/check.svg"
```

The SVG is cached under its relative path, as it is stored. With options, it comes back as libxml writes it for the
PHP (`DOMDocument::saveXML()`), byte for byte: the root alone — without the XML declaration and the DOCTYPE —, the
namespace declarations first, an empty element as `<x/>`, the characters out of ASCII of an attribute as `&#x…;`
unless the SVG declares an encoding. An SVG that is not well formed, or whose root is not `svg`, comes back
untouched. An option whose name is not a name of XML is the error `DOMException` (`Invalid Character Error`), an
empty name the error `ValueError`, as `DOMElement::setAttribute()` refuses them.

## From the PHP to Rust

- `move()` and `copy()` are `move_file()` and `copy_file()`: `move` is a keyword of Rust.
- The arguments the PHP defaults are told: `FileConfig::default()`, `list_contents(path, false)`, `get_aliases(true)`,
  `scale(Some(1600), None)`, `pad(800, 600, "#000000")`, `watermark(path, "bottom-right", 10)`, `svg(&[], true)`.
- The image driver is told by the environment (`FILESYSTEM_IMAGE_DRIVER`) or by `set_image_driver()`, not by an
  argument of the constructor; the PHP picks the best of `vips`, `imagick` and `gd`, there is one driver here.
- A `CacheFile` is built from a `CacheFileOptions`, and `from()` is called on the one the application built, where
  `CacheFile::from()` of the PHP is static; `__toString()` is `get_url()`, awaited.
- The file type icons are in the build, not in a folder: `CacheFile::FILETYPE_ICONS_PATH` is
  `CacheFile::filetype_icon(extension)`, the content of the icon.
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

The images and the derived files are played against what the PHP measured too, on PHP 8.5 — GD 2.3.3 and
Intervention Image 3.11 for the images:

| Measurement | |
|---|---|
| `php-image.json` | 583 chains of image calls over twelve sources: the size, the format, twenty pixels, the place of a watermark, the images of a GIF, or the error |
| `php-image-orientation.json` | the ten orientations an EXIF tells |
| `php-cache-file.json` | 129 chains of `CacheFile` calls over 21 stored files: the URL, what is written in the cache folder, or the error |
| `php-filetype-icons.json` | the 31 file type icons, by their length and their SHA-1, and the icon given for 9 extensions |
| `php-svg.json` | 60 SVG and the options set on them, 19 of them refused by libxml: what `svg()` gives back, byte for byte |
| `php-svg-names.json` | the names `DOMElement::setAttribute()` takes and refuses (libxml 2.9.13), the characters it writes in a value |

## License

BSD-3-Clause, see [LICENSE.md](LICENSE.md).
