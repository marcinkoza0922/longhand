//! ODT export in Standard Manuscript Format
//! (`docs/design/import-export/export.md`), written by hand: no crate
//! writes ODT.
//!
//! The package is `mimetype` (first and stored, as ODF requires),
//! `META-INF/manifest.xml`, `meta.xml` (title, author, word count),
//! `settings.xml`, `styles.xml` and `content.xml`. `styles.xml` holds the
//! named paragraph styles (Body, Quote, Scene Break, Scene Heading,
//! Heading 1 for chapter titles, or for parts with the chapters' below…) and
//! two master pages: "First Page" for the cover, with no header, and
//! "Standard", whose header is the running head with a page-number field.
//! The first page after the cover switches to "Standard" and restarts the
//! numbering at 1.

// `write!` to a `String` can't fail: its `fmt::Result` is dropped with `.ok()`.
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

use super::ManuscriptOptions;
use super::smf::escape;
use crate::manuscript::Book;
use crate::{Error, Result};

mod content;
mod images;
mod styles;
#[cfg(test)]
mod tests;

pub(super) const MIME_TYPE: &str = "application/vnd.oasis.opendocument.text";
const VERSION: &str = "1.2";

const NS_OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";
const NAMESPACES: &str = concat!(
    r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" "#,
    r#"xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" "#,
    r#"xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" "#,
    r#"xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" "#,
    r#"xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" "#,
    r#"xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" "#,
    r#"xmlns:xlink="http://www.w3.org/1999/xlink" "#,
    r#"xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" "#,
    r#"xmlns:dc="http://purl.org/dc/elements/1.1/""#
);

/// Named styles, as ODF encodes their display names (a space is `_20_`).
mod style {
    pub const BODY: &str = "Body";
    /// "Heading 1" and so on, as in the DOCX: the chapters' titles, below
    /// the parts'.
    pub fn heading(level: u8) -> String {
        format!("Heading_20_{level}")
    }
    pub const CENTERED: &str = "Centered";
    pub const SCENE_BREAK: &str = "Scene_20_Break";
    /// A level 2 heading inside a scene: centered, bold.
    pub const SCENE_HEADING: &str = "Scene_20_Heading";
    /// Level 3 and deeper: centered, italic.
    pub const SCENE_SUBHEADING: &str = "Scene_20_Subheading";
    pub const QUOTE: &str = "Quote";
    pub const RAW: &str = "Raw_20_Text";
    pub use crate::export::manuscript_style::{COVER, COVER_TITLE, END};
    pub const HEADER: &str = "Header";
    pub const FOOTNOTE: &str = "Footnote";
    pub const FIRST_PAGE: &str = "First_20_Page";
    pub const STANDARD: &str = "Standard";
}

pub(super) fn write(book: &Book, options: &ManuscriptOptions) -> Result<Vec<u8>> {
    let (pictures, pic_map) = if options.include_images {
        images::bundle(book)
    } else {
        (Vec::new(), std::collections::BTreeMap::new())
    };
    let parts = [
        ("META-INF/manifest.xml", manifest(&pictures)),
        ("meta.xml", meta(book)),
        ("settings.xml", settings()),
        ("styles.xml", styles::styles(book, options)),
        ("content.xml", content::content(book, options, &pictures, &pic_map)),
    ];
    let error = |e: zip::result::ZipError| Error::Serialize { what: "ODT", message: e.to_string() };
    let io_error = |e: std::io::Error| Error::Serialize { what: "ODT", message: e.to_string() };
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("mimetype", stored).map_err(error)?;
    zip.write_all(MIME_TYPE.as_bytes()).map_err(io_error)?;
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, xml) in parts {
        zip.start_file(name, deflated).map_err(error)?;
        zip.write_all(xml.as_bytes()).map_err(io_error)?;
    }
    for pic in &pictures {
        zip.start_file(&pic.href, stored).map_err(error)?;
        zip.write_all(&pic.bytes).map_err(io_error)?;
    }
    Ok(zip.finish().map_err(error)?.into_inner())
}

fn manifest(pictures: &[images::Picture]) -> String {
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="{VERSION}"><manifest:file-entry manifest:full-path="/" manifest:version="{VERSION}" manifest:media-type="{MIME_TYPE}"/>"#
    );
    for part in ["content.xml", "styles.xml", "meta.xml", "settings.xml"] {
        write!(xml, r#"<manifest:file-entry manifest:full-path="{part}" manifest:media-type="text/xml"/>"#).ok();
    }
    for pic in pictures {
        write!(
            xml,
            r#"<manifest:file-entry manifest:full-path="{}" manifest:media-type="{}"/>"#,
            escape(&pic.href),
            escape(pic.media_type),
        )
        .ok();
    }
    xml.push_str("</manifest:manifest>");
    xml
}

/// The title, the byline as the author, the language and the word count.
fn meta(book: &Book) -> String {
    let author = if book.byline.trim().is_empty() { &book.author } else { &book.byline };
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?><office:document-meta {ns} office:version="{version}"><office:meta>"#,
            "<meta:generator>Longhand</meta:generator><dc:title>{title}</dc:title>",
            "<meta:initial-creator>{author}</meta:initial-creator><dc:creator>{author}</dc:creator>",
            "<dc:language>{language}</dc:language>",
            r#"<meta:document-statistic meta:word-count="{words}"/></office:meta></office:document-meta>"#
        ),
        ns = NAMESPACES,
        version = VERSION,
        title = escape(book.title.trim()),
        author = escape(author.trim()),
        language = escape(&book.language),
        words = book.word_count(),
    )
}

/// LibreOffice's settings: only that space above a paragraph counts at the
/// top of a page too, which a chapter's opening relies on.
fn settings() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?><office:document-settings xmlns:office="{office}" "#,
            r#"xmlns:config="urn:oasis:names:tc:opendocument:xmlns:config:1.0" office:version="{version}">"#,
            r#"<office:settings><config:config-item-set config:name="ooo:configuration-settings">"#,
            r#"<config:config-item config:name="AddParaTableSpacingAtStart" config:type="boolean">true</config:config-item>"#,
            "</config:config-item-set></office:settings></office:document-settings>"
        ),
        office = NS_OFFICE,
        version = VERSION
    )
}
