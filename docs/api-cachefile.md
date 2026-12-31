# API — CacheFile

Fluent file/image helper with filesystem caching and deterministic filename generation. Wraps `FileProvider` to
produce cached URLs for templates and inline SVG content.

## Constructor

```rust
use blackcube_fileprovider::{CacheFile, CacheFileOptions};

let cache_file = CacheFile::new(CacheFileOptions {
    file_provider: provider.clone(),
    cache_path: Some("/var/www/public/assets".to_string()),   // local cache directory
    cache_url: Some("/assets".to_string()),                   // public URL base
});
```

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `file_provider` | `FileProvider` | — | FileProvider instance (required) |
| `cache_path` | `Option<String>` | — | Cache directory, absolute; `None` when there is none |
| `cache_url` | `Option<String>` | — | Cache URL; `None` when there is none |

The three fields are told: `CacheFileOptions` has no default. The error `RuntimeException` if `cache_path` or
`cache_url` is `None` when generating output.

## from

Returns a new `CacheFile` configured for the given path. The instance the application built is never changed.

```rust
let file = cache_file.from("@blfs/images/photo.jpg");
```

## Generating URLs (get_url)

`get_url()` gives the cached URL. The cache filename is deterministic: `{filename}-{hash}.{ext}` where hash =
`sha1(relativePath + opsHash)`, its first 6 characters — the name the PHP gives for the same calls.

```rust
// Simple URL (no processing)
let url = cache_file.from("@blfs/images/photo.jpg").get_url().await?;

// With image processing
let scaled = cache_file.from("@blfs/images/photo.jpg").scale(Some(1600), None).get_url().await?;
// "/assets/images/photo-8f75f0.jpg", in PHP and here
```

Returns an empty string if the path is empty or the file does not exist.

```rust
let missing = cache_file.from("@blfs/missing.jpg").get_url().await?;
// ""
```

## Image processing (fluent)

Same pipeline as `FileProvider`. Each call returns a new `CacheFile` instance. The processing is applied when the
cached file is generated.

### scale

Scale proportionally, to a width, to a height, or inside both.

```rust
let url = cache_file.from("@blfs/photo.jpg").scale(Some(1024), None).get_url().await?;

let by_height = cache_file.from("@blfs/photo.jpg").scale(None, Some(600)).get_url().await?;
```

### cover

Fill area and crop overflow.

```rust
let url = cache_file.from("@blfs/photo.jpg").cover(800, 600).get_url().await?;
```

### pad

Contain in area with background color.

```rust
let url = cache_file.from("@blfs/photo.jpg").pad(1920, 1080, "#ffffff").get_url().await?;
```

### crop

Crop to dimensions at a specific position. Without a position, the image is scaled to fill the area first, exactly
like `cover()` — it is not a cut out of the original.

```rust
let centred = cache_file.from("@blfs/photo.jpg").crop(200, 200, None, None).get_url().await?;

let cropped = cache_file.from("@blfs/photo.jpg").crop(200, 200, Some(50), Some(100)).get_url().await?;
```

### rotate

Rotate counterclockwise by angle in degrees.

```rust
let url = cache_file.from("@blfs/photo.jpg").rotate(90.0).get_url().await?;
```

### flip

Mirror horizontally or vertically.

```rust
let url = cache_file.from("@blfs/photo.jpg").flip("horizontal").get_url().await?;
```

### grayscale

Convert to grayscale.

```rust
let url = cache_file.from("@blfs/photo.jpg").grayscale().get_url().await?;
```

### blur

Apply gaussian blur.

```rust
let url = cache_file.from("@blfs/photo.jpg").blur(10).get_url().await?;
```

### watermark

Add watermark image.

```rust
let url = cache_file.from("@blfs/photo.jpg")
    .watermark("/path/to/logo.png", "bottom-right", 10)
    .get_url()
    .await?;
```

### quality

Set output quality, `0` to `100` for a JPEG.

```rust
let url = cache_file.from("@blfs/photo.jpg").quality(75).get_url().await?;
```

### format

Convert format (`jpg`, `png`, `gif`, `webp`). The cached file keeps the extension of the source.

```rust
let url = cache_file.from("@blfs/photo.jpg").format("webp").get_url().await?;
```

### webp / png / jpg

Shortcuts for `format()`.

```rust
let webp = cache_file.from("@blfs/photo.jpg").webp().get_url().await?;
let png = cache_file.from("@blfs/photo.jpg").png().get_url().await?;
let jpg = cache_file.from("@blfs/photo.jpg").jpg().get_url().await?;
```

### Chaining

```rust
let url = cache_file.from("@blfs/photo.jpg")
    .cover(800, 600)
    .grayscale()
    .quality(85)
    .webp()
    .get_url()
    .await?;
```

## thumbnail

Generate a thumbnail preview. Behavior depends on file type:

- **Image** (png, jpg, jpeg, gif, webp, avif): resized using `cover()` to the given dimensions; an AVIF is cached as
  it is stored, the image driver does not read it
- **SVG**: cached as-is (scales via CSS)
- **Other**: returns the filetype icon of the extension, a PNG the crate holds in its build, the one of `file` when
  the extension has none

Passing a single dimension makes the thumbnail square.

```rust
let url = cache_file.from("@blfs/photo.jpg").thumbnail(Some(200), Some(200)).get_url().await?;

let square = cache_file.from("@blfs/photo.jpg").thumbnail(Some(200), None).get_url().await?;

let icon = cache_file.from("@blfs/icon.svg").thumbnail(Some(200), Some(200)).get_url().await?;

let pdf = cache_file.from("@blfs/document.pdf").thumbnail(Some(200), Some(200)).get_url().await?;
```

`CacheFile::filetype_icon("pdf")` gives the content of an icon itself, without a cache folder.

## SVG methods

### svg

Return SVG content. With `inline` at `true`, returns inline SVG content. With `inline` at `false`, returns the cached
URL instead.

The `options` set HTML attributes on the root `<svg>` tag, in their order. Options override existing attributes; other
attributes and child elements are preserved.

```rust
// Inline SVG
let svg_content = cache_file.from("@blfs/icons/check.svg").svg(&[], true).await?;

// Inline SVG with CSS classes
let with_classes = cache_file
    .from("@blfs/icons/check.svg")
    .svg(&[("class", "w-5 h-5 text-primary-700")], true)
    .await?;

// Inline SVG with multiple attributes
let with_attributes = cache_file
    .from("@blfs/icons/check.svg")
    .svg(&[("class", "icon"), ("aria-hidden", "true"), ("width", "24px"), ("height", "24px")], true)
    .await?;

// Cached URL (no inline)
let url = cache_file.from("@blfs/icons/check.svg").svg(&[], false).await?;
```

Returns an empty string if the path is empty or the file does not exist.

### svg_file

Shortcut for `svg(&[], false)`. Returns the cached SVG URL.

```rust
let url = cache_file.from("@blfs/icons/check.svg").svg_file().await?;
```

## Cache behavior

- Cache files are written to the `cache_path` directory, preserving the relative path structure from the filesystem
- Files given by `get_url()`: filename includes a 6-character SHA1 hash of `relativePath + opsHash` to differentiate
  processing variants
- SVG files (via `svg()`/`svg_file()`): filename is the original relative path (no hash, no transformation)
- Cache is checked before processing: if the cached file already exists on disk, it is served directly
- Cache is not invalidated automatically — delete cached files manually or via deployment
