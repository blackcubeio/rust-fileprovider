# FileProvider

Multi-filesystem file provider with prefix routing, image processing and cached file helpers — the Rust port of
`blackcube/fileprovider` (PHP).

Path prefixes (`@bltmp`, `@blfs`...) route operations to the right filesystem transparently. Cross-filesystem moves,
fluent image processing and SVG inline rendering are part of the crate. No web framework: asynchronous, on tokio.

## Why FileProvider?

| Approach | Problem |
|----------|---------|
| A filesystem alone | One `LocalFilesystem` or `S3Filesystem` = one storage. Need S3 + local? Manage two filesystems. |
| Multiple filesystems | Which one handles `/tmp/upload.jpg`? Which one handles `/cdn/image.jpg`? |
| Manual routing | `if path.starts_with("@tmp")` everywhere |
| Image processing | Read, process, write back. Three operations for one image. |
| **FileProvider** | None of the above |

**You use path prefixes.** `@bltmp/file.jpg` = temporary storage. `@blfs/file.jpg` = permanent storage. FileProvider
routes automatically.

**Cross-filesystem operations are transparent.** `.move_file("@bltmp/upload.jpg", "@blfs/photo.jpg", config)` — local
to S3, S3 to local, whatever. One method.

**Image processing is fluent.** `.scale(Some(300), None).grayscale().read("@blfs/image.jpg")`. Chain what you need.

**CacheFile generates cached URLs.** `cache_file.from("@blfs/photo.jpg").scale(Some(1024), None).get_url()` —
deterministic filename, the one the PHP gives for the same calls, on-disk cache.

**Uploads land in the temporary store.** `blackcube-resumablejs` serves Resumable.js chunked uploads, preview and
delete on `@bltmp`.

## Prerequisites

- A tokio runtime: every file operation is asynchronous
- A Unix system: the local filesystem reads and sets Unix permissions
- `tokio`, `infer`, `md-5`, `sha1`, `xmlparser`, `blackcube-php-compat` — installed with the crate

### Optional dependencies

```toml
# Image processing (scale, cover, pad, crop, watermark...): the crate `image`, with the feature `image`, on by default.
# S3 and S3-compatible storages (MinIO...): the crate `aws-sdk-s3`, with the feature `s3`.
blackcube-fileprovider = { version = "1.2", features = ["s3"] }
```

There is no FTP nor SFTP filesystem.

## Caveats

**Image processing has a cost.** Each `.scale()` or `.grayscale()` reads the full image into memory, processes it,
and outputs. For a 20MB photo, that's 20MB+ in memory per request. Thumbnails on upload? Fine. On-the-fly processing
for every request? Use a CDN with edge processing.

**Cross-filesystem moves are not atomic.** `.move_file("@bltmp/file.jpg", "@blfs/file.jpg", config)` = read + write +
delete. If write fails, the source remains. If delete fails after write, you have duplicates. For critical data, verify
destination exists before deleting source.

**Without the feature `image`, nothing is processed, without a word.** The file operations work and an image is
served as it is stored.

## Differences with the PHP package

The PHP package is the reference. What differs:

| | PHP | Here |
|---|---|---|
| Calls | synchronous, `(string) $cacheFile` | asynchronous, `cache_file.get_url().await` |
| `CacheFile::from()` | static, the instance found through the injector | `cache_file.from()` on the instance the application built |
| `move()`, `copy()` | | `move_file()`, `copy_file()`: `move` is a keyword of Rust |
| Default arguments | `$config = []`, `$recursive = false`, `$height = null`… | every argument is told: `FileConfig::default()`, `list_contents(path, false)`, `scale(Some(300), None)` |
| Errors | exceptions | one enum, `FileProviderError`: `name()` gives the name of the PHP exception, `message()` its message |
| End of an error message | the warning of the PHP function that failed | what the system answered (`No such file or directory (os error 2)`) |
| Visibility | a string | `Visibility::Public`, `Visibility::Private`; `"public".parse()` gives one |
| Filesystems | local, S3, FTP, SFTP | local, S3 |
| Image drivers | `gd`, `imagick`, `vips` | `image`; the rendering aimed at is the one of `gd` |
| Choice of the image driver | `$imageDriver` of the constructor, the best one available otherwise | the environment variable `FILESYSTEM_IMAGE_DRIVER` or `set_image_driver()`, `image` otherwise |
| WebP | written at the quality asked | always written without loss: `quality()` does not change it |
| BMP, AVIF and TIFF | processed | a BMP, AVIF or TIFF source is returned untouched; `format("bmp")`, `format("avif")`, `format("tiff")` and `format("tif")` are the error `NotSupportedException` |
| GIF | the palette GD computes | the palette of the crate `image` |
| Background of `pad()` | `cmyk()`, `hsv()` and `hsl()` are read too | they are the error `DecoderException` |
| File type icons | the folder `CacheFile::FILETYPE_ICONS_PATH` | in the build: `CacheFile::filetype_icon(extension)` gives the content of one |
| MIME type of a local file | libmagic names every content, texts included | the first bytes tell the binary formats, an SVG and an XML; the extension tells the rest |

## Table of contents

- [Installation](installation.md)
- [API — FileProvider](api-fileprovider.md)
- [API — CacheFile](api-cachefile.md)
