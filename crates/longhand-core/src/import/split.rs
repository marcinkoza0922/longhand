//! The assisted split (`docs/design.md` §9): a manuscript read into a
//! [`SourceDoc`] (from DOCX by [`super::docx::read`], from Markdown by
//! [`read_markdown`]) becomes chapters and scenes by [`SplitRules`].
//! Placeholder: lands in milestone 8.

use std::collections::BTreeMap;

use super::ImportPlan;

/// A manuscript as a flat list of blocks, before splitting.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceDoc {
    pub blocks: Vec<SourceBlock>,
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
        Self { chapter: ChapterRule::Heading(1), scene_at_breaks: true, scene_at_headings: true, scene_at_page_breaks: false }
    }
}

/// Read a Markdown manuscript (with or without frontmatter).
pub fn read_markdown(_text: &str) -> SourceDoc {
    SourceDoc::default()
}

/// Rules that fit `doc`: headings if it has them, else a "Chapter #"
/// pattern if lines match it.
pub fn guess_rules(_doc: &SourceDoc) -> SplitRules {
    SplitRules::default()
}

/// Split `doc` into chapters and scenes. Text before the first chapter
/// becomes a chapter of its own, with a warning.
pub fn split(_doc: &SourceDoc, _rules: &SplitRules) -> ImportPlan {
    ImportPlan::default()
}
