//! Export (`docs/design/import-export/export.md`): a [`Book`] written as
//! Markdown, DOCX or ODT in Standard Manuscript Format, or EPUB 3; and the
//! `.longhand.zip` project archive ([`archive`]). PDF is `crates/longhand-pdf`,
//! so this crate never builds Typst.
//!
//! Writers return the file's bytes; [`write_file`] puts them on disk
//! atomically, so a failed export never leaves half a file.

use std::path::Path;

use crate::Result;
use crate::manuscript::Book;

pub mod archive;
mod docx;
mod epub;
#[cfg(test)]
mod external_checks;
mod markdown;
mod odt;
mod smf;

/// Distinguish the generated cover and end mark from the writer's prose
/// when a manuscript comes back through either Office reader.
pub(crate) mod manuscript_style {
    pub const COVER: &str = "LonghandCover";
    pub const COVER_TITLE: &str = "LonghandCoverTitle";
    pub const END: &str = "LonghandEnd";
}

/// The export formats. [`Format::Pdf`] is written by `longhand-pdf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Markdown,
    Docx,
    Odt,
    Epub,
    Pdf,
}

impl Format {
    pub const ALL: [Format; 5] = [Format::Docx, Format::Odt, Format::Epub, Format::Pdf, Format::Markdown];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Docx => "docx",
            Self::Odt => "odt",
            Self::Epub => "epub",
            Self::Pdf => "pdf",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Markdown => "Markdown",
            Self::Docx => "Word (DOCX)",
            Self::Odt => "OpenDocument (ODT)",
            Self::Epub => "EPUB 3",
            Self::Pdf => "PDF",
        }
    }
}

/// The writer's contact block on a manuscript's cover, from the app's
/// config (`[export] legal_name`, `contact`): personal, never in the
/// project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contact {
    pub legal_name: String,
    /// Address lines, email, phone: one per line.
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PageSize {
    #[default]
    Letter,
    A4,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ManuscriptFont {
    /// Times New Roman 12 pt (Tinos in a PDF).
    #[default]
    Times,
    /// Courier New 12 pt (Courier Prime in a PDF).
    Courier,
}

impl ManuscriptFont {
    /// The dialog, renderer and submission record must agree on the family.
    /// Existing presets identify a choice shared by PDF and Office exports.
    pub fn family(self, format: Format) -> &'static str {
        match (self, format == Format::Pdf) {
            (Self::Times, true) => "Tinos",
            (Self::Times, false) => "Times New Roman",
            (Self::Courier, true) => "Courier Prime",
            (Self::Courier, false) => "Courier New",
        }
    }
}

/// Standard Manuscript Format, for DOCX, ODT and a manuscript PDF.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ManuscriptOptions {
    pub draft: bool,
    pub include_images: bool,
    pub contact: Contact,
    pub page: PageSize,
    pub font: ManuscriptFont,
}

impl ManuscriptOptions {
    /// The surname in the running head ("Surname / TITLE / page"): the last
    /// word of the legal name, else of the byline.
    pub fn surname<'a>(&'a self, book: &'a Book) -> &'a str {
        let name = if self.contact.legal_name.trim().is_empty() { &book.byline } else { &self.contact.legal_name };
        name.split_whitespace().last().unwrap_or("")
    }
}

/// EPUB 3 options.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EpubOptions {
    /// The cover image's bytes and media type (`image/jpeg`, `image/png`,
    /// `image/webp`), from `[export] cover`.
    pub cover: Option<(Vec<u8>, String)>,
    /// `dcterms:modified`; `None` means now. Tests fix it.
    pub modified: Option<jiff::Timestamp>,
}

/// The word count on a manuscript's cover: nearest 1,000 from 10,000
/// words, nearest 100 below (at least 100).
pub fn approximate_words(words: usize) -> usize {
    let step = if words >= 10_000 { 1000 } else { 100 };
    (((words + step / 2) / step) * step).max(100)
}

/// One Pandoc-compatible Markdown file.
pub fn markdown(book: &Book) -> String {
    markdown::write(book)
}

/// Copy referenced manuscript images into a sibling `media/` folder beside
/// an exported Markdown file.
pub fn copy_markdown_media(book: &Book, target_md: &Path) -> Result<()> {
    markdown::copy_media_beside(book, target_md)
}

/// DOCX in Standard Manuscript Format.
pub fn docx(book: &Book, options: &ManuscriptOptions) -> Result<Vec<u8>> {
    docx::write(book, options)
}

/// ODT in Standard Manuscript Format.
pub fn odt(book: &Book, options: &ManuscriptOptions) -> Result<Vec<u8>> {
    odt::write(book, options)
}

/// EPUB 3.
pub fn epub(book: &Book, options: &EpubOptions) -> Result<Vec<u8>> {
    epub::write(book, options)
}

/// Write an export to `path` atomically (a temporary file, then rename).
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    crate::fsutil::write_atomic(path, bytes)
}

#[cfg(test)]
mod images_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approximate_words_rounds_like_a_manuscript() {
        assert_eq!(approximate_words(84_210), 84_000);
        assert_eq!(approximate_words(84_500), 85_000);
        assert_eq!(approximate_words(7_349), 7_300);
        assert_eq!(approximate_words(20), 100);
    }
}
