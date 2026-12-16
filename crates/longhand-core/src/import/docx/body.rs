//! The DOCX body reader: walks `document.xml`, `footnotes.xml` or
//! `endnotes.xml`, and
//! turns its paragraphs and runs into source blocks and footnotes. Separate
//! from the package and the element vocabulary in `docx.rs`.

use std::collections::BTreeMap;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::styles::{self, Props, Styles};
use super::{Element, attr, element_of, invalid_xml};
use crate::export::manuscript_style;
use crate::import::inline::{self, Fmt, Piece};
use crate::import::split::{SourceBlock, SourceKind};
use crate::import::warnings::Warnings;
use crate::{Error, Result};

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

/// Reads the paragraphs of `document.xml`, or of each note in
/// `footnotes.xml` or `endnotes.xml`.
pub(super) struct Body<'s> {
    styles: &'s Styles,
    warnings: &'s mut Warnings,
    pub(super) blocks: Vec<SourceBlock>,
    pub(super) footnotes: BTreeMap<String, String>,
    paras: Vec<Para>,
    run: Option<Run>,
    /// Inside a `w:t`: the text so far and whether to keep its spaces.
    text: Option<(String, bool)>,
    /// Inside a `w:footnote` or `w:endnote`: its label, or `None` for a
    /// separator.
    footnote: Option<Option<String>>,
}

impl<'s> Body<'s> {
    pub(super) fn read(xml: &str, part: &str, styles: &'s Styles, warnings: &'s mut Warnings) -> Result<Self> {
        let mut body = Self {
            styles,
            warnings,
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
            if let Event::Start(e) | Event::Empty(e) = &event {
                body.warn(e.local_name().as_ref());
            }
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
                // Text outside a `w:t`, or inside a left-out element.
                Event::Text(_)
                | Event::CData(_)
                | Event::Comment(_)
                | Event::Decl(_)
                | Event::PI(_)
                | Event::DocType(_)
                | Event::GeneralRef(_) => {}
            }
        }
        if !stack.is_empty() || skip > 0 {
            return Err(Error::Invalid(format!("the DOCX file is damaged: {part} ends early")));
        }
        Ok(body)
    }

    /// Check even inside skipped elements, such as a comment in a text box.
    fn warn(&mut self, name: &[u8]) {
        match name {
            b"commentRangeStart" | b"commentRangeEnd" | b"commentReference" => self.warnings.comments(),
            b"ins" | b"del" | b"delText" | b"moveFrom" | b"moveTo" | b"rPrChange" | b"pPrChange"
            | b"sectPrChange" | b"tblPrChange" | b"trPrChange" | b"tcPrChange" | b"numberingChange" => {
                self.warnings.changes();
            }
            b"drawing" | b"pict" | b"object" | b"txbxContent" | b"altChunk" | b"AlternateContent" => {
                self.warnings.objects();
            }
            b"vertAlign" | b"effect" | b"shadow" | b"emboss" | b"outline" | b"bdr" | b"pBdr" | b"caps" => self.warnings.formatting(),
            b"tbl" => self.warnings.table(),
            _ => {}
        }
    }

    /// Whether to leave out `element` and everything in it.
    fn skips(&self, element: Element, stack: &[Element]) -> bool {
        matches!(element, Element::Skipped | Element::RPrChange | Element::PPrChange)
            // The paragraph mark's formatting.
            || (element == Element::RPr && stack.last() == Some(&Element::PPr))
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
            (Element::Jc | Element::OutlineLvl | Element::PageBreakBefore | Element::Other, Some(Element::PPr)) => {
                if let Some(para) = self.paras.last_mut() {
                    para.props.read(element, e);
                }
            }
            (Element::SectPr, Some(Element::PPr)) => {
                if let Some(para) = self.paras.last_mut() {
                    para.section = Some(true);
                }
            }
            (Element::Type, Some(Element::SectPr)) if stack.iter().rev().nth(1) == Some(&Element::PPr) => {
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
            (Element::B | Element::I | Element::Vanish | Element::Other, Some(Element::RPr)) => {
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
            (Element::FootnoteReference | Element::EndnoteReference, Some(Element::R)) => {
                if let Some(label) = note_label(element, e).filter(|label| !label.contains(char::is_whitespace)) {
                    self.push(Piece::Raw(format!("[^{label}]")));
                }
            }
            (Element::Footnote | Element::Endnote, _) => {
                let separator = attr(e, b"type").is_some_and(|t| t != "normal");
                self.footnote = Some(note_label(element, e).filter(|_| !separator));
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
            Element::Footnote | Element::Endnote => {
                if let Some(Some(label)) = self.footnote.take() {
                    let texts: Vec<&str> = self
                        .blocks
                        .iter()
                        .filter(|b| b.kind != SourceKind::PageBreak)
                        .map(|b| b.text.as_str())
                        .collect();
                    self.footnotes.insert(label, texts.join("\n\n"));
                }
                self.blocks.clear();
            }
            // Nothing to finish.
            Element::PPr
            | Element::PStyle
            | Element::Jc
            | Element::OutlineLvl
            | Element::PageBreakBefore
            | Element::SectPr
            | Element::Type
            | Element::RPr
            | Element::RStyle
            | Element::B
            | Element::I
            | Element::Vanish
            | Element::Tab
            | Element::PTab
            | Element::Br
            | Element::Cr
            | Element::NoBreakHyphen
            | Element::FootnoteReference
            | Element::EndnoteReference
            | Element::Style
            | Element::StyleName
            | Element::BasedOn
            | Element::RPrDefault
            | Element::PPrDefault
            | Element::TblStylePr
            | Element::RPrChange
            | Element::PPrChange
            | Element::Skipped
            | Element::Other => {}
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
            self.warnings.hidden();
            return;
        }
        let fmt = Fmt { bold: prop(|p| p.bold), italic: prop(|p| p.italic) };
        let mut props = styles.draft(run_style);
        if let Some(r) = run {
            props.overlay(&r.props.draft);
        }
        crate::import::draft::push(&mut para.pieces, text, fmt, &props.character());
    }

    fn push(&mut self, piece: Piece) {
        if let Some(para) = self.paras.last_mut() {
            para.pieces.push(piece);
        }
    }

    /// Turn a paragraph into blocks: its text, split at page breaks.
    fn finish(&mut self, para: Para) {
        let kind = para.kind.unwrap_or_else(|| kind(self.styles, &para));
        let style = para.style.as_deref();
        let cover = self.blocks.is_empty() && matches!(style, Some(manuscript_style::COVER | manuscript_style::COVER_TITLE));
        if kind.toc || cover {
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
            if !text.is_empty() && !(style == Some(manuscript_style::END) && text == "END") {
                let mut props = self.styles.draft(style);
                if self.styles.generated() { props = Default::default(); }
                props.overlay(&para.props.draft);
                self.blocks.push(inline::block(kind.kind,text,props));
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

/// A note's label, from its definition or a reference to it. Word numbers
/// footnotes and endnotes separately, so an endnote's says which it is.
fn note_label(element: Element, e: &BytesStart) -> Option<String> {
    let id = attr(e, b"id").filter(|id| !id.is_empty())?;
    let endnote = matches!(element, Element::Endnote | Element::EndnoteReference);
    Some(if endnote { format!("endnote-{id}") } else { id })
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
