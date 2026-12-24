//! What the tests share: the filesystems of a test, under a folder or a prefix of its own —
//! `tests/Support/FlysystemHelper.php` of `blackcube/fileprovider` —, and the measurements taken on the PHP 8.2 with
//! League Flysystem 3.36: what `FlysystemLocal` answers on the edges (`php-flysystem-local.json`: 82 cases, 42 paths
//! to normalize, 65 files to type) and what `FlysystemAwsS3` answers (`php-flysystem-aws-s3.json`: 100 cases, 45
//! files to type). A measurement: never edited to make a test pass. No mock: the files are written on the disk, the
//! objects in a bucket.
//!
//! `FILESYSTEM_TYPE` of `.env` is the one of the PHP: `local` (the default) or `s3`. It tells which filesystem
//! `create_filesystem()` builds, and the cases that need an S3 are played with `s3` alone.

#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use blackcube_fileprovider::{FileProvider, FileProviderOptions, Filesystem, LocalFilesystem};
#[cfg(feature = "s3")]
use blackcube_fileprovider::{S3Filesystem, S3FilesystemOptions};
use serde_json::Value;

static TEST_COUNT: AtomicU64 = AtomicU64::new(0);

/// The folder and the prefix of one test, emptied when the test ends.
pub struct TestFiles {
    test_id: String,
    base_path: String,
    is_s3_used: AtomicBool,
}

fn env(name: &str) -> Option<String> {
    let _ = dotenvy::dotenv();

    std::env::var(name).ok().filter(|value| value.is_empty() == false)
}

fn nanoseconds() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default()
}

/// `FlysystemHelper::getType()`.
pub fn filesystem_type() -> String {
    env("FILESYSTEM_TYPE").unwrap_or_else(|| "local".to_string())
}

/// `FlysystemHelper::isS3()`: the cases that need an S3 are played then, and then alone.
pub fn is_s3() -> bool {
    filesystem_type() == "s3"
}

/// The folder of a test: under `FILESYSTEM_LOCAL_PATH` of `.env` when it is set, under the temporary folder of the
/// build otherwise, with an id of its own — `FlysystemHelper::getTestId()` —, its prefix in the bucket.
pub fn test_files() -> TestFiles {
    let local_path = env("FILESYSTEM_LOCAL_PATH").unwrap_or_else(|| env!("CARGO_TARGET_TMPDIR").to_string());
    let test_id = format!(
        "test-{:x}-{}-{}",
        nanoseconds(),
        std::process::id(),
        TEST_COUNT.fetch_add(1, Ordering::SeqCst)
    );

    TestFiles {
        base_path: format!("{local_path}/{test_id}"),
        test_id,
        is_s3_used: AtomicBool::new(false),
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

    /// The prefix of the test in the bucket, the one under it when `sub_path` is given.
    pub fn prefix(&self, sub_path: Option<&str>) -> String {
        match sub_path {
            Some(sub_path) => format!("{}/{sub_path}", self.test_id),
            None => self.test_id.clone(),
        }
    }

    /// `FlysystemHelper::createLocalFilesystem()`.
    pub fn create_local_filesystem(&self, sub_path: Option<&str>) -> LocalFilesystem {
        LocalFilesystem::new(&self.path(sub_path)).expect("the folder of the test is created")
    }

    /// What an S3 filesystem of the test is built from; the prefix of the test is emptied when the test ends.
    #[cfg(feature = "s3")]
    pub fn s3_options(&self, sub_path: Option<&str>) -> S3FilesystemOptions {
        self.is_s3_used.store(true, Ordering::SeqCst);

        s3_options(&self.prefix(sub_path))
    }

    /// `FlysystemHelper::createS3Filesystem()`.
    #[cfg(feature = "s3")]
    pub fn create_s3_filesystem(&self, sub_path: Option<&str>) -> S3Filesystem {
        S3Filesystem::new(self.s3_options(sub_path)).expect("the S3 filesystem is built")
    }

    /// `FlysystemHelper::createFilesystem()`: the filesystem `FILESYSTEM_TYPE` tells.
    pub fn create_filesystem(&self, sub_path: Option<&str>) -> Arc<dyn Filesystem> {
        #[cfg(feature = "s3")]
        let filesystem: Arc<dyn Filesystem> = if is_s3() == true {
            Arc::new(self.create_s3_filesystem(sub_path))
        } else {
            Arc::new(self.create_local_filesystem(sub_path))
        };
        #[cfg(not(feature = "s3"))]
        let filesystem: Arc<dyn Filesystem> = Arc::new(self.create_local_filesystem(sub_path));

        filesystem
    }

    /// The provider of the Cests: `@bltmp` on the folder `tmp`, `@blfs` on the folder `storage`.
    pub fn create_provider(&self) -> FileProvider {
        let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

        provider.add_filesystem("@bltmp", self.create_filesystem(Some("tmp")));
        provider.add_filesystem("@blfs", self.create_filesystem(Some("storage")));

        provider
    }

    /// The keys that lie under the prefix of a filesystem of the test, without it, sorted.
    #[cfg(feature = "s3")]
    pub async fn keys(&self, sub_path: Option<&str>) -> Vec<String> {
        let prefix = format!("{}/", self.prefix(sub_path));
        let mut keys = bucket_keys(&prefix)
            .await
            .iter()
            .map(|key| key[prefix.len()..].to_string())
            .collect::<Vec<String>>();

        keys.sort();

        keys
    }
}

impl Drop for TestFiles {
    /// `FlysystemHelper::cleanup()`: the folder of the test, and every object under its prefix.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base_path);

        #[cfg(feature = "s3")]
        if self.is_s3_used.load(Ordering::SeqCst) == true {
            let prefix = format!("{}/", self.test_id);
            let cleaned = std::thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("a runtime to clean the bucket")
                    .block_on(delete_keys(&prefix));
            });

            let _ = cleaned.join();
        }
    }
}

/// The S3 of the tests, as `.env` tells it — the settings of `FlysystemHelper::createS3Filesystem()`.
#[cfg(feature = "s3")]
pub fn s3_options(prefix: &str) -> S3FilesystemOptions {
    S3FilesystemOptions {
        bucket: env("FILESYSTEM_S3_BUCKET").unwrap_or_else(|| "testing".to_string()),
        key: Some(env("FILESYSTEM_S3_KEY").unwrap_or_default()),
        secret: Some(env("FILESYSTEM_S3_SECRET").unwrap_or_default()),
        region: Some(env("FILESYSTEM_S3_REGION").unwrap_or_else(|| "eu-east-1".to_string())),
        endpoint: env("FILESYSTEM_S3_ENDPOINT"),
        prefix: prefix.to_string(),
        path_style_endpoint: env("FILESYSTEM_S3_PATH_STYLE").is_some_and(|value| value != "0"),
    }
}

/// A client of the S3 of the tests and its bucket, to look at the bucket beside the filesystems.
#[cfg(feature = "s3")]
pub fn s3_client() -> (aws_sdk_s3::Client, String) {
    use aws_sdk_s3::config::{BehaviorVersion, Credentials, Region};

    let options = s3_options("");
    let mut config = aws_sdk_s3::Config::builder()
        .behavior_version(BehaviorVersion::latest())
        .credentials_provider(Credentials::new(
            options.key.unwrap_or_default(),
            options.secret.unwrap_or_default(),
            None,
            None,
            "tests",
        ))
        .region(Region::new(options.region.unwrap_or_default()))
        .force_path_style(options.path_style_endpoint);

    if let Some(endpoint) = options.endpoint {
        config = config.endpoint_url(endpoint);
    }

    (aws_sdk_s3::Client::from_conf(config.build()), options.bucket)
}

/// Every key of the bucket under a prefix.
#[cfg(feature = "s3")]
async fn bucket_keys(prefix: &str) -> Vec<String> {
    let (client, bucket) = s3_client();
    let mut keys = Vec::new();
    let mut pages = client
        .list_objects_v2()
        .bucket(&bucket)
        .prefix(prefix)
        .into_paginator()
        .send();

    while let Some(page) = pages.next().await {
        for object in page.expect("the bucket is listed").contents() {
            keys.extend(object.key().map(str::to_string));
        }
    }

    keys
}

#[cfg(feature = "s3")]
async fn delete_keys(prefix: &str) {
    let (client, bucket) = s3_client();

    for key in bucket_keys(prefix).await {
        let _ = client.delete_object().bucket(&bucket).key(key).send().await;
    }
}

/// The measurement taken on the local filesystem of the PHP.
pub fn measurement() -> Value {
    serde_json::from_str(include_str!("php-flysystem-local.json")).expect("the measurement is a JSON")
}

/// The measurement taken on the S3 filesystem of the PHP.
pub fn s3_measurement() -> Value {
    serde_json::from_str(include_str!("php-flysystem-aws-s3.json")).expect("the measurement is a JSON")
}

/// The measurement taken on the image stack of the PHP — PHP 8.5, GD 2.3.3, Intervention Image 3.11:
/// `php-image.json`, its sources and its marks in hexadecimal, one case a line.
pub fn image_measurement() -> Value {
    serde_json::from_str(include_str!("php-image.json")).expect("the measurement is a JSON")
}

/// The measurement taken on the same PHP of a JPEG read under each EXIF orientation: `php-image-orientation.json`.
pub fn image_orientation_measurement() -> Value {
    serde_json::from_str(include_str!("php-image-orientation.json")).expect("the measurement is a JSON")
}

/// The measurement taken on `CacheFile` of the PHP — PHP 8.5, GD 2.3.3: `php-cache-file.json`, the URL it gives
/// and what it writes in its cache folder for 129 chains of calls over 21 stored files, one case a line.
pub fn cache_file_measurement() -> Value {
    serde_json::from_str(include_str!("php-cache-file.json")).expect("the measurement is a JSON")
}

/// The measurement taken on `CacheFile::svg($options)` of the PHP — PHP 8.5 and libxml: `php-svg.json`, the one
/// `@blackcube/fileprovider` is tested against, 60 SVG with the options set on them and what the PHP gives back.
pub fn svg_measurement() -> Value {
    serde_json::from_str(include_str!("php-svg.json")).expect("the measurement is a JSON")
}

/// The measurement taken on `DOMElement::setAttribute()` of the PHP — PHP 8.5, libxml 2.9.13: `php-svg-names.json`,
/// the ranges of code points it takes at the head of a name (`start`) and after a letter (`next`), what it does of
/// 14 names (`names`, by their bytes in hexadecimal) and what `saveXML()` writes of 11 characters set in a value
/// (`values`, in hexadecimal by code point).
pub fn svg_names_measurement() -> Value {
    serde_json::from_str(include_str!("php-svg-names.json")).expect("the measurement is a JSON")
}

/// The measurement taken on the file type icons of `CacheFile` of the PHP — PHP 8.5: `php-filetype-icons.json`, the
/// length and the SHA-1 of the 31 files of `CacheFile::FILETYPE_ICONS_PATH` (`icons`), and the icon `extensionIcon()`
/// gives for 9 extensions (`extensions`).
pub fn filetype_icons_measurement() -> Value {
    serde_json::from_str(include_str!("php-filetype-icons.json")).expect("the measurement is a JSON")
}

/// A content the measurement writes in hexadecimal.
pub fn hex(written: &str) -> Vec<u8> {
    (0..written.len())
        .step_by(2)
        .map(|position| u8::from_str_radix(&written[position..position + 2], 16).expect("two hexadecimal digits"))
        .collect()
}

/// `random_bytes()` of the PHP, for a content no test knows beforehand: bytes drawn from the clock.
pub fn random_bytes(length: usize) -> Vec<u8> {
    let mut state = (nanoseconds() as u64) ^ (u64::from(std::process::id()) << 32) | 1;

    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;

            (state >> 24) as u8
        })
        .collect()
}

/// `tempnam(sys_get_temp_dir(), 'test')` of the PHP: the path of a file of its own, outside every filesystem of the
/// tests, under the temporary folder of the build.
pub fn temp_file() -> String {
    format!(
        "{}/test-{:x}-{}-{}.tmp",
        env!("CARGO_TARGET_TMPDIR"),
        nanoseconds(),
        std::process::id(),
        TEST_COUNT.fetch_add(1, Ordering::SeqCst)
    )
}

/// `bin2hex()` of the PHP.
pub fn bin2hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The image of the tests of the PHP, 200x150.
pub fn test_image() -> Vec<u8> {
    include_bytes!("../data/test-image.jpg").to_vec()
}

/// The SVG of the tests of the PHP: a red circle.
pub fn test_simple_svg() -> Vec<u8> {
    include_bytes!("../data/test-simple.svg").to_vec()
}

/// The SVG of the tests of the PHP that comes from a library of icons, its root loaded with attributes.
pub fn test_svgrepo_svg() -> Vec<u8> {
    include_bytes!("../data/test-svgrepo.svg").to_vec()
}
