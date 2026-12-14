//! What docx-rs can't write, added to the XML parts it builds: the core
//! properties (title, author, language), the small caps character style
//! and the document's language, and the number at the start of each
//! footnote (`<w:footnoteRef/>`).
//!
//! Each is a small edit at a place docx-rs's output always has. If docx-rs
//! is vendored one day, these belong in it instead.

use docx_rs::XMLDocx;

use super::style;
use crate::export::smf::escape;
use crate::manuscript::Book;

/// Text that stands for a footnote's number while docx-rs builds the
/// footnote (it has no `w:footnoteRef`); [`patch`] turns the `w:t` that
/// holds it into one. Private-use characters, so prose never contains it.
pub(super) const FOOTNOTE_REF_MARKER: &str = "\u{F8FF}longhand:footnoteRef\u{F8FF}";

pub(super) fn patch(xml: &mut XMLDocx, book: &Book) {
    xml.doc_props.core = core(book).into_bytes();
    xml.styles = styles(&String::from_utf8_lossy(&xml.styles), &book.language).into_bytes();
    xml.footnotes = footnote_refs(&String::from_utf8_lossy(&xml.footnotes)).into_bytes();
}

/// `docProps/core.xml`, with the title, the byline as the author, and the
/// language. docx-rs only writes placeholders ("unknown").
fn core(book: &Book) -> String {
    let author = if book.byline.trim().is_empty() { &book.author } else { &book.byline };
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" "#,
            r#"xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" "#,
            r#"xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">"#,
            "<dc:title>{title}</dc:title><dc:creator>{author}</dc:creator>",
            "<cp:lastModifiedBy>{author}</cp:lastModifiedBy><dc:language>{language}</dc:language>",
            "<cp:revision>1</cp:revision></cp:coreProperties>"
        ),
        title = escape(book.title.trim()),
        author = escape(author.trim()),
        language = escape(&book.language),
    )
}

/// `word/styles.xml` with the small caps character style added, and the
/// language in the default run properties (for Word's spelling and
/// hyphenation).
fn styles(xml: &str, language: &str) -> String {
    let small_caps = format!(
        r#"<w:style w:type="character" w:styleId="{}"><w:name w:val="Small Caps" /><w:qFormat /><w:rPr><w:smallCaps /></w:rPr></w:style>"#,
        style::SMALL_CAPS
    );
    let mut xml = match xml.rfind("</w:styles>") {
        Some(end) => format!("{}{small_caps}{}", &xml[..end], &xml[end..]),
        None => xml.to_owned(),
    };
    // docx-rs writes `<w:rPrDefault><w:rPr>…</w:rPr></w:rPrDefault>`; the
    // language goes last in that rPr, as the schema orders it.
    if let Some(start) = xml.find("<w:rPrDefault>")
        && let Some(end) = xml[start..].find("</w:rPr>")
    {
        let at = start + end;
        xml.insert_str(at, &format!(r#"<w:lang w:val="{}" />"#, escape(language)));
    }
    xml
}

/// `word/footnotes.xml` with each [`FOOTNOTE_REF_MARKER`] text made a
/// `<w:footnoteRef/>`, the footnote's own number.
fn footnote_refs(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(at) = rest.find(FOOTNOTE_REF_MARKER) {
        let (Some(open), Some(close)) = (rest[..at].rfind("<w:t"), rest[at..].find("</w:t>")) else { break };
        out.push_str(&rest[..open]);
        out.push_str("<w:footnoteRef />");
        rest = &rest[at + close + "</w:t>".len()..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footnote_marker_becomes_a_footnote_ref() {
        let xml = format!(
            r#"<w:footnote w:id="1"><w:p><w:r><w:t xml:space="preserve">{FOOTNOTE_REF_MARKER}</w:t></w:r><w:r><w:t>x</w:t></w:r></w:p></w:footnote>"#
        );
        assert_eq!(
            footnote_refs(&xml),
            r#"<w:footnote w:id="1"><w:p><w:r><w:footnoteRef /></w:r><w:r><w:t>x</w:t></w:r></w:p></w:footnote>"#
        );
        assert_eq!(footnote_refs("<w:footnotes />"), "<w:footnotes />");
    }

    #[test]
    fn styles_gain_small_caps_and_language() {
        let xml = r#"<w:styles><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="24" /></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#;
        let out = styles(xml, "en-GB");
        assert!(out.contains(r#"<w:sz w:val="24" /><w:lang w:val="en-GB" /></w:rPr></w:rPrDefault>"#), "{out}");
        assert!(out.ends_with(r#"<w:rPr><w:smallCaps /></w:rPr></w:style></w:styles>"#), "{out}");
    }
}
