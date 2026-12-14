//! PDF export (`docs/design.md` §9): a [`Book`] as Typst markup, compiled
//! with Typst embedded as a library. Its own crate, behind the app's `pdf`
//! feature, because Typst is large and its embedding API changes with
//! every minor release; `longhand-core` and `longhand-mcp` never build it.
//! Placeholder: lands in milestone 8.

use longhand_core::export::ManuscriptOptions;
use longhand_core::manuscript::Book;

/// The page layout.
#[derive(Debug, Clone, PartialEq)]
pub enum Layout {
    /// A reading copy: Libertinus Serif, running heads, chapters on a new
    /// page.
    Book { trim: Trim },
    /// Standard Manuscript Format, in Courier Prime (bundled, OFL).
    Manuscript(ManuscriptOptions),
}

/// A book's page size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Trim {
    /// 5.5 × 8.5 in.
    #[default]
    Digest,
    A5,
}

/// The Typst markup for `book` (also for looking at, and for tests).
pub fn typst_source(book: &Book, _layout: &Layout) -> String {
    format!("= {}\n", book.title)
}

/// Compile `book` to PDF. Errors are Typst's diagnostics, as text.
pub fn pdf(_book: &Book, _layout: &Layout) -> Result<Vec<u8>, String> {
    Err("PDF export isn't built yet".into())
}
