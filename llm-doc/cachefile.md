# fileprovider — `CacheFile`

File: `src/cache_file.rs`. Values marked "measured" were read on the build on 2026-12-31, with the default features.

## Construction

```rust
let cache_file = CacheFile::new(CacheFileOptions {
    file_provider: provider.clone(),
    cache_path: Some("/srv/app/public/cache".to_string()),
    cache_url: Some("/cache".to_string()),
});
```

`CacheFileOptions` (`src/cache_file.rs:38-45`): `file_provider` (required), `cache_path` (`Option<String>`, absolute
folder, served by the web server), `cache_url` (`Option<String>`, its public URL). One instance for the application;
`from(path)` and every image method return a clone, so the configured instance is never changed.

## Methods

| Method | Does |
|---|---|
| `from(path: &str)` | a clone for a stored file, nothing stacked |
| `scale`, `cover`, `pad`, `crop`, `rotate`, `flip`, `grayscale`, `blur`, `watermark`, `quality`, `format` | same signatures as `FileProvider` (`image.md`); each adds its token to the name |
| `webp()`, `png()`, `jpg()` | `format("webp")`… |
| `thumbnail(width: Option<u32>, height: Option<u32>)` | a preview; a single dimension makes it square |
| `get_url().await` | `Result<String, FileProviderError>`: the URL of the derived file, written in the cache folder when it is not there yet |
| `svg(options: &[(&str, &str)], inline: bool).await` | `Result<String, FileProviderError>`: the content of an SVG with the options as attributes of its root; `inline` at `false`: the URL of the cached file |
| `svg_file().await` | `svg(&[], false)` |
| `CacheFile::filetype_icon(extension: &str)` | `&'static [u8]`: the content of a file type icon, without a cache folder |

There is no string conversion: where PHP writes `(string) $cacheFile`, write `cache_file.get_url().await?`.

## Cached name

`<folder>/<name>-<hash>.<extension>` under `cache_path`, the hash being the first 6 characters of
`sha1(relativePath + tokens)` (`src/cache_file.rs:385-399`). Tokens, in call order (`src/cache_file.rs:102-210`):

| Call | Token |
|---|---|
| `scale(w, h)` | `\|scale-<w or 0>x<h or 0>` |
| `cover(w, h)` | `\|cover-<w>x<h>` |
| `pad(w, h, bg)` | `\|pad-<w>x<h>-<bg>` |
| `crop(w, h, None, None)`, `crop(w, h, Some(x), Some(y))` | `\|crop-<w>x<h>`, `\|crop-<w>x<h>-<x>,<y>` |
| `rotate(a)` | `\|rotate-<a as PHP writes a float>` |
| `flip(d)` | `\|flip-<d>` |
| `grayscale()` | `\|grayscale` |
| `blur(n)` | `\|blur-<n>` |
| `watermark(image, position, padding)` | `\|watermark-<md5 of the path image>-<position>-<padding>` |
| `quality(q)` | `\|quality-<q>` |
| `format(f)` | `\|format-<f>` |
| `thumbnail(w, h)` | `\|thumbnail-<w>x<h>` |

Measured:

| Call | URL |
|---|---|
| `from("@blfs/images/photo.jpg").scale(Some(1600), None).get_url()` | `/cache/images/photo-8f75f0.jpg` (`sha1('images/photo.jpg\|scale-1600x0')`) — the name PHP gives |
| `from("@blfs/contents/12/photo.jpg").get_url()` | `/cache/contents/12/photo-75bc92.jpg` — no call: the file as it is, still hashed |
| `from("@blfs/contents/12/photo.jpg").cover(100, 75).grayscale().webp().get_url()` | `/cache/contents/12/photo-8ed703.jpg` — **the extension stays the one of the source**; the file holds a WebP 100 × 75 |
| `from("@blfs/contents/12/photo.jpg").thumbnail(Some(200), None).get_url()` | `/cache/contents/12/photo-49426b.jpg` |
| `from("@blfs/docs/report.pdf").thumbnail(Some(200), Some(200)).get_url()` | `/cache/docs/report-2dde22.png` — the icon of the extension |
| `from("@blfs/icons/check.svg").svg_file()` | `/cache/icons/check.svg` — an SVG is cached under its relative path, no hash |

## Outcomes of `get_url()` and `svg()`

| Situation (measured) | Result |
|---|---|
| no `from()`, an empty path, a missing file | `""` |
| `cache_path` at `None` | `RuntimeException: cachePath is not configured.` |
| `cache_url` at `None` | `RuntimeException: cacheUrl is not configured.` |
| the cached file exists | its URL; the source is checked for existence, not read nor processed again |
| an image that cannot be processed | the error of the image chain (`image.md`): `scale(Some(0), None)` → `GeometryException` |

The source is looked for first: a missing file gives `""` even when `cache_path` or `cache_url` is `None`
(`src/cache_file.rs:245-263`, `src/cache_file.rs:303-342`).

## `thumbnail()` (`src/cache_file.rs:198-210`, `src/cache_file.rs:351-367`)

| Source extension | Cached file |
|---|---|
| `png`, `jpg`, `jpeg`, `gif`, `webp`, `avif` | the image covered to the dimensions; an AVIF as it is stored, the image driver does not read it |
| `svg` | the SVG as it is |
| anything else | the icon of the extension, `file` when the extension has no icon; the cached file is a `.png` |

The icons are held in the build, from `src/resources/filetypes/` (31 PNG, `src/filetype_icons.rs:7-39`);
`CacheFile::filetype_icon(extension)` gives the content of one, the extension in lower case and without a dot.

## `svg()`

```rust
cache_file.from("@blfs/icons/check.svg").svg(&[("class", "w-5 h-5"), ("aria-hidden", "true")], true).await?;
// <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" class="w-5 h-5" aria-hidden="true"><path d="M0 0"/></svg>
```

- The file is copied to the cache, read from there, and the options are set as attributes of the root `<svg>`
  (`src/svg_serializer.rs:389-404`); without options the content is returned as it is stored.
- With options the root alone comes back, written as libxml writes it for the PHP: an existing attribute is replaced
  where it stands, a new one goes last, a namespace already declared is left as it is
  (`src/svg_serializer.rs:82-93`).
- A malformed SVG, or one whose root is not `svg`, is returned untouched (measured: `<svg><path></svg>`, a space
  inside `/>`, a bare `&`).
- An option whose name is not a name of XML → `DOMException: Invalid Character Error`; an empty name →
  `ValueError: DOMElement::setAttribute(): Argument #1 ($qualifiedName) must not be empty`
  (`src/svg_serializer.rs:338-352`). On an SVG returned untouched the names are not looked at.

## Cache lifetime

Nothing deletes a cached file, and a source replaced under the same path keeps its cached derivatives: the name
depends on the path and the calls only. Replace a file under a new name, or empty the cache folder.
