# fileprovider — Integration

## Split

- Crate: `FileProvider`, `CacheFile`, the filesystems, the image driver. No configuration file, no container, no
  global state; one environment variable read, `FILESYSTEM_IMAGE_DRIVER`.
- Caller: builds one `FileProvider` and one `CacheFile` from its own configuration and keeps them (both are `Clone`:
  in the state of its routes, or wherever it keeps what it shares); runs on a tokio runtime; serves `cache_path` under
  `cache_url` with its web server; keeps the feature `image` when images are to be processed.

## Installation

```toml
[dependencies]
blackcube-fileprovider = { version = "1.2", features = ["s3"] }
```

- `image` is a default feature (`Cargo.toml:20-26`). Without it (`default-features = false`) the file operations work
  and an image is served as it is stored.
- The S3 filesystem and its client (`aws-sdk-s3`) come with the feature `s3`. The local filesystem, the MIME
  detection (`infer`) and the XML tokens (`xmlparser`) come with the crate.

## What the application provides

```rust
let provider = FileProvider::new(FileProviderOptions {
    filesystems: vec![
        (
            "@blfs".to_string(),
            FilesystemConfig::S3(S3FilesystemOptions {
                bucket: "site".to_string(),
                key: Some(key),
                secret: Some(secret),
                region: Some("eu-west-3".to_string()),
                endpoint: Some(endpoint),
                prefix: String::new(),
                path_style_endpoint: true,
            }),
        ),
        ("@bltmp".to_string(), FilesystemConfig::Local { path: "/srv/app/tmp".to_string() }),
    ],
    ..FileProviderOptions::default()
})?;
let cache_file = CacheFile::new(CacheFileOptions {
    file_provider: provider.clone(),
    cache_path: Some("/srv/app/public/cache".to_string()),
    cache_url: Some("/cache".to_string()),
});
```

| Element | Note |
|---|---|
| the default alias `@blfs` | must be registered, or named by `default_alias`: every path without a known alias goes to it |
| the temporary alias `@bltmp` | where uploads land; named by `temp_alias` otherwise |
| `cache_path` | a local folder the process can write and the web server serves; created on demand, mode `0775`, the umask applied |
| `cache_url` | the URL prefix of that folder; a trailing `/` is dropped |
| credentials | read by the application from its environment and passed in the options; the crate reads them from no environment variable |
| a tokio runtime | every operation is awaited on it; the image processing runs on its blocking threads |

`cache_file.from()` takes a path with its alias (`@blfs/…`): a path kept that way is given as it is.

## Build

| Command (`.gitlab-ci.yml:26-28`) | Does |
|---|---|
| `cargo fmt --check` | the format: 120 columns (`rustfmt.toml`) |
| `cargo clippy --all-features --all-targets -- -D warnings` | the lints, every feature on |
| `cargo test --all-features` | the tests, see below |
| `cargo publish` | by hand; the crate ships `src/**` — the 31 icons of `src/resources/filetypes/` with it —, `tests/*.rs`, `tests/support/**`, `tests/data/**`, `docs/**`, `llm-doc/**`, `README.md`, `CHANGELOG.md`, `LICENSE.md` (`Cargo.toml:14`) |

## Tests

- Real local filesystems in a folder of the test (`FILESYSTEM_LOCAL_PATH`, the temporary folder of the build
  otherwise), real images, no mock. 19 test files: the Cests of the PHP package case for case under their names, the
  examples of the README, and what was measured on the PHP (`tests/support/php-*.json`, 8 files), played again.
- The cases that process an image are compiled with the feature `image` alone (`cfg(feature = "image")`);
  `tests/image_without_driver.rs` is compiled without it alone.
- The S3 cases need the feature `s3`, `FILESYSTEM_TYPE=s3` and a storage described by `FILESYSTEM_S3_BUCKET`,
  `FILESYSTEM_S3_KEY`, `FILESYSTEM_S3_SECRET`, `FILESYSTEM_S3_REGION`, `FILESYSTEM_S3_ENDPOINT`,
  `FILESYSTEM_S3_PATH_STYLE` (`.env`, see `.env.example`); with `FILESYSTEM_TYPE=local`, the default, they are left
  aside (`tests/support/mod.rs:44-52`).
- `tests/data/`: `test-image.jpg` (200 × 150), two SVG files.

## Differences of form with the PHP package

| PHP | Here |
|---|---|
| synchronous; `(string) $cacheFile` | futures; `cache_file.get_url().await` |
| `CacheFile::from()` static, instance found through `Injector` | `cache_file.from()` on the instance the application built |
| filesystems declared in the `params` of the config-plugin | the `filesystems` of `FileProviderOptions` |
| `move()`, `copy()` | `move_file()`, `copy_file()` |
| default arguments | every argument told: `FileConfig::default()`, `get_aliases(true)`, `svg(&[], true)` |
| local, S3, FTP, SFTP | local, S3 |
| `gd`, `imagick`, `vips` through intervention/image | `image` |
| `$imageDriver` of the constructor | `FILESYSTEM_IMAGE_DRIVER`, `set_image_driver()` |
| `UnknownFilesystemException`, `InvalidConfigurationException` | `FileProviderError::UnknownFilesystem`, `FileProviderError::InvalidConfiguration` |
| `RuntimeException` when the cache is not configured | `FileProviderError::Runtime` |
| BMP, AVIF and TIFF processed | a BMP, AVIF or TIFF source is returned untouched; `format("bmp" \| "avif" \| "tiff" \| "tif")` is an error |
| a WebP written at the quality asked | a WebP always written without loss |
| the folder `CacheFile::FILETYPE_ICONS_PATH` | `CacheFile::filetype_icon(extension)`, the icons in the build |
| a visibility as a string | `Visibility` |
