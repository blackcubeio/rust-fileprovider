//! The MIME type of a file — what `FinfoMimeTypeDetector` of League tells in the PHP: the content first, the
//! extension when the content tells nothing. The PHP asks libmagic for the content; here the first bytes are read by
//! `infer` for the binary formats, and two rules of libmagic are carried as they were measured on the PHP: the XML
//! prolog and the SVG. A text that libmagic would name from its content (a PHP script, a shell script, an HTML page,
//! a JSON) is told by its extension alone.

use infer::MatcherType;

use crate::extension_mime_types::EXTENSION_MIME_TYPES;

/// How many bytes of a file are read to tell its type.
pub(crate) const SAMPLE_SIZE: u64 = 8192;

const SVG: &str = "image/svg+xml";
const XML: &str = "text/xml";
const XML_PROLOG: &[u8] = b"<?xml version=";
const SVG_TAG: &[u8] = b"<svg";
const SVG_DOCTYPE: &[u8] = b"<!DOCTYPE svg";
/// Where libmagic starts to look for `<svg` after an XML prolog, and how far it goes.
const SVG_SEARCH_START: usize = 19;
const SVG_SEARCH_LENGTH: usize = 4096;

/// The MIME type the first bytes of a file tell, `None` when they tell nothing.
pub(crate) fn content_mime_type(sample: &[u8]) -> Option<&'static str> {
    let mut mime_type = None;

    if sample.starts_with(SVG_TAG) == true || sample.starts_with(SVG_DOCTYPE) == true {
        mime_type = Some(SVG);
    } else if sample.starts_with(XML_PROLOG) == true {
        mime_type = Some(if has_svg_tag(sample) == true { SVG } else { XML });
    } else if let Some(kind) = infer::get(sample)
        && kind.matcher_type() != MatcherType::Text
    {
        mime_type = Some(kind.mime_type());
    }

    mime_type
}

/// Whether `<svg` opens within the stretch libmagic searches after an XML prolog.
fn has_svg_tag(sample: &[u8]) -> bool {
    let end = sample.len().min(SVG_SEARCH_START + SVG_SEARCH_LENGTH + SVG_TAG.len());

    sample
        .get(SVG_SEARCH_START..end)
        .is_some_and(|searched| searched.windows(SVG_TAG.len()).any(|window| window == SVG_TAG))
}

/// The MIME type the extension of a path tells — `strtolower(pathinfo($path, PATHINFO_EXTENSION))` looked up in the
/// table of League; `None` for an extension the table does not know, and for a path without one.
pub(crate) fn extension_mime_type(path: &str) -> Option<&'static str> {
    let basename = path.rsplit('/').next().unwrap_or_default();
    let extension = basename
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();

    EXTENSION_MIME_TYPES
        .binary_search_by(|(known, _)| (*known).cmp(extension.as_str()))
        .ok()
        .map(|index| EXTENSION_MIME_TYPES[index].1)
}
