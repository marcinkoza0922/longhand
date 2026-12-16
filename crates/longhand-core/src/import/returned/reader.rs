//! Read the accepted and pre-revision text in one pass. Only the accepted
//! text is diffed. Revision ranges provide attribution and alignment clues.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::ops::Range;

use roxmltree::{Document, Node, ParsingOptions};

use crate::export::manuscript_style::{COVER, COVER_TITLE, END};
use crate::import::package::part;
use crate::{Error, Result};

#[derive(Default)]
pub(super) struct Return {
    pub lines: Vec<Line>,
    pub comments: Vec<Comment>,
    pub warnings: BTreeSet<&'static str>,
    pub editor: String,
}

#[derive(Default)]
pub(super) struct Line {
    pub before: String,
    pub text: String,
    pub heading: bool,
    pub revisions: Vec<Revision>,
    pub unsupported: bool,
}

pub(super) struct Revision {
    pub before: Range<usize>,
    pub range: Range<usize>,
    pub author: String,
    pub date: String,
}

#[derive(Default)]
pub(super) struct Comment {
    pub id: String,
    pub author: String,
    pub date: String,
    pub body: String,
    pub start: Option<(usize, usize)>,
    pub end: Option<(usize, usize)>,
}

fn xml(text: &str) -> Result<Document<'_>> {
    Document::parse_with_options(text, ParsingOptions { nodes_limit: 2_000_000, ..Default::default() })
        .map_err(|e| Error::Invalid(format!("Damaged DOCX markup. {e}")))
}

fn attr(node: Node<'_, '_>, name: &str) -> String {
    node.attributes().find(|a| a.name() == name).map(|a| a.value().trim().to_owned()).unwrap_or_default()
}

fn name<'a>(node: Node<'a, '_>) -> &'a str {
    node.tag_name().name()
}

pub(super) fn read(bytes: &[u8]) -> Result<Return> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| Error::Invalid(format!("Choose a Word document (.docx). {e}")))?;
    let mut returned = Return::default();
    let mut comments = BTreeMap::new();
    if let Some(core) = part("DOCX", &mut zip, "docProps/core.xml")? {
        returned.editor = xml(&core)?
            .descendants()
            .find(|n| name(*n) == "lastModifiedBy")
            .and_then(|n| n.text())
            .unwrap_or_default()
            .trim()
            .to_owned();
    }
    if let Some(notes) = part("DOCX", &mut zip, "word/comments.xml")? {
        for node in xml(&notes)?.descendants().filter(|n| name(*n) == "comment") {
            let id = attr(node, "id");
            let mut body = String::new();
            for child in node.descendants().filter(Node::is_element) {
                match name(child) {
                    "p" if !body.is_empty() => body.push('\n'),
                    "t" if !child.ancestors().any(|n| name(n) == "del") => {
                        body.push_str(child.text().unwrap_or_default())
                    }
                    "br" | "cr" => body.push('\n'),
                    "tab" => body.push('\t'),
                    _ => {}
                }
            }
            let comment = Comment {
                id: id.clone(),
                author: attr(node, "author"),
                date: attr(node, "date"),
                body,
                ..Default::default()
            };
            if comments.insert(id, comment).is_some() {
                return Err(Error::Invalid("The DOCX contains duplicate comment IDs.".into()));
            }
        }
    }
    let body = part("DOCX", &mut zip, "word/document.xml")?
        .ok_or_else(|| Error::Invalid("This file has no Word document.".into()))?;
    let document = xml(&body)?;
    let body = document
        .descendants()
        .find(|n| name(*n) == "body")
        .ok_or_else(|| Error::Invalid("This Word document has no body.".into()))?;
    for node in body.descendants().filter(Node::is_element) {
        match name(node) {
            "tbl" => {
                returned.warnings.insert("Tables and changes inside them were skipped.");
            }
            "drawing" | "object" | "pict" | "txbxContent" | "altChunk" | "oMath" => {
                returned.warnings.insert("Objects, drawings and text boxes are outside this comparison.");
            }
            "footnoteReference" | "endnoteReference" => {
                returned.warnings.insert("Footnotes and endnotes stay in the draft. Edits to notes are not compared.");
            }
            "rPrChange" | "pPrChange" | "sectPrChange" => {
                returned.warnings.insert("Tracked formatting and layout changes were skipped.");
            }
            "moveFrom" | "moveTo" | "fldSimple" | "instrText" | "vanish" | "sym" => {
                returned.warnings.insert("Check passages with moves, fields, symbols or hidden text manually.");
            }
            "p" if !node.ancestors().skip(1).any(|n| matches!(name(n), "tbl" | "p" | "txbxContent" | "drawing")) => {
                returned.paragraph(node, &mut comments);
            }
            _ => {}
        }
    }
    returned.comments = comments.into_values().filter(|c| !c.body.trim().is_empty()).collect();
    Ok(returned)
}

impl Return {
    fn paragraph(&mut self, node: Node<'_, '_>, comments: &mut BTreeMap<String, Comment>) {
        let style = node.descendants().find(|n| name(*n) == "pStyle").map(|n| attr(n, "val")).unwrap_or_default();
        if matches!(style.as_str(), COVER | COVER_TITLE | END | "SceneBreak") {
            return;
        }
        let mut line = Line { heading: style.to_ascii_lowercase().starts_with("heading"), ..Line::default() };
        let index = self.lines.len();
        let mut marked = false;
        for child in node.descendants().filter(Node::is_element) {
            let tag = name(child);
            if matches!(
                tag,
                "object"
                    | "drawing"
                    | "pict"
                    | "altChunk"
                    | "oMath"
                    | "moveTo"
                    | "moveFrom"
                    | "fldSimple"
                    | "instrText"
                    | "vanish"
                    | "sym"
            ) {
                line.unsupported = true;
            }
            if child.ancestors().any(|n| matches!(name(n), "object" | "drawing" | "pict" | "txbxContent" | "moveFrom"))
            {
                continue;
            }
            if matches!(tag, "commentRangeStart" | "commentRangeEnd" | "commentReference") {
                let Some(comment) = comments.get_mut(&attr(child, "id")) else {
                    self.warnings.insert("A comment marker has no corresponding text.");
                    continue;
                };
                marked = true;
                let point = Some((index, line.text.len()));
                match tag {
                    "commentRangeStart" => comment.start = point,
                    "commentRangeEnd" => comment.end = point,
                    _ if comment.start.is_none() && comment.end.is_none() => {
                        comment.start = point;
                        comment.end = point;
                    }
                    _ => {}
                }
                continue;
            }
            let text = match tag {
                "t" | "delText" => child.text().unwrap_or_default(),
                "tab" if child.ancestors().any(|n| name(n) == "r") => "\t",
                "br" if matches!(attr(child, "type").as_str(), "page" | "column") => continue,
                "br" | "cr" => "\n",
                "noBreakHyphen" => "‑",
                _ => continue,
            };
            let revision = child.ancestors().find(|n| matches!(name(*n), "ins" | "del"));
            let at = line.text.len();
            let start = line.before.len();
            if !revision.is_some_and(|n| name(n) == "ins") {
                line.before.push_str(text);
            }
            if tag != "delText" && !revision.is_some_and(|n| name(n) == "del") {
                line.text.push_str(text);
            }
            if let Some(change) = revision {
                line.revisions.push(Revision {
                    before: start..line.before.len(),
                    range: at..line.text.len(),
                    author: attr(change, "author"),
                    date: attr(change, "date"),
                });
            }
        }
        if marked || !line.before.is_empty() || !line.text.is_empty() {
            self.lines.push(line);
        }
    }
}
