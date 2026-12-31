# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

## [1.2.1] - 2026-12-31

- Documentation: `docs/` for developers and `llm-doc/` for LLMs, shipped in the crate.
- README: `normalize_path()` refuses a format or a private use character too; the thumbnail of an `avif` is the
  file as it is stored.

## [1.2.0] - 2026-12-24

- Derived files: `CacheFile::filetype_icon(extension)` gives a file type icon — the PNG of the extension, the one of
  `file` for an extension without one — where the PHP reads the folder `CacheFile::FILETYPE_ICONS_PATH`: a route can
  answer an icon without a cache folder.
- Tested against what the PHP measured in `tests/support`: the 31 icons, and the one given for 9 extensions.

## [1.1.0] - 2026-12-24

- **To check when upgrading**: `FileProviderError` is now `#[non_exhaustive]`, and nine errors join it (below). A
  `match` that names every error and has no `_` arm no longer compiles: add the arm. From here on, a new error does
  not break such a `match` again.
- Images: a provider carries an image stack — `scale()`, `cover()`, `pad()`, `crop()`, `rotate()`, `flip()`,
  `grayscale()`, `blur()`, `watermark()`, `quality()`, `format()` — applied to the images it reads and writes, bytes
  and streams. Each method gives a clone; the provider it is called on is left as it was.
- Image driver: `ImageManagerFactory` and `ImageDriver`, with the feature `image`, a default one — JPEG, PNG, GIF
  (animated ones included) and WebP read and written in Rust alone, rendered as the GD driver of Intervention Image 3
  renders them. The driver is told by the environment variable `FILESYSTEM_IMAGE_DRIVER` (`image` by default) or by
  `FileProvider::set_image_driver()`. A WebP is always written without loss; `bmp`, `avif`, `tiff` and `tif` are not
  written.
- Derived files: `CacheFile` and `CacheFileOptions` — the URL of a file derived from a stored one, written once in a
  cache folder under the name the PHP gives it; `thumbnail()`, the preview of any file, with the 31 file type icons of
  the PHP; `svg()` and `svg_file()`, the content of an SVG to put inline in a page, attributes set on its root as
  libxml writes them, and its URL.
- Errors: `InvalidArgumentException`, `DecoderException`, `GeometryException`, `DivisionByZeroError`, `ValueError`,
  `TypeError`, `NotSupportedException`, `EncoderException` and `DOMException` join `FileProviderError`, with the
  `RuntimeException` of a `CacheFile` told no folder or no URL.
- New dependencies: `blackcube-php-compat`, `md-5`, `sha1`, `xmlparser`, and `image` with the feature `image`.
- Tested against what the PHP measured in `tests/support`: 583 chains of image calls, the ten EXIF orientations, 129
  chains of `CacheFile` calls, 60 SVG with their options and the names of attributes libxml takes.

## [1.0.1] - 2026-12-23

- docs.rs builds the documentation with every feature: `S3Filesystem` and `S3FilesystemOptions` are documented there.

## [1.0.0] - 2026-12-23

Initial release.

- Filesystem: the trait `Filesystem`, the eighteen operations a filesystem answers, asynchronous (tokio) — existence,
  reading and writing as bytes or as a stream, deleting, directories, move and copy, MIME type, size, date,
  visibility, listing; `FileConfig`, `Visibility`, `ListEntry`, `FileStream`.
- Local disk: `LocalFilesystem`, under a root folder — a file written under an exclusive lock, public `0644` or
  private `0600`, a directory public `0755` or private `0700`, a symbolic link refused by a listing; the MIME type of
  a file told by its content, then by its extension.
- S3: `S3Filesystem`, under a prefix of a bucket of an S3 or of an S3-compatible store (MinIO), with the feature `s3`
  — built from a key and a secret (`S3FilesystemOptions`) or from a client of the application; a directory as a
  placeholder, a visibility as an ACL, the MIME type of a file set when it is written, a stream beyond 16 MiB
  uploaded in parts.
- Provider: `FileProvider`, the filesystems under their aliases (`@blfs`, `@bltmp`…), the path of an operation routed
  by its alias, a move or a copy from one filesystem to another through a stream; `FileProviderOptions`,
  `FilesystemConfig`.
- Paths: `normalize_path()`, the path as a filesystem takes it — a traversal out of the root and a control or
  unassigned character are refused.
- Errors: `FileProviderError`, under the names and with the messages of the PHP.
- Tested on a real folder and, with `FILESYSTEM_TYPE=s3`, on a real bucket, against the Cests of
  `blackcube/fileprovider` and what its `FlysystemLocal` and its `FlysystemAwsS3` measured in `tests/support`.
