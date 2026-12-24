//! The file type icons — the folder `resources/filetypes` of `blackcube/fileprovider`, one `<extension>.png` per
//! known type, held in the build where the PHP reads them on its disk. Sorted by extension.

/// The icon of the files whose extension has none.
pub(crate) const DEFAULT_ICON: &str = "file";

pub(crate) const FILETYPE_ICONS: [(&str, &[u8]); 31] = [
    ("ai", include_bytes!("resources/filetypes/ai.png")),
    ("avi", include_bytes!("resources/filetypes/avi.png")),
    ("css", include_bytes!("resources/filetypes/css.png")),
    ("csv", include_bytes!("resources/filetypes/csv.png")),
    ("dbf", include_bytes!("resources/filetypes/dbf.png")),
    ("doc", include_bytes!("resources/filetypes/doc.png")),
    ("docx", include_bytes!("resources/filetypes/docx.png")),
    ("dot", include_bytes!("resources/filetypes/dot.png")),
    ("dwg", include_bytes!("resources/filetypes/dwg.png")),
    ("exe", include_bytes!("resources/filetypes/exe.png")),
    ("file", include_bytes!("resources/filetypes/file.png")),
    ("fla", include_bytes!("resources/filetypes/fla.png")),
    ("html", include_bytes!("resources/filetypes/html.png")),
    ("iso", include_bytes!("resources/filetypes/iso.png")),
    ("jpg", include_bytes!("resources/filetypes/jpg.png")),
    ("js", include_bytes!("resources/filetypes/js.png")),
    ("json", include_bytes!("resources/filetypes/json.png")),
    ("mp3", include_bytes!("resources/filetypes/mp3.png")),
    ("mp4", include_bytes!("resources/filetypes/mp4.png")),
    ("pdf", include_bytes!("resources/filetypes/pdf.png")),
    ("png", include_bytes!("resources/filetypes/png.png")),
    ("ppt", include_bytes!("resources/filetypes/ppt.png")),
    ("pptx", include_bytes!("resources/filetypes/pptx.png")),
    ("psd", include_bytes!("resources/filetypes/psd.png")),
    ("rtf", include_bytes!("resources/filetypes/rtf.png")),
    ("svg", include_bytes!("resources/filetypes/svg.png")),
    ("txt", include_bytes!("resources/filetypes/txt.png")),
    ("xls", include_bytes!("resources/filetypes/xls.png")),
    ("xlsx", include_bytes!("resources/filetypes/xlsx.png")),
    ("xml", include_bytes!("resources/filetypes/xml.png")),
    ("zip", include_bytes!("resources/filetypes/zip.png")),
];

/// The icon of an extension, the generic one when the extension has none — `CacheFile::extensionIcon()`.
pub(crate) fn extension_icon(extension: &str) -> Option<&'static [u8]> {
    let icon = |name: &str| {
        FILETYPE_ICONS
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, content)| *content)
    };

    icon(extension).or_else(|| icon(DEFAULT_ICON))
}
