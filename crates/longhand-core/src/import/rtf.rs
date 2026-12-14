//! RTF to Markdown, for Scrivener's documents
//! (`docs/design/import-export/import.md`): paragraphs, italic and bold;
//! code pages, `\uN` with `\ucN`, Cocoa line breaks; pictures, fields'
//! instructions and other destinations skipped.
//!
//! No crate reads Scrivener's RTF well, so this is a small reader of our
//! own, in three steps:
//!
//! 1. `Parser` tokenizes the RTF (control words, control symbols, groups,
//!    text) and keeps a state per group, producing a flat list of
//!    `Atom`s: characters with their bold and italic, line breaks and
//!    paragraph ends. Destinations we don't want (font and color tables,
//!    pictures, headers, fields' instructions, footnotes…) are skipped.
//! 2. `dialect` removes what Scrivener writes *as text* inside its RTF:
//!    inline footnotes and annotations (`{\Scrv_fn=…\end_Scrv_fn}`), and
//!    style markers (`<$Scr_Ps::0>`).
//! 3. `markdown` writes the atoms as Longhand's Markdown: paragraphs,
//!    `*italic*`, `**bold**`, with Markdown's own characters escaped.
//!
//! It never panics, whatever the input (unbalanced braces, a truncated
//! file), and runs in time linear in the input.

mod dialect;
mod markdown;
mod parser;
#[cfg(test)]
mod tests;

use parser::Parser;

/// A converted document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Converted {
    /// In Longhand's Markdown dialect: paragraphs separated by blank
    /// lines, `*italic*`, `**bold**`.
    pub markdown: String,
    /// What was dropped ("2 inline comments", "1 footnote").
    pub warnings: Vec<String>,
}

/// Convert an RTF document to Markdown. Input that isn't RTF at all is read
/// as plain text, a paragraph per line.
pub fn to_markdown(rtf: &[u8]) -> Converted {
    let conversion = convert(rtf);
    Converted { markdown: conversion.markdown, warnings: conversion.dropped.warnings() }
}

/// What a conversion dropped, counted, so that an import of many documents
/// can report one total.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Dropped {
    /// RTF footnotes (`\footnote`) and Scrivener's inline footnotes.
    pub footnotes: usize,
    /// Scrivener's inline annotations.
    pub annotations: usize,
    /// Word comments (`\annotation`).
    pub comments: usize,
    /// Scrivener's comments and linked footnotes: links to
    /// `scrivcmt://<id>` over the words they mark. Their words are kept;
    /// their bodies live beside the document (`content.comments`), which
    /// tells comments from footnotes.
    pub linked: usize,
    /// Pictures (`\pict`, Cocoa attachments).
    pub pictures: usize,
}

impl Dropped {
    pub fn add(&mut self, other: Dropped) {
        self.footnotes += other.footnotes;
        self.annotations += other.annotations;
        self.comments += other.comments;
        self.linked += other.linked;
        self.pictures += other.pictures;
    }

    /// One line per kind dropped: "2 footnotes dropped". Linked comments
    /// count as comments.
    pub fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut line = |n: usize, one: &str, many: &str| {
            if n > 0 {
                out.push(format!("{n} {} dropped", if n == 1 { one } else { many }));
            }
        };
        line(self.footnotes, "footnote", "footnotes");
        line(self.annotations, "inline annotation", "inline annotations");
        line(self.comments + self.linked, "comment", "comments");
        line(self.pictures, "picture", "pictures");
        out
    }
}

/// A conversion with its counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Conversion {
    pub markdown: String,
    pub dropped: Dropped,
}

/// Convert, keeping the counts (see [`to_markdown`]).
pub(crate) fn convert(input: &[u8]) -> Conversion {
    if !is_rtf(input) {
        return Conversion { markdown: plain_to_markdown(&decode_text(input)), dropped: Dropped::default() };
    }
    let mut parser = Parser::new(input);
    parser.run();
    let mut dropped = parser.dropped;
    let atoms = dialect::rewrite(parser.atoms, &mut dropped);
    Conversion { markdown: markdown::write(&atoms), dropped }
}

/// Plain text as Markdown: a paragraph per non-empty line, Markdown's own
/// characters escaped. For synopses and other text files.
pub(crate) fn plain_to_markdown(text: &str) -> String {
    let mut atoms = Vec::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => atoms.push(Atom::Par),
            '\r' => {}
            c => atoms.push(Atom::Char(c, Style::default())),
        }
    }
    markdown::write(&atoms)
}

/// Text from a file Scrivener (or another program) wrote: UTF-8 (without
/// its byte-order mark), or Windows-1252 if it isn't valid UTF-8. Line
/// ends become `\n`. The app reads Markdown and text manuscripts with it.
pub fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned(),
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Whether `input` starts like an RTF document (`{\rtf`), after any
/// whitespace or byte-order mark.
fn is_rtf(input: &[u8]) -> bool {
    let input = input.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(input);
    let start = input.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(input.len());
    input[start..].starts_with(b"{\\rtf")
}

/// Character formatting that survives into Markdown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Style {
    pub bold: bool,
    pub italic: bool,
}

impl Style {
    /// What two styles have in common.
    fn and(self, other: Style) -> Style {
        Style { bold: self.bold && other.bold, italic: self.italic && other.italic }
    }
}

/// The reader's output: the document as a flat list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Atom {
    Char(char, Style),
    /// A line break inside a paragraph (`\line`).
    Line,
    /// The end of a paragraph (`\par`, Cocoa's `\` + newline, `\page`).
    Par,
}
