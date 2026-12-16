//! `word/styles.xml`: what a paragraph or run gets from its style, through
//! `w:basedOn` chains, and from the document defaults.

use std::collections::HashMap;

use quick_xml::Reader;
use quick_xml::events::Event;

use super::{Element, attr, bool_val, element_of, invalid_xml};
use crate::Result;

/// The formatting Longhand reads, each `None` where the element doesn't
/// say (so the next style up the chain decides).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Props {
    pub draft: crate::draft::Properties,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub vanish: Option<bool>,
    /// `w:outlineLvl`: 0 for a level-1 heading; 9 is body text.
    pub outline: Option<u8>,
    /// `w:jc`: whether it's `center`.
    pub center: Option<bool>,
    pub page_break_before: Option<bool>,
}

impl Props {
    /// Read a property element (`w:b`, `w:jc`…) found in an `rPr` or `pPr`.
    pub(super) fn read(&mut self, element: Element, e: &quick_xml::events::BytesStart) {
        crate::import::draft::word(&mut self.draft, e);
        match element {
            Element::B => self.bold = Some(bool_val(e)),
            Element::I => self.italic = Some(bool_val(e)),
            Element::Vanish => self.vanish = Some(bool_val(e)),
            Element::OutlineLvl => self.outline = attr(e, b"val").and_then(|v| v.trim().parse().ok()),
            Element::Jc => self.center = Some(attr(e, b"val").is_some_and(|v| v == "center")),
            Element::PageBreakBefore => self.page_break_before = Some(bool_val(e)),
            // Not a property Longhand reads.
            Element::P
            | Element::PPr
            | Element::PStyle
            | Element::SectPr
            | Element::Type
            | Element::R
            | Element::RPr
            | Element::RStyle
            | Element::T
            | Element::Tab
            | Element::PTab
            | Element::Br
            | Element::Cr
            | Element::NoBreakHyphen
            | Element::FootnoteReference
            | Element::Footnote
            | Element::EndnoteReference
            | Element::Endnote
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
}

#[derive(Debug, Clone, Default)]
struct Style {
    name: String,
    based_on: Option<String>,
    props: Props,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Styles {
    styles: HashMap<String, Style>,
    /// The paragraph style of paragraphs that name none.
    default_paragraph: Option<String>,
    /// `w:docDefaults`.
    defaults: Props,
}

impl Styles {
    pub(super) fn parse(xml: &str) -> Result<Self> {
        let mut out = Self::default();
        let mut reader = Reader::from_str(xml);
        let mut stack: Vec<Element> = Vec::new();
        let mut skip = 0usize;
        // The style being read: its id, and whether it's the default paragraph style.
        let mut current: Option<(String, Style)> = None;
        loop {
            let event = reader.read_event().map_err(|e| invalid_xml("word/styles.xml", &e))?;
            let (e, empty) = match &event {
                Event::Start(e) => (e, false),
                Event::Empty(e) => (e, true),
                Event::End(_) => {
                    if skip > 0 {
                        skip -= 1;
                    } else if stack.pop() == Some(Element::Style)
                        && let Some((id, style)) = current.take()
                    {
                        out.styles.insert(id, style);
                    }
                    continue;
                }
                Event::Eof => break,
                Event::Text(_)
                | Event::CData(_)
                | Event::Comment(_)
                | Event::Decl(_)
                | Event::PI(_)
                | Event::DocType(_)
                | Event::GeneralRef(_) => continue,
            };
            if skip > 0 {
                skip += usize::from(!empty);
                continue;
            }
            let element = element_of(e);
            if matches!(element, Element::TblStylePr | Element::RPrChange | Element::PPrChange) {
                skip = usize::from(!empty);
                continue;
            }
            let parent = stack.last().copied();
            let grandparent = stack.iter().rev().nth(1).copied();
            match (element, parent) {
                (Element::Style, _) => {
                    let id = attr(e, b"styleId").unwrap_or_default();
                    let paragraph = attr(e, b"type").is_none_or(|t| t == "paragraph");
                    if paragraph && attr(e, b"default").is_some_and(|d| d == "1" || d == "true") {
                        out.default_paragraph = Some(id.clone());
                    }
                    current = Some((id, Style::default()));
                }
                (Element::StyleName, Some(Element::Style)) => {
                    if let Some((_, style)) = current.as_mut() {
                        style.name = attr(e, b"val").unwrap_or_default();
                    }
                }
                (Element::BasedOn, Some(Element::Style)) => {
                    if let Some((_, style)) = current.as_mut() {
                        style.based_on = attr(e, b"val");
                    }
                }
                (_, Some(Element::RPr | Element::PPr)) => match (current.as_mut(), grandparent) {
                    (Some((_, style)), Some(Element::Style)) => style.props.read(element, e),
                    (None, Some(Element::RPrDefault | Element::PPrDefault)) => out.defaults.read(element, e),
                    _ => {}
                },
                _ => {}
            }
            if !empty {
                stack.push(element);
            }
        }
        Ok(out)
    }

    /// The paragraph style a paragraph has: its own, or the default.
    pub(super) fn paragraph_style<'a>(&'a self, id: Option<&'a str>) -> Option<&'a str> {
        id.or(self.default_paragraph.as_deref())
    }

    /// The style `id` and the styles it's based on, nearest first.
    fn chain(&self, id: Option<&str>) -> Vec<(&str, &Style)> {
        let mut out: Vec<(&str, &Style)> = Vec::new();
        let mut next = id;
        while let Some(id) = next {
            let Some((key, style)) = self.styles.get_key_value(id) else { break };
            if out.iter().any(|(seen, _)| *seen == id) || out.len() > 32 {
                break;
            }
            out.push((key.as_str(), style));
            next = style.based_on.as_deref();
        }
        out
    }

    /// Longhand's own manuscript defaults are page layout choices.
    pub(super) fn generated(&self) -> bool {
        self.styles.contains_key(crate::export::manuscript_style::COVER_TITLE)
    }

    pub(super) fn draft(&self, id: Option<&str>) -> crate::draft::Properties {
        let mut properties = crate::draft::Properties::default();
        for (_, style) in self.chain(id).into_iter().rev() {
            properties.overlay(&style.props.draft);
        }
        properties
    }

    /// A property from the style `id`, or the nearest style it's based on
    /// that sets it.
    pub(super) fn get<T>(&self, id: Option<&str>, prop: impl Fn(&Props) -> Option<T>) -> Option<T> {
        self.chain(id).into_iter().find_map(|(_, style)| prop(&style.props))
    }

    /// A property from the document defaults (`w:docDefaults`).
    pub(super) fn default_prop<T>(&self, prop: impl Fn(&Props) -> Option<T>) -> Option<T> {
        prop(&self.defaults)
    }

    /// Ids and names of the style and the styles it's based on, lowercased
    /// and without spaces ("heading 1" becomes "heading1").
    fn names(&self, id: Option<&str>) -> Vec<String> {
        let norm = |s: &str| s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect::<String>();
        let mut out = Vec::new();
        for (id, style) in self.chain(id) {
            out.push(norm(id));
            out.push(norm(&style.name));
        }
        // A style missing from styles.xml can still have a telling id.
        if out.is_empty()
            && let Some(id) = id
        {
            out.push(norm(id));
        }
        out
    }

    /// The heading level a paragraph style gives: from its outline level,
    /// else from a name like "Heading 2" or "Title".
    pub(super) fn heading_level(&self, id: Option<&str>) -> Option<u8> {
        if let Some(level) = self.get(id, |p| p.outline) {
            return outline_level(level);
        }
        self.names(id).iter().find_map(|name| match name.as_str() {
            "title" => Some(1),
            name => name.strip_prefix("heading").and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=6).contains(n)),
        })
    }

    /// Whether a paragraph style is a block quote style (Quote, Intense
    /// Quote, Block Text, or one based on them).
    pub(super) fn is_quote(&self, id: Option<&str>) -> bool {
        self.names(id).iter().any(|n| matches!(n.as_str(), "quote" | "intensequote" | "blocktext"))
    }

    /// Whether a paragraph style is a table of contents entry or heading:
    /// generated text, left out.
    pub(super) fn is_toc(&self, id: Option<&str>) -> bool {
        self.names(id).iter().any(|n| {
            n == "tocheading"
                || n.strip_prefix("toc").is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
        })
    }
}

/// A heading level from an outline level: 0 is level 1; 9 is body text.
pub(super) fn outline_level(outline: u8) -> Option<u8> {
    (outline < 9).then(|| (outline + 1).min(6))
}
