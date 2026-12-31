# fileprovider — Image processing

Files: `src/file_provider.rs:188-268` (the fluent methods), `src/image_processor.rs` (the chain),
`src/image_driver.rs` (the processing, on the crate `image`).

## The methods

Each returns a clone of the provider with one more operation; the original is unchanged.

| Method | Effect |
|---|---|
| `scale(width: Option<u32>, height: Option<u32>)` | fit in the box, proportions kept; one side alone is enough |
| `cover(width: u32, height: u32)` | fill the box, the overflow cut around the centre |
| `pad(width: u32, height: u32, background: &str)` | fit in the box and fill the rest; `background`: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`, `transparent`, an HTML name (`src/image_color.rs:41-59`) |
| `crop(width: u32, height: u32, x: Option<i64>, y: Option<i64>)` | without `x`, a cover; with `x` and `y`, the zone at `(x, y)` |
| `rotate(angle: f64)` | counter-clockwise, in degrees |
| `flip(direction: &str)` | `horizontal` mirrors left and right; any other value mirrors top and bottom |
| `grayscale()` | |
| `blur(amount: i64)` | the gaussian filter, `amount` times |
| `watermark(image: &str, position: &str, padding: i64)` | `image`: the path of a **local** file. Positions: `top-left`, `top`, `top-right`, `left`, `center`, `right`, `bottom-left`, `bottom`, `bottom-right` and the synonyms of the PHP library (`src/image_geometry.rs:46-68`); an unknown name anchors top left |
| `quality(quality: i64)` | 90 when never called; read by the JPEG encoder (`-1` to `100`), ignored by PNG and GIF, a WebP is written without loss whatever it is; the first call wins |
| `format(format: &str)` | `jpg`, `png`, `gif`, `webp`; the format of the source when never called; the first call wins |

```rust
let thumbnail = provider.cover(200, 200).read("@blfs/images/photo.jpg").await?;

provider
    .scale(Some(1600), None)
    .quality(85)
    .format("webp")
    .write("@blfs/images/photo.webp", &upload, FileConfig::default())
    .await?;
```

## When the chain applies

- Only in `read()`, `read_stream()`, `write()`, `write_stream()` of the clone that carries it, and only when an
  operation, a quality or a format is stacked (`has_processing()`, `src/image_processor.rs:64-66`).
- Only on `image/jpeg`, `image/png`, `image/gif`, `image/webp` (`ImageDriver::supports()`,
  `src/image_manager_factory.rs:26-30`). SVG, BMP, AVIF, TIFF, PDF, text: returned untouched (measured on the build,
  2026-12-31: `provider.scale(Some(10), None).read("@blfs/doc.txt")` gives the text).
- Only when the build holds the feature `image`. Without it the content is returned untouched and nothing tells it;
  `provider.get_image_driver()` answers: `None` then.

MIME type the decision is taken on:

| Entry point | Told by |
|---|---|
| `read()`, `read_stream()` | `mime_type()` of the filesystem that holds the file (`src/file_provider.rs:340-378`): on a local one the first bytes of the stored file, its extension otherwise; on an S3 the type set when the file was written. When a chain is stacked and the type cannot be told, the read is the error `UnableToRetrieveMetadata` (measured on a text file without extension) |
| `write()` | the first bytes of the content, the extension of the path otherwise (`src/file_provider.rs:382-396`) |
| `write_stream()` | **the extension of the path alone** (`src/file_provider.rs:400-427`): name the destination with the extension of what the stream holds |

A stream that is processed is read whole in memory, processed, and served again as a stream. The processing runs on a
blocking thread of tokio (`src/file_provider.rs:281-293`).

## Output

Measured on the build, 2026-12-31, on a 200 × 150 JPEG:

| Call | Result |
|---|---|
| `scale(Some(100), None).read(…)` | JPEG 100 × 75 |
| `cover(100, 100).read(…)` | JPEG 100 × 100 |
| `scale(Some(100), None).format("webp").format("png").read(…)` | WebP 100 × 75 — the first `format()` wins |
| `format("bmp").read(…)` | `NotSupportedException: Unsupported output format: bmp` (same for `avif`, `tiff`, `tif`) |
| `scale(Some(0), None).read(…)` | `GeometryException: The width you specify must be greater than or equal to 1.` — the name and the message of the PHP |
| `cover(0, 50).read(…)` | `DivisionByZeroError: Division by zero` |
| `quality(150).read(…)` | `ValueError: imagejpeg(): Argument #3 ($quality) must be at between -1 and 100` |
| `crop(50, 50, Some(10), None).read(…)` | `TypeError: Intervention\Image\Image::crop(): Argument #4 ($offset_y) must be of type int, null given` |
| `pad(300, 300, "hsl(0, 100%, 50%)").read(…)`, `watermark("/nonexistent/logo.png", "bottom-right", 10).read(…)` | `DecoderException: Unable to decode input` |

- A format name the driver does not know encodes a JPEG (`src/image_driver.rs:72-82`).
- An animated GIF keeps every frame when the output is a GIF, its first frame otherwise
  (`src/image_driver.rs:629-744`); every operation applies to each frame, `rotate()` included.
- A JPEG is turned the way its EXIF orientation tells before the chain runs (`src/image_driver.rs:366-388`).
- A WebP is always written without loss, whatever the quality (`src/image_driver.rs:681-701`).
- **`format()` changes the bytes, not the name**: `write("@blfs/a.jpg", …)` after `format("webp")` stores a WebP under
  `a.jpg`. Name the destination accordingly.

## `ImageManagerFactory` alone

`ImageManagerFactory::create(driver: Option<&str>) -> Result<Option<ImageDriver>, FileProviderError>`
(`src/image_manager_factory.rs:46-57`): the driver a name tells; without a name, the one the environment variable
`FILESYSTEM_IMAGE_DRIVER` tells, `image` when it is not set or empty. `ImageDriver::Image.name()`;
`ImageDriver::Image.supports(mime_type)`. The provider calls `create(None)` when it is built
(`src/file_provider.rs:82-102`) and `create(driver)` in `set_image_driver(driver)`; `get_image_driver()` gives what
it holds.

| Call (measured) | Result |
|---|---|
| `create(None)`, `create(Some("image"))` | `Some(ImageDriver::Image)` |
| `create(Some("vips"))` | `InvalidArgumentException: Driver "vips" is not available` |
| `create(Some("gd"))` | `InvalidArgumentException: Unknown driver: gd` |

In a build without the feature `image`, `create(None)` gives `None` and a name is the error
`Driver "image" is not available` (`src/image_manager_factory.rs:60-70`). The chain itself is private: a content is
processed through `read()` or `write()` of a provider, not on its own.

## Rendering against PHP

The rendering aimed at is the one of the PHP `gd` driver: the functions of libgd are carried in `src/gd_image.rs`,
the modifiers, the decoders and the encoders of the PHP library in `src/image_driver.rs`. Where it leaves the PHP
(`src/image_driver.rs:8-10`, `src/image_color.rs:1-4`): a WebP is always written without loss; `bmp`, `avif`, `tiff`
and `tif` are not written; a GIF takes the palette of the crate `image`, which also composes the images of an
animated GIF; a colour written `cmyk()`, `hsv()` or `hsl()` is not read.
