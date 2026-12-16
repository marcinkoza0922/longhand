//! Reading a DOCX manuscript into a [`SourceDoc`]
//! (`docs/design/import-export/import.md`): a forgiving reader over
//! `word/document.xml`, `styles.xml`, `footnotes.xml` and `endnotes.xml` with
//! `quick-xml`.
//!
//! Our own reader, since docx-rs's hangs on some damaged files. It reads
//! paragraphs and their runs; italic and bold (direct, from the run's
//! character style, and from the paragraph style, through `w:basedOn`);
//! headings from outline levels or heading style names; centered
//! paragraphs; Quote styles; page breaks (`w:br w:type="page"`,
//! `w:pageBreakBefore`, a section break that starts a new page); line
//! breaks; and footnotes and endnotes, both as footnotes. Deleted text, field instructions, comments,
//! drawings, text boxes, hidden text and tables of contents are left out;
//! inserted text and field results are kept, and each paragraph of a table
//! cell is a paragraph. Damaged XML gives an error, never a hang.

use std::io::Cursor;

use quick_xml::events::BytesStart;

use super::split::SourceDoc;
use super::package::part;
use crate::{Error, Result};

mod body;
mod styles;
#[cfg(test)]
mod tests;

use body::Body;
use styles::Styles;

pub fn read(bytes: &[u8]) -> Result<SourceDoc> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| Error::Invalid(format!("this isn't a DOCX file (not a valid zip archive: {e})")))?;
    let document = part("DOCX", &mut zip, "word/document.xml")?
        .ok_or_else(|| Error::Invalid("this isn't a DOCX file (it has no word/document.xml)".into()))?;
    let styles = match part("DOCX", &mut zip, "word/styles.xml")? {
        Some(xml) => Styles::parse(&xml)?,
        None => Styles::default(),
    };
    let mut warnings = super::warnings::Warnings::default();
    let blocks = Body::read(&document, "word/document.xml", &styles, &mut warnings)?.blocks;
    let mut footnotes = std::collections::BTreeMap::new();
    for name in ["word/footnotes.xml", "word/endnotes.xml"] {
        if let Some(xml) = part("DOCX", &mut zip, name)? {
            footnotes.extend(Body::read(&xml, name, &styles, &mut warnings)?.footnotes);
        }
    }
    Ok(SourceDoc { blocks, footnotes, warnings: warnings.messages() })
}

fn invalid_xml(part: &str, e: &quick_xml::Error) -> Error {
    Error::Invalid(format!("the DOCX file is damaged: {part} isn't valid XML ({e})"))
}

/// The elements the reader looks at, by local name (prefixes vary).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Element {
    P,
    PPr,
    PStyle,
    Jc,
    OutlineLvl,
    PageBreakBefore,
    SectPr,
    Type,
    R,
    RPr,
    RStyle,
    B,
    I,
    Vanish,
    T,
    Tab,
    PTab,
    Br,
    Cr,
    NoBreakHyphen,
    FootnoteReference,
    Footnote,
    EndnoteReference,
    Endnote,
    Style,
    StyleName,
    BasedOn,
    RPrDefault,
    PPrDefault,
    TblStylePr,
    RPrChange,
    PPrChange,
    /// Elements whose content is left out, with everything inside.
    Skipped,
    Other,
}

fn element_of(e: &BytesStart) -> Element {
    match e.local_name().as_ref() {
        b"p" => Element::P,
        b"pPr" => Element::PPr,
        b"pStyle" => Element::PStyle,
        b"jc" => Element::Jc,
        b"outlineLvl" => Element::OutlineLvl,
        b"pageBreakBefore" => Element::PageBreakBefore,
        b"sectPr" => Element::SectPr,
        b"type" => Element::Type,
        b"r" => Element::R,
        b"rPr" => Element::RPr,
        b"rStyle" => Element::RStyle,
        b"b" => Element::B,
        b"i" => Element::I,
        b"vanish" => Element::Vanish,
        b"t" => Element::T,
        b"tab" => Element::Tab,
        b"ptab" => Element::PTab,
        b"br" => Element::Br,
        b"cr" => Element::Cr,
        b"noBreakHyphen" => Element::NoBreakHyphen,
        b"footnoteReference" => Element::FootnoteReference,
        b"footnote" => Element::Footnote,
        b"endnoteReference" => Element::EndnoteReference,
        b"endnote" => Element::Endnote,
        b"style" => Element::Style,
        b"name" => Element::StyleName,
        b"basedOn" => Element::BasedOn,
        b"rPrDefault" => Element::RPrDefault,
        b"pPrDefault" => Element::PPrDefault,
        b"tblStylePr" => Element::TblStylePr,
        b"rPrChange" => Element::RPrChange,
        b"pPrChange" => Element::PPrChange,
        // Deleted and moved-away text, field instructions, drawings, text
        // boxes, embedded objects, the properties of content controls and
        // tracked property changes.
        b"del" | b"moveFrom" | b"delText" | b"instrText" | b"delInstrText" | b"drawing" | b"pict" | b"object"
        | b"AlternateContent" | b"txbxContent" | b"altChunk" | b"fldData" | b"sdtPr" | b"sectPrChange" | b"tblPrChange"
        | b"trPrChange" | b"tcPrChange" | b"numberingChange" => Element::Skipped,
        _ => Element::Other,
    }
}

/// An attribute's value, by local name (`w:val` is `val`), or `xml:space`.
pub(super) fn attr(e: &BytesStart, key: &[u8]) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.local_name().as_ref() == key || a.key.as_ref() == key).map(|a| {
        a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map(|v| v.into_owned())
            .unwrap_or_else(|_| String::from_utf8_lossy(&a.value).into_owned())
    })
}

/// An on/off property: on unless `w:val` is `0`, `false` or `off`.
pub(super) fn bool_val(e: &BytesStart) -> bool {
    !attr(e, b"val").is_some_and(|v| matches!(v.trim(), "0" | "false" | "off" | "none"))
}
