//! Reading one binder item's documents for the importer: its text,
//! synopsis and notes converted from RTF, the comments beside the text
//! counted, and a note's text composed from them.

use std::path::Path;

use super::Importer;
use crate::import::rtf;
use crate::import::scrivener::binder::Item;

/// A document's text, read and converted.
#[derive(Debug, Default)]
pub(super) struct Doc {
    pub(super) prose: String,
    pub(super) synopsis: String,
    pub(super) notes: Option<String>,
}

impl Doc {
    pub(super) fn has_prose(&self) -> bool {
        !self.prose.trim().is_empty()
    }

    pub(super) fn is_empty(&self) -> bool {
        !self.has_prose() && self.synopsis.trim().is_empty() && self.notes.is_none()
    }
}

impl Importer<'_> {
    /// Read an item's text, synopsis and notes. A missing file is empty.
    pub(super) fn read(&mut self, item: &Item) -> Doc {
        let files = self.files.of(item);
        let mut doc = Doc::default();
        if let Some(bytes) = self.read_file(files.content.as_deref()) {
            let conversion = rtf::convert(&bytes);
            let mut dropped = conversion.dropped;
            // The file beside the text tells comments from linked footnotes.
            if let Some((comments, footnotes)) =
                self.read_file(files.comments.as_deref()).and_then(|b| count_comments(&b))
            {
                dropped.linked = 0;
                dropped.comments += comments;
                dropped.footnotes += footnotes;
            }
            self.dropped.add(dropped);
            doc.prose = conversion.markdown;
        }
        if let Some(bytes) = self.read_file(files.synopsis.as_deref()) {
            doc.synopsis = rtf::decode_text(&bytes).trim().to_owned();
        }
        if let Some(bytes) = self.read_file(files.notes.as_deref()) {
            let conversion = rtf::convert(&bytes);
            self.dropped.add(conversion.dropped);
            doc.notes = Some(conversion.markdown).filter(|n| !n.trim().is_empty());
        }
        doc
    }

    /// A file's bytes; `None` if there is no file, counting files that exist
    /// but can't be read.
    fn read_file(&mut self, path: Option<&Path>) -> Option<Vec<u8>> {
        match std::fs::read(path?) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => {
                self.unreadable += 1;
                None
            }
        }
    }
}

/// A note's text: the synopsis, the text, and the document's notes under a
/// heading; empty if all are.
pub(super) fn compose(synopsis: &str, prose: &str, notes: Option<&str>) -> String {
    let mut parts = Vec::new();
    let synopsis = rtf::plain_to_markdown(synopsis);
    if !synopsis.trim().is_empty() {
        parts.push(synopsis.trim_end().to_owned());
    }
    if !prose.trim().is_empty() {
        parts.push(prose.trim_end().to_owned());
    }
    if let Some(notes) = notes.filter(|n| !n.trim().is_empty()) {
        parts.push(format!("## Notes\n\n{}", notes.trim_end()));
    }
    if parts.is_empty() {
        return String::new();
    }
    parts.join("\n\n") + "\n"
}

/// Count the comments and footnotes in a `content.comments` (Scrivener 3)
/// or `<n>.links`/`<n>.comments` (Scrivener 2) file: `(comments,
/// footnotes)`, or `None` if it can't be read.
pub(in crate::import::scrivener) fn count_comments(bytes: &[u8]) -> Option<(usize, usize)> {
    let text = rtf::decode_text(bytes);
    let doc = roxmltree::Document::parse(&text).ok()?;
    let (mut comments, mut footnotes) = (0, 0);
    for node in doc.descendants().filter(|n| n.has_tag_name("Comment")) {
        let footnote = ["Footnote", "IsFootnote"]
            .iter()
            .any(|a| node.attribute(*a).is_some_and(|v| v.trim().eq_ignore_ascii_case("yes")));
        if footnote {
            footnotes += 1;
        } else {
            comments += 1;
        }
    }
    Some((comments, footnotes))
}
