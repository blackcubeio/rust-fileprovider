# Installation

```toml
[dependencies]
blackcube-fileprovider = "1.2"
```

Image processing comes with the feature `image`, on by default. The S3 filesystem comes with the feature `s3`:

```toml
[dependencies]
blackcube-fileprovider = { version = "1.2", features = ["s3"] }
```

## Configure FileProvider

```rust
use blackcube_fileprovider::{FileProvider, FileProviderOptions, FilesystemConfig, S3FilesystemOptions};

let provider = FileProvider::new(FileProviderOptions {
    filesystems: vec![
        ("@bltmp".to_string(), FilesystemConfig::Local { path: "/path/to/tmp".to_string() }),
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
    ],
    ..FileProviderOptions::default()
})?;
```

The crate reads one environment variable, `FILESYSTEM_IMAGE_DRIVER`, the name of the image driver. The credentials
are read by the application and passed in the options.

## Use it

```rust
use blackcube_fileprovider::{FileConfig, Filesystem};

// Write to temporary storage
provider.write("@bltmp/upload.jpg", &content, FileConfig::default()).await?;

// Move to permanent storage (cross-filesystem)
provider.move_file("@bltmp/upload.jpg", "@blfs/images/photo.jpg", FileConfig::default()).await?;

// Read with image processing
let thumbnail = provider.cover(200, 200).read("@blfs/images/photo.jpg").await?;
```

The file operations are the methods of the trait `Filesystem`: it has to be in scope.

## Configure CacheFile

CacheFile requires a cache directory (writable, served by the web server) and its public URL:

```rust
use blackcube_fileprovider::{CacheFile, CacheFileOptions};

let cache_file = CacheFile::new(CacheFileOptions {
    file_provider: provider.clone(),
    cache_path: Some("/var/www/public/assets".to_string()),
    cache_url: Some("/assets".to_string()),
});
```

The provider and the cache file are built once and kept by the application. Both are `Clone`: a clone of a provider
shares its filesystems.
