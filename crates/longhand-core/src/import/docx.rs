//! Reading a DOCX manuscript into a [`SourceDoc`]
//! (`docs/design/import-export/import.md`): a forgiving reader over
//! `word/document.xml`, `styles.xml` and `footnotes.xml` with `quick-xml`.
//!
//! Our own reader, since docx-rs's hangs on some damaged files. It reads
//! paragraphs and their runs; italic and bold (direct, from the run's
//! character style, and from the paragraph style, through `w:basedOn`);
//! headings from outline levels or heading style names; centered
//! paragraphs; Quote styles; page breaks (`w:br w:type="page"`,
//! `w:pageBreakBefore`, a section break that starts a new page); line
//! breaks; and footnotes. Deleted text, field instructions, comments,
//! drawings, text boxes, hidden text and tables of contents are left out;
//! inserted text and field results are kept, and each paragraph of a table
//! cell is a paragraph. Damaged XML gives an error, never a hang.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::split::{SourceBlock, SourceDoc, SourceKind};
use crate::{Error, Result};

mod inline;
mod styles;
#[cfg(test)]
mod tests;

use inline::{Fmt, Piece};
use styles::{Props, Styles};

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
    if bytes.len() as u64 > MAX_PART {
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

/// A paragraph being read.
#[derive(Debug, Default)]
struct Para {
    style: Option<String>,
    /// Direct formatting from `w:pPr`.
    props: Props,
    /// A section break at the end: `Some(true)` if it starts a new page.
    section: Option<bool>,
    pieces: Vec<Piece>,
    /// Worked out when the properties are read.
    kind: Option<Kind>,
}

/// What a paragraph is, from its properties and style.
#[derive(Debug, Clone, Copy)]
struct Kind {
    kind: SourceKind,
    /// A table of contents entry: left out.
    toc: bool,
    page_break_before: bool,
    /// Whether runs take bold and italic from the paragraph style. Not for
    /// headings and quotes, whose styles' formatting is what makes them
    /// headings and quotes.
    style_format: bool,
}

/// A run being read: its direct formatting.
#[derive(Debug, Default)]
struct Run {
    style: Option<String>,
    props: Props,
}

/// Reads the paragraphs of `document.xml`, or of each footnote in
/// `footnotes.xml`.
struct Body<'s> {
    styles: &'s Styles,
    blocks: Vec<SourceBlock>,
    footnotes: BTreeMap<String, String>,
    paras: Vec<Para>,
    run: Option<Run>,
    /// Inside a `w:t`: the text so far and whether to keep its spaces.
    text: Option<(String, bool)>,
    /// Inside a `w:footnote`: its id, or `None` for a separator.
    footnote: Option<Option<String>>,
}

impl<'s> Body<'s> {
    fn read(xml: &str, part: &str, styles: &'s Styles) -> Result<Self> {
        let mut body = Self {
            styles,
            blocks: Vec::new(),
            footnotes: BTreeMap::new(),
            paras: Vec::new(),
            run: None,
            text: None,
            footnote: None,
        };
        let mut reader = Reader::from_str(xml);
        let mut stack: Vec<Element> = Vec::new();
        // The depth inside a left-out element.
        let mut skip = 0usize;
        loop {
            let event = reader.read_event().map_err(|e| invalid_xml(part, &e))?;
            match event {
                // `<x/>` comes as `Empty`, with no `End`.
                Event::Start(_) if skip > 0 => skip += 1,
                Event::Empty(_) if skip > 0 => {}
                Event::Start(e) => {
                    let element = element_of(&e);
                    if body.skips(element, &stack) {
                        skip = 1;
                    } else {
                        body.start(element, &e, &stack);
                        stack.push(element);
                    }
                }
                Event::Empty(e) => {
                    let element = element_of(&e);
                    if !body.skips(element, &stack) {
                        body.start(element, &e, &stack);
                        stack.push(element);
                        stack.pop();
                        body.end(element, &stack);
                    }
                }
                Event::End(_) if skip > 0 => skip -= 1,
                Event::End(_) => {
                    if let Some(element) = stack.pop() {
                        body.end(element, &stack);
                    }
                }
                Event::Text(t) if skip == 0 => {
                    if let Some((text, _)) = body.text.as_mut() {
                        text.push_str(&t.xml10_content().map_err(|e| invalid_xml(part, &e.into()))?);
                    }
                }
                Event::CData(t) if skip == 0 => {
                    if let Some((text, _)) = body.text.as_mut() {
                        text.push_str(&String::from_utf8_lossy(&t));
                    }
                }
                Event::GeneralRef(r) if skip == 0 => {
                    if let Some((text, _)) = body.text.as_mut() {
                        let name = r.decode().map_err(|e| invalid_xml(part, &e.into()))?;
                        match r.resolve_char_ref() {
                            Ok(Some(c)) => text.push(c),
                            _ => match quick_xml::escape::resolve_predefined_entity(&name) {
                                Some(s) => text.push_str(s),
                                None => text.push_str(&format!("&{name};")),
                            },
                        }
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        if !stack.is_empty() || skip > 0 {
            return Err(Error::Invalid(format!("the DOCX file is damaged: {part} ends early")));
        }
        Ok(body)
    }

    /// Whether to leave out `element` and everything in it.
    fn skips(&self, element: Element, stack: &[Element]) -> bool {
        let parent = stack.last().copied();
        match element {
            Element::Skipped | Element::RPrChange | Element::PPrChange => true,
            // The paragraph mark's formatting.
            Element::RPr => parent == Some(Element::PPr),
            _ => false,
        }
    }

    fn start(&mut self, element: Element, e: &BytesStart, stack: &[Element]) {
        let parent = stack.last().copied();
        match (element, parent) {
            (Element::P, _) => self.paras.push(Para::default()),
            (Element::PStyle, Some(Element::PPr)) => {
                if let Some(para) = self.paras.last_mut() {
                    para.style = attr(e, b"val");
                }
            }
            (Element::Jc | Element::OutlineLvl | Element::PageBreakBefore, Some(Element::PPr)) => {
                if let Some(para) = self.paras.last_mut() {
                    para.props.read(element, e);
                }
            }
            (Element::SectPr, Some(Element::PPr)) => {
                if let Some(para) = self.paras.last_mut() {
                    para.section = Some(true);
                }
            }
            (Element::Type, Some(Element::SectPr)) if stack.len() >= 2 && stack[stack.len() - 2] == Element::PPr => {
                if let Some(para) = self.paras.last_mut() {
                    // Continuous and column breaks stay on the page.
                    para.section =
                        Some(attr(e, b"val").is_none_or(|v| matches!(v.as_str(), "nextPage" | "evenPage" | "oddPage")));
                }
            }
            (Element::R, _) => self.run = Some(Run::default()),
            (Element::RStyle, Some(Element::RPr)) => {
                if let Some(run) = self.run.as_mut() {
                    run.style = attr(e, b"val");
                }
            }
            (Element::B | Element::I | Element::Vanish, Some(Element::RPr)) => {
                if let Some(run) = self.run.as_mut() {
                    run.props.read(element, e);
                }
            }
            (Element::T, Some(Element::R)) => {
                let preserve = attr(e, b"xml:space").is_some_and(|v| v == "preserve");
                self.text = Some((String::new(), preserve));
            }
            (Element::Tab | Element::PTab, Some(Element::R)) => self.push_text(" ".into()),
            (Element::NoBreakHyphen, Some(Element::R)) => self.push_text("-".into()),
            (Element::Br | Element::Cr, Some(Element::R)) => {
                let piece = match attr(e, b"type").as_deref() {
                    Some("page") => Piece::PageBreak,
                    Some("column") => Piece::Text(" ".into(), Fmt::default()),
                    _ => Piece::Break,
                };
                self.push(piece);
            }
            (Element::FootnoteReference, Some(Element::R)) => {
                if let Some(id) = attr(e, b"id").filter(|id| !id.is_empty() && !id.contains(char::is_whitespace)) {
                    self.push(Piece::Raw(format!("[^{id}]")));
                }
            }
            (Element::Footnote, _) => {
                let separator = attr(e, b"type").is_some_and(|t| t != "normal");
                self.footnote = Some(attr(e, b"id").filter(|_| !separator));
                self.blocks.clear();
            }
            _ => {}
        }
    }

    fn end(&mut self, element: Element, stack: &[Element]) {
        match element {
            Element::PPr if stack.last() == Some(&Element::P) => {
                if let Some(para) = self.paras.last_mut() {
                    para.kind = Some(kind(self.styles, para));
                }
            }
            Element::T => {
                if let Some((text, preserve)) = self.text.take() {
                    let text = if preserve { text } else { text.trim().to_owned() };
                    self.push_text(text);
                }
            }
            Element::R => self.run = None,
            Element::P => {
                if let Some(para) = self.paras.pop() {
                    self.finish(para);
                }
            }
            Element::Footnote => {
                if let Some(Some(id)) = self.footnote.take() {
                    let texts: Vec<&str> = self
                        .blocks
                        .iter()
                        .filter(|b| b.kind != SourceKind::PageBreak)
                        .map(|b| b.text.as_str())
                        .collect();
                    self.footnotes.insert(id, texts.join("\n\n"));
                }
                self.blocks.clear();
            }
            _ => {}
        }
    }

    /// Add text from the current run, formatted.
    fn push_text(&mut self, text: String) {
        let Some(para) = self.paras.last_mut() else { return };
        if para.kind.is_none() {
            para.kind = Some(kind(self.styles, para));
        }
        let kind = para.kind.expect("just set");
        let run = self.run.as_ref();
        let run_style = run.and_then(|r| r.style.as_deref());
        let para_style = self.styles.paragraph_style(para.style.as_deref());
        let styles = self.styles;
        let prop = |get: fn(&Props) -> Option<bool>| {
            run.and_then(|r| get(&r.props))
                .or_else(|| styles.get(run_style, get))
                .or_else(|| if kind.style_format { styles.get(para_style, get) } else { None })
                .or_else(|| styles.default_prop(get))
                .unwrap_or(false)
        };
        if prop(|p| p.vanish) {
            return;
        }
        let fmt = Fmt { bold: prop(|p| p.bold), italic: prop(|p| p.italic) };
        para.pieces.push(Piece::Text(text, fmt));
    }

    fn push(&mut self, piece: Piece) {
        if let Some(para) = self.paras.last_mut() {
            para.pieces.push(piece);
        }
    }

    /// Turn a paragraph into blocks: its text, split at page breaks.
    fn finish(&mut self, para: Para) {
        let kind = para.kind.unwrap_or_else(|| kind(self.styles, &para));
        if kind.toc {
            return;
        }
        if kind.page_break_before {
            self.page_break();
        }
        for (i, segment) in para.pieces.split(|p| *p == Piece::PageBreak).enumerate() {
            if i > 0 {
                self.page_break();
            }
            let one_line = matches!(kind.kind, SourceKind::Heading(_));
            let text = inline::render(segment, one_line);
            if !text.is_empty() {
                self.blocks.push(SourceBlock::new(kind.kind, text));
            }
        }
        if para.section == Some(true) {
            self.page_break();
        }
    }

    /// Add a page break, unless the last block is one (or in a footnote).
    fn page_break(&mut self) {
        let last_is_break = self.blocks.last().is_some_and(|b| b.kind == SourceKind::PageBreak);
        if self.footnote.is_none() && !last_is_break {
            self.blocks.push(SourceBlock::new(SourceKind::PageBreak, ""));
        }
    }
}

/// Work out what a paragraph is from its properties and style.
fn kind(styles: &Styles, para: &Para) -> Kind {
    let style = styles.paragraph_style(para.style.as_deref());
    let heading = match para.props.outline {
        Some(outline) => styles::outline_level(outline),
        None => styles.heading_level(style),
    };
    let center =
        para.props.center.or_else(|| styles.get(style, |p| p.center)).or_else(|| styles.default_prop(|p| p.center));
    let page_break_before = para.props.page_break_before.or_else(|| styles.get(style, |p| p.page_break_before));
    let (kind, style_format) = if let Some(level) = heading {
        (SourceKind::Heading(level), false)
    } else if styles.is_quote(style) {
        (SourceKind::Quote, false)
    } else if center == Some(true) {
        (SourceKind::Centered, true)
    } else {
        (SourceKind::Paragraph, true)
    };
    Kind { kind, toc: styles.is_toc(style), page_break_before: page_break_before.unwrap_or(false), style_format }
}
