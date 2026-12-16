//! The assisted split (`docs/design/import-export/import.md`): a manuscript
//! read into a [`SourceDoc`] by [`super::docx::read`], [`super::odt::read`]
//! or [`read_markdown`] becomes chapters and scenes by [`SplitRules`].

use std::collections::BTreeMap;

mod markdown;
mod pattern;
mod plan;
mod render;
#[cfg(test)]
mod tests;

pub use markdown::read_markdown;
pub use plan::split;

/// A manuscript as a flat list of blocks, before splitting.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceDoc {
    pub blocks: Vec<SourceBlock>,
    /// Limitations of the source conversion, independent of the split rules.
    pub warnings: Vec<String>,
    /// Footnote definitions by label; the blocks refer to them as `[^label]`.
    pub footnotes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceBlock {
    pub kind: SourceKind,
    /// The text in Longhand's Markdown dialect (`*italic*`, `**bold**`,
    /// `[^1]`); empty for a page break.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Paragraph,
    /// A centered paragraph (a scene break, a title).
    Centered,
    /// Level 1 to 6.
    Heading(u8),
    Quote,
    PageBreak,
}

/// How chapters and scenes start.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitRules {
    pub chapter: ChapterRule,
    /// A scene starts at a scene-break line (`***`, `* * *`, `#`, a short
    /// centered line of symbols).
    pub scene_at_breaks: bool,
    /// A scene starts at a heading one level below the chapter's.
    pub scene_at_headings: bool,
    pub scene_at_page_breaks: bool,
    /// Headings above the chapters' ("Part One") are sections of the level
    /// above. Off for a novel without one: they are left out, with a warning.
    pub parts: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChapterRule {
    /// A heading of this level (1 or 2).
    Heading(u8),
    /// A line matching a pattern ("Chapter #", where `#` is a number in
    /// digits, Roman numerals or words).
    Pattern(String),
}

impl Default for SplitRules {
    fn default() -> Self {
        Self { chapter: ChapterRule::Heading(1), scene_at_breaks: true, scene_at_headings: true, scene_at_page_breaks: false, parts: true }
    }
}

impl SourceBlock {
    pub fn new(kind: SourceKind, text: impl Into<String>) -> Self {
        Self { kind, text: text.into() }
    }
}

// ---- Plain text ---------------------------------------------------------

/// Markdown text without backslash escapes: what the writer sees.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next) = chars.peek()
            && next.is_ascii_punctuation()
        {
            out.push(next);
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// Markdown text as plain text, for titles and matching: no escapes,
/// emphasis markers, footnote references or span attributes, and
/// whitespace collapsed.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut rest = chars.as_slice();
    while let Some((&c, after)) = rest.split_first() {
        let next = after.first().copied();
        rest = after;
        match c {
            '\\' if next.is_some_and(|n| n.is_ascii_punctuation()) => {
                out.extend(next);
                rest = after.get(1..).unwrap_or_default();
            }
            '*' | '_' => {}
            // A footnote reference, `[^id]`: dropped with its brackets.
            '[' if next == Some('^') => match after.iter().position(|&c| c == ']') {
                Some(end) => rest = after.get(end + 1..).unwrap_or_default(),
                None => out.push(c),
            },
            '[' => {}
            // Span attributes, `]{.smallcaps}`.
            ']' if next == Some('{') => {
                if let Some(end) = after.iter().position(|&c| c == '}') {
                    rest = after.get(end + 1..).unwrap_or_default();
                }
            }
            ']' => {}
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Symbols a scene-break line is made of: `***`, `* * *`, `---`, `#`,
/// `~`, `•••`, `⁂`.
const BREAK_SYMBOLS: &[char] = &['*', '-', '#', '~', '•', '⁂', '_', '=', '·', '+', '∗', '✱', '❦', '◊', '§'];

/// Whether `block` is a scene-break line: a few break symbols, or a short
/// centered line with no letters or digits.
fn is_break_line(block: &SourceBlock) -> bool {
    if !matches!(block.kind, SourceKind::Paragraph | SourceKind::Centered) {
        return false;
    }
    let text = unescape(&block.text);
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 12 {
        return false;
    }
    if text.chars().all(|c| c.is_whitespace() || BREAK_SYMBOLS.contains(&c)) {
        return true;
    }
    block.kind == SourceKind::Centered && text.chars().all(|c| !c.is_alphanumeric())
}

/// How `block` matches a chapter pattern, if it can start a chapter at all.
fn pattern_match(pattern: &str, block: &SourceBlock) -> Option<pattern::Match> {
    match block.kind {
        SourceKind::Paragraph | SourceKind::Centered | SourceKind::Heading(_) => {
            pattern::matches(pattern, &plain(&block.text))
        }
        SourceKind::Quote | SourceKind::PageBreak => None,
    }
}

/// Whether a heading names a part, book or act by its number ("Part One").
fn is_numbered_part(block: &SourceBlock) -> bool {
    ["Part #", "Book #", "Act #"].iter().any(|pattern| pattern_match(pattern, block).is_some())
}

// ---- Guessing rules -----------------------------------------------------

/// Rules that fit `doc`: headings if it has them, else a "Chapter #"
/// pattern if lines match it.
///
/// Chapters are level-1 headings if there's more than one (and they aren't
/// "Part One" and so on, with headings under them), else level-2
/// headings if there's more than one, else lines matching "Chapter #",
/// else (with at least two) bare numbers. Scenes start at breaks when the
/// text has break lines, and at page breaks only when no chapter rule
/// found anything.
pub fn guess_rules(doc: &SourceDoc) -> SplitRules {
    let headings = |level| {
        doc.blocks.iter().filter(|b| b.kind == SourceKind::Heading(level) && !plain(&b.text).is_empty()).count()
    };
    let lines = |pattern: &str| doc.blocks.iter().filter(|b| pattern_match(pattern, b).is_some()).count();
    let mut top = doc.blocks.iter().filter(|b| b.kind == SourceKind::Heading(1) && !plain(&b.text).is_empty());
    let parts = headings(1) > 0 && headings(2) > 0 && top.all(is_numbered_part);
    let (chapter, found) = if headings(1) > 1 && !parts {
        (ChapterRule::Heading(1), true)
    } else if headings(2) > 1 || parts {
        (ChapterRule::Heading(2), true)
    } else if lines("Chapter #") > 0 {
        (ChapterRule::Pattern("Chapter #".into()), true)
    } else if lines("#") > 1 {
        (ChapterRule::Pattern("#".into()), true)
    } else {
        (ChapterRule::Heading(1), headings(1) > 0)
    };
    SplitRules {
        chapter,
        scene_at_breaks: doc.blocks.iter().any(is_break_line),
        scene_at_headings: true,
        scene_at_page_breaks: !found,
        parts: true,
    }
}
