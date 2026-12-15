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

use std::io::{Cursor, Read};

use quick_xml::events::BytesStart;

use super::split::SourceDoc;
use crate::num::LossyFrom;
use crate::{Error, Result};

mod body;
mod inline;
mod styles;
#[cfg(test)]
mod tests;

use body::Body;
use styles::Styles;

/// The largest XML part read (a novel's `document.xml` is a few MB).
const MAX_PART: u64 = 256 << 20;

pub fn read(bytes: &[u8]) -> Result<SourceDoc> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| Error::Invalid(format!("this isn't a DOCX file (not a valid zip archive: {e})")))?;
    let document = part(&mut zip, "word/document.xml")?
        .ok_or_else(|| Error::Invalid("this isn't a DOCX file (it has no word/document.xml)".into()))?;
    let styles = match part(&mut zip, "word/styles.xml")? {
        Some(xml) => Styles::parse(&xml)?,
        None => Styles::default(),
    };
    let mut doc =
        SourceDoc { blocks: Body::read(&document, "word/document.xml", &styles)?.blocks, ..Default::default() };
    if let Some(xml) = part(&mut zip, "word/footnotes.xml")? {
        doc.footnotes = Body::read(&xml, "word/footnotes.xml", &styles)?.footnotes;
    }
    if let Some(xml) = part(&mut zip, "word/endnotes.xml")? {
        doc.footnotes.extend(Body::read(&xml, "word/endnotes.xml", &styles)?.footnotes);
    }
    Ok(doc)
}

/// A part of the package as text, or `None` if it has none by that name.
fn part(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<Option<String>> {
    let file = match zip.by_name(name) {
        Ok(file) => file,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(Error::Invalid(format!("the DOCX file is damaged: can't read {name} ({e})"))),
    };
    let mut bytes = Vec::new();
    file.take(MAX_PART + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::Invalid(format!("the DOCX file is damaged: can't read {name} ({e})")))?;
    if u64::lossy_from(bytes.len()) > MAX_PART {
        return Err(Error::Invalid(format!("{name} in the DOCX file is too large")));
    }
    Ok(Some(decode(bytes)))
}

/// XML bytes as text: UTF-8, or UTF-16 with a byte-order mark.
fn decode(bytes: Vec<u8>) -> String {
    if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(&bytes)
        && encoding != encoding_rs::UTF_8
    {
        return encoding.decode_with_bom_removal(&bytes).0.into_owned();
    }
    let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    }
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
        | b"AlternateContent" | b"txbxContent" | b"fldData" | b"sdtPr" | b"sectPrChange" | b"tblPrChange"
        | b"trPrChange" | b"tcPrChange" | b"numberingChange" => Element::Skipped,
        _ => Element::Other,
    }
}

/// An attribute's value, by local name (`w:val` is `val`), or `xml:space`.
fn attr(e: &BytesStart, key: &[u8]) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.local_name().as_ref() == key || a.key.as_ref() == key).map(|a| {
        a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map(|v| v.into_owned())
            .unwrap_or_else(|_| String::from_utf8_lossy(&a.value).into_owned())
    })
}

/// An on/off property: on unless `w:val` is `0`, `false` or `off`.
fn bool_val(e: &BytesStart) -> bool {
    !attr(e, b"val").is_some_and(|v| matches!(v.trim(), "0" | "false" | "off" | "none"))
}
