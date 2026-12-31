//! PDF export (`docs/design/import-export/export.md`): a [`Book`] as Typst
//! markup, compiled with Typst embedded as a library. Its own crate, behind
//! the app's `pdf` feature, because Typst is large and its embedding API
//! changes with every minor release; `longhand-core` and `longhand-mcp`
//! never build it.
//!
//! The fonts are bundled (Libertinus Serif for a book, Tinos or Courier Prime for a
//! manuscript) and nothing is read from disk or the network, so the same
//! book gives the same PDF anywhere. [`pdf`] runs headless and can be
//! called from any thread.

// Tests may slice strings, cast with `as` and match with `_`: a panic or a
// wrong value there is a failed test. Non-test code is still checked, in the
// build without `cfg(test)`. (clippy.toml exempts tests from the rest.)
#![cfg_attr(
    test,
    allow(
        clippy::string_slice,
        clippy::as_conversions,
        clippy::wildcard_enum_match_arm,
        reason = "a panic or a wrong value in a test is a failed test"
    )
)]

mod float;
mod markup;
mod pages;
pub use pages::PageInfo;
mod world;

use longhand_core::export::ManuscriptOptions;
use longhand_core::manuscript::Book;
use typst::foundations::Smart;
use typst_layout::PagedDocument;

/// The page layout.
#[derive(Debug, Clone, PartialEq)]
pub enum Layout {
    /// A reading copy: Libertinus Serif, running heads, chapters on a new
    /// page.
    Book { trim: Trim },
    Edition(Box<longhand_core::project::edition::Edition>),
    /// Standard Manuscript Format, in Tinos or Courier Prime (bundled, OFL).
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
pub fn typst_source(book: &Book, layout: &Layout) -> String {
    markup::source(book, layout)
}

/// Compile `book` to PDF. Errors are Typst's diagnostics, as text.
pub fn pdf(book: &Book, layout: &Layout) -> Result<Vec<u8>, String> {
    let document = compile(book, layout)?;
    encode(book, &document)
}

/// The preview and saved PDF share a single Typst layout.
pub struct Preview {
    pub bytes: Vec<u8>,
    pub pages: Vec<PageInfo>,
    /// Zero-based physical page indices, in chapter order.
    pub chapters: Vec<usize>,
    pub substitutions: Vec<String>,
    pub warnings: Vec<String>,
    document: PagedDocument,
}

impl Preview {
    pub fn count(&self) -> usize {
        self.document.pages().len()
    }

    pub fn page(&self, index: usize) -> Option<String> {
        self.document.pages().get(index).map(|page| typst_svg::svg(page, &Default::default()))
    }
}

pub fn preview(book: &Book, layout: &Layout) -> Result<Preview, String> {
    if let Layout::Edition(edition) = layout {
        edition.validate().map_err(|e| e.to_string())?;
    }
    let (files, mut warnings) = world::build_files(book);
    let (document, substitutions, float_warnings) = float::compile_with_floats(book, layout, &files)?;
    warnings.extend(float_warnings);
    let bytes = encode(book, &document)?;
    let (pages, chapters, page_warnings) = pages::describe(&document);
    warnings.extend(page_warnings);
    Ok(Preview { bytes, document, pages, chapters, substitutions, warnings })
}

fn encode(book: &Book, document: &PagedDocument) -> Result<Vec<u8>, String> {
    let options = typst_pdf::PdfOptions {
        // A stable document id: the same book keeps its PDF identity.
        ident: Smart::Custom(book.id.to_string()),
        ..Default::default()
    };
    typst_pdf::pdf(document, &options)
        .map_err(|errors| errors.iter().map(|e| e.message.to_string()).collect::<Vec<_>>().join("\n"))
}

/// The laid-out pages, before PDF export.
fn compile(book: &Book, layout: &Layout) -> Result<PagedDocument, String> {
    if let Layout::Edition(edition) = layout {
        edition.validate().map_err(|e| e.to_string())?;
    }
    let (files, _) = world::build_files(book);
    let (document, _, _) = float::compile_with_floats(book, layout, &files)?;
    Ok(document)
}

#[cfg(test)]
mod tests;
