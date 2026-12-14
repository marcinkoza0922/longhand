//! RTF to Markdown, for Scrivener's documents (`docs/design.md` §9):
//! paragraphs, italic and bold; code pages, `\uN` with `\ucN`, Cocoa line
//! breaks; pictures, fields' instructions and other destinations skipped.
//! Placeholder: lands in milestone 8.

/// A converted document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Converted {
    /// In Longhand's Markdown dialect: paragraphs separated by blank
    /// lines, `*italic*`, `**bold**`.
    pub markdown: String,
    /// What was dropped ("2 inline comments", "1 footnote").
    pub warnings: Vec<String>,
}

pub fn to_markdown(_rtf: &[u8]) -> Converted {
    Converted { markdown: String::new(), warnings: vec!["RTF conversion isn't built yet".into()] }
}
