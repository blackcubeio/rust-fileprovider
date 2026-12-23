//! The path a filesystem is asked — `WhitespacePathNormalizer` and `PathPrefixer` of League Flysystem: a path is
//! normalized before any operation, then put under the root of its filesystem.

use std::cmp::Ordering;

use crate::error::FileProviderError;
use crate::other_characters::OTHER_CHARACTERS;

/// A path as a filesystem takes it: the backslashes turned into slashes, the empty segments and the `.` dropped, the
/// `..` resolved. A character PCRE files under `\p{C}` is refused, and so is a `..` that climbs above the root.
pub fn normalize_path(path: &str) -> Result<String, FileProviderError> {
    let unix_path = path.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();

    if unix_path.chars().any(is_other_character) == true {
        Err(FileProviderError::corrupted_path(path))
    } else {
        for part in unix_path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop().ok_or_else(|| FileProviderError::path_traversal(path))?;
                }
                _ => parts.push(part),
            }
        }

        Ok(parts.join("/"))
    }
}

/// Whether PCRE files the character under `\p{C}`.
fn is_other_character(character: char) -> bool {
    let code_point = u32::from(character);

    OTHER_CHARACTERS
        .binary_search_by(|(first, last)| {
            if *last < code_point {
                Ordering::Less
            } else if *first > code_point {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// The directory of a location, as `dirname()` of PHP tells it.
pub(crate) fn dirname(location: &str) -> String {
    let trimmed = location.trim_end_matches('/');

    match trimmed.rfind('/') {
        Some(0) => "/".to_string(),
        Some(position) => trimmed[..position].trim_end_matches('/').to_string(),
        None if trimmed.is_empty() == true && location.is_empty() == false => "/".to_string(),
        None => ".".to_string(),
    }
}

/// What puts a path under the root of its filesystem and takes it back out — `PathPrefixer`.
pub(crate) struct PathPrefixer {
    prefix: String,
}

impl PathPrefixer {
    pub(crate) fn new(prefix: &str) -> PathPrefixer {
        let mut trimmed = prefix.trim_end_matches(['\\', '/']).to_string();

        if trimmed.is_empty() == false || prefix == "/" {
            trimmed.push('/');
        }

        PathPrefixer { prefix: trimmed }
    }

    pub(crate) fn prefix_path(&self, path: &str) -> String {
        format!("{}{}", self.prefix, path.trim_start_matches(['\\', '/']))
    }

    /// The path of a directory under the root: it ends with a slash, unless it is empty.
    #[cfg(feature = "s3")]
    pub(crate) fn prefix_directory_path(&self, path: &str) -> String {
        let mut prefixed = self.prefix_path(path.trim_end_matches(['\\', '/']));

        if prefixed.is_empty() == false && prefixed.ends_with('/') == false {
            prefixed.push('/');
        }

        prefixed
    }

    pub(crate) fn strip_prefix(&self, path: &str) -> String {
        path.get(self.prefix.len()..).unwrap_or_default().to_string()
    }
}
