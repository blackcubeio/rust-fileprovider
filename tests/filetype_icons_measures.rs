//! THE FILE TYPE ICONS AGAINST THE PHP — `php-filetype-icons.json` holds the 31 files of the folder
//! `CacheFile::FILETYPE_ICONS_PATH` of blackcube/fileprovider, by their length and their SHA-1, and the icon
//! `CacheFile::extensionIcon()` gives for 9 extensions, measured with PHP 8.5. `CacheFile::filetype_icon()` gives the
//! same bytes: the icon of each extension that has one, the generic one — `file.png` — for the others.

mod support;

use blackcube_fileprovider::CacheFile;
use sha1::{Digest, Sha1};

/// `sha1()` of the PHP.
fn sha1(contents: &[u8]) -> String {
    support::bin2hex(Sha1::digest(contents).as_slice())
}

#[test]
fn every_icon_of_the_php_is_given_byte_for_byte() {
    let measurement = support::filetype_icons_measurement();
    let icons = measurement["icons"].as_object().expect("the measurement has icons");

    for (file, measured) in icons {
        let extension = file.strip_suffix(".png").expect("an icon is a PNG");
        let icon = CacheFile::filetype_icon(extension);

        assert_eq!(Some(icon.len() as u64), measured["length"].as_u64(), "{file}");
        assert_eq!(
            sha1(icon),
            measured["sha1"].as_str().expect("an icon has a SHA-1"),
            "{file}"
        );
    }

    assert_eq!(icons.len(), 31);
}

#[test]
fn an_extension_without_an_icon_is_given_the_generic_one() {
    let measurement = support::filetype_icons_measurement();
    let extensions = measurement["extensions"]
        .as_array()
        .expect("the measurement has extensions");

    for case in extensions {
        let extension = case["extension"].as_str().expect("a case has an extension");
        let file = case["icon"].as_str().expect("the PHP gives an icon");
        let measured = &measurement["icons"][file];

        assert_eq!(
            sha1(CacheFile::filetype_icon(extension)),
            measured["sha1"].as_str().expect("an icon has a SHA-1"),
            "{extension:?}"
        );
    }

    assert_eq!(extensions.len(), 9);
}
