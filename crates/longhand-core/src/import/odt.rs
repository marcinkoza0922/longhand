//! OpenDocument manuscripts. Resolve named and automatic styles, then use
//! the same paragraph renderer and assisted split as the Word reader.

use std::collections::HashMap;
use std::io::Cursor;

use roxmltree::{Document, Node};

use super::inline::{self, Fmt, Piece};
use super::package::part;
use super::split::{SourceBlock, SourceDoc, SourceKind};
use crate::export::manuscript_style;
use crate::{Error, Result};

#[cfg(test)]
mod tests;

const OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";
const DRAW: &str = "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0";
const TABLE: &str = "urn:oasis:names:tc:opendocument:xmlns:table:1.0";
const TEXT: &str = "urn:oasis:names:tc:opendocument:xmlns:text:1.0";
const STYLE: &str = "urn:oasis:names:tc:opendocument:xmlns:style:1.0";
const FO: &str = "urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0";

pub fn read(bytes: &[u8]) -> Result<SourceDoc> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| Error::Invalid(format!("this isn't an ODT file (not a valid zip archive: {e})")))?;
    let content = part("ODT", &mut zip, "content.xml")?
        .ok_or_else(|| Error::Invalid("this isn't an ODT file (missing content.xml)".into()))?;
    let styles = part("ODT", &mut zip, "styles.xml")?;
    parse(&content, styles.as_deref())
}

fn parse(content: &str, styles: Option<&str>) -> Result<SourceDoc> {
    let mut reader = Reader::default();
    if let Some(xml) = styles {
        let doc = Document::parse(xml).map_err(|e| Error::parse("styles.xml", e))?;
        reader.generated = xml.contains(manuscript_style::COVER_TITLE);
        reader.add_styles(&doc);
    }
    let doc = Document::parse(content).map_err(|e| Error::parse("content.xml", e))?;
    reader.add_styles(&doc);
    let text = doc
        .root_element()
        .children()
        .find(|n| n.has_tag_name((OFFICE, "body")))
        .and_then(|body| body.children().find(|n| n.has_tag_name((OFFICE, "text"))))
        .ok_or_else(|| Error::Invalid("this isn't an ODT file (missing office:text)".into()))?;
    let mut blocks = Vec::new();
    let mut warnings = super::warnings::Warnings::default();
    for node in text.descendants().filter(Node::is_element) {
        let tag = node.tag_name();
        match (tag.namespace(), tag.name()) {
            (Some(OFFICE), "annotation") => warnings.comments(),
            (Some(TEXT), "changed-region" | "change-start" | "change-end" | "change") => warnings.changes(),
            (Some(TEXT), "tracked-changes") if node.children().any(|child| child.is_element()) => warnings.changes(),
            (Some(DRAW), _) => warnings.objects(),
            (Some(TEXT), "hidden-text" | "hidden-paragraph") => warnings.hidden(),
            (Some(TABLE), "table") => warnings.table(),
            _ => {}
        }
    }
    if reader.unsupported {
        warnings.formatting();
    }
    reader.blocks(text, &mut blocks, false, 0)?;
    Ok(SourceDoc {
        blocks,
        footnotes: reader.notes,
        warnings: warnings.messages(),
    })
}

#[derive(Default)]
struct Reader {
    unsupported: bool,
    generated: bool,
    paragraph: HashMap<String, Style>,
    character: HashMap<String, Style>,
    notes: std::collections::BTreeMap<String, String>,
}

#[derive(Default)]
struct Style {
    draft: crate::draft::Properties,
    parent: String,
    bold: Option<bool>,
    italic: Option<bool>,
    centered: Option<bool>,
    before: Option<bool>,
    after: Option<bool>,
    quote: bool,
    cover: bool,
    end_mark: bool,
}

impl Style {
    fn format(&self, base: Fmt) -> Fmt {
        Fmt {
            bold: self.bold.unwrap_or(base.bold),
            italic: self.italic.unwrap_or(base.italic),
        }
    }
}

fn resolve(styles: &HashMap<String, Style>, node: Node<'_, '_>) -> Style {
    let mut name = node.attribute((TEXT, "style-name")).unwrap_or_default();
    let mut result = Style::default();
    // An invalid style cycle must not hang the import.
    for _ in 0..64 {
        result.cover |= matches!(name, manuscript_style::COVER | manuscript_style::COVER_TITLE);
        result.end_mark |= name == manuscript_style::END;
        result.quote |= matches!(name, "Quote" | "Quotations" | "Quotations_20_1" | "Block_20_Quotation");
        let Some(s) = styles.get(name) else { break };
        let mut inherited = s.draft.clone();
        inherited.overlay(&result.draft);
        result.draft = inherited;
        result.bold = result.bold.or(s.bold);
        result.italic = result.italic.or(s.italic);
        result.centered = result.centered.or(s.centered);
        result.before = result.before.or(s.before);
        result.after = result.after.or(s.after);
        if s.parent.is_empty() {
            break;
        }
        name = &s.parent;
    }
    result
}

impl Reader {
    fn add_styles(&mut self, doc: &Document<'_>) {
        for node in doc.descendants().filter(|n| n.has_tag_name((STYLE, "style"))) {
            let Some(name) = node.attribute((STYLE, "name")) else {
                continue;
            };
            let map = match node.attribute((STYLE, "family")) {
                Some("paragraph") => &mut self.paragraph,
                Some("text") => &mut self.character,
                _ => continue,
            };
            let mut style = Style {
                parent: node.attribute((STYLE, "parent-style-name")).unwrap_or_default().into(),
                ..Default::default()
            };
            for p in node.children() {
                if p.has_tag_name((STYLE,"text-properties")) || p.has_tag_name((STYLE,"paragraph-properties")) {
                    for attr in p.attributes() {
                        if !self.generated && matches!(attr.name(), "text-position" | "text-shadow" | "border" | "text-outline" | "text-transform") {
                            self.unsupported = true;
                        }
                        if !self.generated || name.starts_with('D') || name.starts_with('P') || name.starts_with("T_") {
                            super::draft::css(&mut style.draft,attr.name(),attr.value());
                        }
                    }
                }
                if p.has_tag_name((STYLE, "text-properties")) {
                    style.bold = p
                        .attribute((FO, "font-weight"))
                        .map(|v| v == "bold" || v.parse::<u16>().is_ok_and(|w| w >= 600));
                    style.italic = p.attribute((FO, "font-style")).map(|v| matches!(v, "italic" | "oblique"));
                } else if p.has_tag_name((STYLE, "paragraph-properties")) {
                    style.centered = p.attribute((FO, "text-align")).map(|v| v == "center");
                    style.before = p.attribute((FO, "break-before")).map(|v| v == "page");
                    style.after = p.attribute((FO, "break-after")).map(|v| v == "page");
                }
            }
            map.insert(name.into(), style);
        }
    }

    fn blocks(&mut self, parent: Node<'_, '_>, blocks: &mut Vec<SourceBlock>, in_note: bool, depth: u8) -> Result<()> {
        check_depth(depth)?;
        for n in parent.children().filter(Node::is_element) {
            if skip(n) {
                continue;
            }
            let heading = n.has_tag_name((TEXT, "h"));
            if !heading && !n.has_tag_name((TEXT, "p")) {
                self.blocks(n, blocks, in_note, depth + 1)?;
                continue;
            }
            let style = resolve(&self.paragraph, n);
            if style.cover && blocks.is_empty() && !in_note {
                continue;
            }
            let kind = if heading {
                let level = n
                    .attribute((TEXT, "outline-level"))
                    .and_then(|s| s.parse::<u8>().ok())
                    .unwrap_or(1);
                SourceKind::Heading(level.clamp(1, 6))
            } else if style.quote {
                SourceKind::Quote
            } else if style.centered == Some(true) {
                SourceKind::Centered
            } else {
                SourceKind::Paragraph
            };
            if !in_note && style.before == Some(true) {
                page_break(blocks);
            }
            let fmt = if heading || style.quote {
                Fmt::default()
            } else {
                style.format(Fmt::default())
            };
            let mut pieces = Vec::new();
            self.runs(n, fmt, &Default::default(), &mut pieces, in_note, depth + 1)?;
            let text = inline::render(&pieces, heading);
            if !text.is_empty() && !(style.end_mark && text == "END") {
                blocks.push(inline::block(kind,text,style.draft));
            }
            if !in_note && style.after == Some(true) {
                page_break(blocks);
            }
        }
        Ok(())
    }

    fn runs(
        &mut self,
        parent: Node<'_, '_>,
        fmt: Fmt,
        properties: &crate::draft::Properties,
        pieces: &mut Vec<Piece>,
        in_note: bool,
        depth: u8,
    ) -> Result<()> {
        check_depth(depth)?;
        for n in parent.children() {
            if n.is_text() {
                super::draft::push(pieces,n.text().unwrap_or_default().into(),fmt,properties);
            } else if !n.is_element() || skip(n) {
                continue;
            } else if n.has_tag_name((TEXT, "line-break")) {
                pieces.push(Piece::Break);
            } else if n.has_tag_name((TEXT, "s")) || n.has_tag_name((TEXT, "tab")) {
                // The manuscript reader collapses runs of whitespace.
                pieces.push(Piece::Text(" ".into(), fmt));
            } else if n.has_tag_name((TEXT, "note")) {
                if !in_note && let Some(body) = n.children().find(|c| c.has_tag_name((TEXT, "note-body"))) {
                    let mut blocks = Vec::new();
                    self.blocks(body, &mut blocks, true, depth + 1)?;
                    let label = (self.notes.len() + 1).to_string();
                    let text = blocks.into_iter().map(|b| b.text).collect::<Vec<_>>().join("\n\n");
                    pieces.push(Piece::Raw(format!("[^{label}]")));
                    self.notes.insert(label, text);
                }
            } else {
                let style = resolve(&self.character, n);
                let mut props = properties.clone();
                props.overlay(&style.draft.character());
                self.runs(n, style.format(fmt), &props, pieces, in_note, depth + 1)?;
            }
        }
        Ok(())
    }
}

fn check_depth(depth: u8) -> Result<()> {
    if depth > 64 {
        return Err(Error::Invalid("the ODT document is nested too deeply".into()));
    }
    Ok(())
}

fn skip(n: Node<'_, '_>) -> bool {
    n.has_tag_name((OFFICE, "annotation"))
        || n.has_tag_name((TEXT, "tracked-changes"))
        || n.has_tag_name((TEXT, "table-of-content"))
        || n.has_tag_name((TEXT, "hidden-text"))
        || n.has_tag_name((TEXT, "hidden-paragraph"))
        || n.tag_name().namespace() == Some(DRAW)
}

fn page_break(blocks: &mut Vec<SourceBlock>) {
    if !blocks.last().is_some_and(|b| b.kind == SourceKind::PageBreak) {
        blocks.push(SourceBlock::new(SourceKind::PageBreak, ""));
    }
}
