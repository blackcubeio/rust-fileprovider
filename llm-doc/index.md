# blackcube-fileprovider — LLM index

**Role:** one entry point for several filesystems keyed by alias prefixes (`@blfs/…`, `@bltmp/…`): every operation is
routed to the filesystem the prefix names; moves and copies work across filesystems; a fluent, immutable
image-processing chain runs inside `read()` / `write()`; `CacheFile` writes a processed file (or reads an SVG to
inline) in a web-served cache folder, under the name PHP gives for the same calls. No web framework; asynchronous, on
tokio.

## Crate card

| | |
|---|---|
| Crate | `blackcube-fileprovider`, edition 2024 (`Cargo.toml:2-4`) |
| Entry | the root of the crate only; 17 public items, 19 with the feature `s3` (`src/lib.rs:50-58`) |
| Provider | `FileProvider`, `FileProviderOptions`, `FilesystemConfig` |
| Filesystems | trait `Filesystem`; `LocalFilesystem`; `S3Filesystem` and `S3FilesystemOptions` with the feature `s3` |
| Cache | `CacheFile`, `CacheFileOptions` |
| Images | `ImageManagerFactory`, `ImageDriver` |
| Enums | `Visibility` (`Public`, `Private`), `EntryType` (`File`, `Directory`), `ImageDriver` (`Image`), `FilesystemConfig` (`Local`, `S3`); constants `FileProvider::ALIAS_FS = "@blfs"`, `FileProvider::ALIAS_TMP = "@bltmp"` |
| Types | `FileProviderOptions`, `FilesystemConfig`, `S3FilesystemOptions`, `CacheFileOptions`, `FileConfig`, `ListEntry`, `FileStream`, `FilesystemFuture`; function `normalize_path` |
| Errors | `FileProviderError`, one `#[non_exhaustive]` enum of 28 variants (`src/error.rs:12-75`); `name()` gives the name of the PHP exception, `message()` its message |
| Features | `image` (default): the image driver, on the crate `image`; `s3`: the S3 filesystem, on `aws-sdk-s3` (`Cargo.toml:20-26`) |
| Requires | `tokio` 1 (`fs`, `io-util`, `rt`), `infer` 0.22, `md-5` 0.11, `sha1` 0.11, `xmlparser` 0.13, `blackcube-php-compat` 1.1; optional `image` 0.25 and `aws-sdk-s3` 1 (`Cargo.toml:28-40`) |
| PHP counterpart | `blackcube/fileprovider` |
| Node counterpart | `@blackcube/fileprovider` |
| License | BSD-3-Clause |

## Rules

- A path is `<alias>/<relative>`. An unknown prefix is not an error: the whole string becomes a relative path on the
  default alias (`extract_paths()`, `src/file_provider.rs:150-162`). `can_handle()` is the only way to test a prefix.
- Every operation is a future, awaited on a tokio runtime, that gives a `Result<_, FileProviderError>`. The operations
  are the methods of the trait `Filesystem`: `use blackcube_fileprovider::Filesystem;` to call them.
- No argument has a default: where the PHP defaults one, it is told (`FileConfig::default()`,
  `list_contents(path, false)`, `get_aliases(true)`, `scale(Some(300), None)`, `svg(&[], true)`).
- Processing is never in place: each image method returns a clone, the chain runs only inside `read()`,
  `read_stream()`, `write()`, `write_stream()` of that clone, and only on JPEG, PNG, GIF and WebP contents. Anything
  else passes through untouched; without the feature `image` nothing is processed, without a word.
- `quality()` and `format()` keep the first value set (`get_or_insert`, `src/file_provider.rs:242-258`); the
  operations stack in call order.
- `move_file()` / `copy_file()` between two filesystems are a read stream and a write (plus a delete of the source for
  a move): not atomic (`src/file_provider.rs:454-493`).
- `CacheFile` is built once by the application with its `FileProvider`, `cache_path` and `cache_url`; without the last
  two `get_url()` / `svg()` give the error `RuntimeException`. A missing source file gives `""`, never an error.
- The cache is never invalidated by the crate: a cached name depends on the relative path and on the calls, not on
  the content of the file.

## Parts

| File | Content | Read when |
|---|---|---|
| `provider.md` | Options and filesystems, registry, routing and its errors, the file operations and what each one adds, what the local and the S3 filesystems answer. | before reading or writing a file |
| `image.md` | The image methods, when the chain applies, MIME detection per entry point, output format and quality, errors. | before processing an image |
| `cachefile.md` | `from()`, tokens and cached name, `get_url()` outcomes, `thumbnail()` and the file type icons, `svg()` / `svg_file()`, cache lifetime. | before writing a template |
| `integration.md` | Installation, the features, what the application provides, build, tests, differences with the PHP package. | before plugging the crate in |
| `extension.md` | Another backend, a fluent method of the application, what does not extend. | before extending |
