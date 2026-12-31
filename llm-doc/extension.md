# fileprovider — Extension

## Extension points

| Where | Member | Use |
|---|---|---|
| `FileProvider` | `add_filesystem(alias, filesystem: Arc<dyn Filesystem>)` | another backend: any type that implements the trait `Filesystem` (`src/filesystem.rs:120-183`), built with the options the application wants |
| | `S3Filesystem::from_client(client, bucket, prefix)`, with the feature `s3` | an S3 reached with a client of `aws-sdk-s3` the application configured: its credentials, its region, its endpoint |
| | `set_image_driver(Some(name))` | the image driver named in the code |
| | a trait of the application, implemented for `FileProvider` | a fluent method of the application: return a clone |
| `CacheFile` | a trait of the application, implemented for `CacheFile` | the same fluent method on a derived file |
| | `CacheFile::filetype_icon(extension)` | the content of a file type icon, for a route of the application that answers it |

`FileProvider` and `CacheFile` are structs: there is no method to override. What is private is listed under "Not
extensible".

## Another backend

```rust
use std::sync::Arc;

use blackcube_fileprovider::LocalFilesystem;

provider.add_filesystem("@archive", Arc::new(LocalFilesystem::new("/srv/app/archive")?));
provider.copy_file("@blfs/contents/12/photo.jpg", "@archive/2026/photo.jpg", FileConfig::default()).await?;
```

Everything the provider does goes through the trait `Filesystem`: once registered, the alias has every operation,
moves and copies with the other filesystems included. A backend of the application writes its seventeen required
methods — `has()` has a body —, each one returning a `FilesystemFuture`: `Box::pin(async move { … })`, as
`LocalFilesystem` does (`src/local_filesystem.rs:288-594`). The type is `Send + Sync`.

## A fluent method

```rust
use blackcube_fileprovider::{CacheFile, FileProvider};

trait SiteImages {
    fn card(&self) -> Self;
}

impl SiteImages for FileProvider {
    fn card(&self) -> FileProvider {
        self.cover(600, 400).quality(80).format("webp")
    }
}

impl SiteImages for CacheFile {
    fn card(&self) -> CacheFile {
        self.cover(600, 400).quality(80).format("webp")
    }
}
```

`CacheFile` holds the provider it was given and stacks on it by its own image methods only
(`src/cache_file.rs:102-178`): a method added to `FileProvider` is not reachable through `CacheFile` unless the trait
is implemented for `CacheFile` too.

## Not extensible

| Element | Reason |
|---|---|
| the kinds of `FilesystemConfig` | an enum, matched when the provider is built (`src/file_provider.rs:91-99`): another kind goes through `add_filesystem()` |
| the routing | `extract_paths()` and the private `find_path_filesystem()` (`src/file_provider.rs:150-162`, `src/file_provider.rs:302-310`) |
| what a move between two filesystems carries | written in `move_file()` and `copy_file()` of the provider (`src/file_provider.rs:454-493`) |
| the image driver | `ImageDriver` has one value, `Image`, and `ImageManagerFactory` takes no other name (`src/image_manager_factory.rs:60-70`) |
| the set of operations | `Processor` is a private enum, applied in a private function (`src/image_processor.rs:16-51`, `src/image_driver.rs:86-134`): no new operation without changing the crate |
| the processed MIME types and the refused formats | `ImageDriver::supports()` (`src/image_manager_factory.rs:26-30`) and the `match` of `render()` (`src/image_driver.rs:72-82`) |
| when and on what the image chain runs | private methods of the provider (`src/file_provider.rs:281-299`) |
| `CacheFile` state and cached name | its fields and `cache_file()`, `read_data()`, `read_thumbnail_data()`, `is_icon_thumbnail()`, `build_cache_filename()` are private (`src/cache_file.rs:303-399`): the URLs stay the PHP ones |
| the file type icons | held in the build by `include_bytes!` (`src/filetype_icons.rs:7-39`) |
| cache invalidation | none in the crate |
| the SVG serializer | a private module (`src/svg_serializer.rs`) |
