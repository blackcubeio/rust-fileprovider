//! What the tests share: the filesystems of a test, under a folder of its own — `tests/Support/FlysystemHelper.php`
//! of `blackcube/fileprovider` —, and the measurement taken on the PHP 8.2 with League Flysystem 3.36
//! (`php-flysystem-local.json`): what `FlysystemLocal` answers on the edges, 82 cases, 42 paths to normalize, 65
//! files to type. A measurement: never edited to make a test pass. No mock: the files are written on the disk.

#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use blackcube_fileprovider::{FileProvider, FileProviderOptions, Filesystem, LocalFilesystem};
use serde_json::Value;

static TEST_COUNT: AtomicU64 = AtomicU64::new(0);

/// The folder of one test, removed with everything in it when the test ends.
pub struct TestFiles {
    base_path: String,
}

/// The folder of a test: under `FILESYSTEM_LOCAL_PATH` of `.env` when it is set, under the temporary folder of the
/// build otherwise, with an id of its own — `FlysystemHelper::getTestId()`.
pub fn test_files() -> TestFiles {
    let _ = dotenvy::dotenv();
    let local_path = std::env::var("FILESYSTEM_LOCAL_PATH").unwrap_or_else(|_| env!("CARGO_TARGET_TMPDIR").to_string());
    let test_id = format!(
        "test-{}-{}",
        std::process::id(),
        TEST_COUNT.fetch_add(1, Ordering::SeqCst)
    );

    TestFiles {
        base_path: format!("{local_path}/{test_id}"),
    }
}

impl TestFiles {
    /// The folder of the test, the one under it when `sub_path` is given.
    pub fn path(&self, sub_path: Option<&str>) -> String {
        match sub_path {
            Some(sub_path) => format!("{}/{sub_path}", self.base_path),
            None => self.base_path.clone(),
        }
    }

    /// `FlysystemHelper::createLocalFilesystem()`.
    pub fn create_local_filesystem(&self, sub_path: Option<&str>) -> LocalFilesystem {
        LocalFilesystem::new(&self.path(sub_path)).expect("the folder of the test is created")
    }

    /// `FlysystemHelper::createFilesystem()`.
    pub fn create_filesystem(&self, sub_path: Option<&str>) -> Arc<dyn Filesystem> {
        Arc::new(self.create_local_filesystem(sub_path))
    }

    /// The provider of the Cests: `@bltmp` on the folder `tmp`, `@blfs` on the folder `storage`.
    pub fn create_provider(&self) -> FileProvider {
        let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

        provider.add_filesystem("@bltmp", self.create_filesystem(Some("tmp")));
        provider.add_filesystem("@blfs", self.create_filesystem(Some("storage")));

        provider
    }
}

impl Drop for TestFiles {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base_path);
    }
}

/// The measurement taken on the PHP.
pub fn measurement() -> Value {
    serde_json::from_str(include_str!("php-flysystem-local.json")).expect("the measurement is a JSON")
}

/// A content the measurement writes in hexadecimal.
pub fn hex(written: &str) -> Vec<u8> {
    (0..written.len())
        .step_by(2)
        .map(|position| u8::from_str_radix(&written[position..position + 2], 16).expect("two hexadecimal digits"))
        .collect()
}

/// The image of the tests of the PHP, 200x150.
pub fn test_image() -> Vec<u8> {
    include_bytes!("../data/test-image.jpg").to_vec()
}
