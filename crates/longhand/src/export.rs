//! Export in the app (`docs/design/import-export/export.md`): the
//! Export dialog ([`ExportDialog`]), what it asks for ([`Request`]), and the
//! work done off the UI thread ([`Proof`]). The workspace opens the dialog
//! and runs the export (`workspace/export.rs`).

use std::path::{Path, PathBuf};

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::export::{Format, ManuscriptOptions};
use longhand_core::export::archive as project_archive;
use longhand_core::levels::Level;
use longhand_core::manuscript::Book;
use longhand_core::scene::DocumentStatus;

mod archive;
pub(crate) mod cover;
pub(crate) use dialog::ExportEvent;
mod dialog;
mod proof;
pub(crate) use proof::Proof;

pub use archive::ArchiveDialog;
pub use dialog::{BookChoice, DialogInit, ExportDialog, Preview};

actions!(
    workspace,
    [
        /// Export the manuscript as Word, OpenDocument, EPUB, PDF or Markdown.
        Export,
        /// Zip the project folder into one `.longhand.zip` file, to back it up or move it.
        ExportArchive,
    ]
);

/// The dialogs' key context.
pub const CONTEXT: &str = "ExportDialog";
/// The manual's section about the Export dialog, for F1.
pub const HELP: &str = "export.md#the-export-dialog";
/// The manual's section about the project archive, for F1.
pub const ARCHIVE_HELP: &str = "export.md#project-archives";

/// The formats offered: PDF only when built with the `pdf` feature.
pub fn formats() -> Vec<Format> {
    Format::ALL.into_iter().filter(|f| cfg!(feature = "pdf") || *f != Format::Pdf).collect()
}

/// A format by its extension, as remembered in UI state.
fn format_from_key(key: &str) -> Option<Format> {
    formats().into_iter().find(|f| f.extension() == key)
}

/// What a format is for, under its name in the dialog.
fn format_note(format: Format) -> &'static str {
    match format {
        Format::Docx => "For agents and editors, in Word",
        Format::Odt => "The same, for LibreOffice",
        Format::Epub => "An e-book, for reading devices",
        Format::Pdf => "A reading copy, or a manuscript",
        Format::Markdown => "Plain text and images for Pandoc",
    }
}

/// A PDF's page layout.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PdfLayout {
    /// A reading copy.
    #[default]
    Book,
    /// Standard Manuscript Format.
    Manuscript,
}

impl PdfLayout {
    fn key(self) -> &'static str {
        match self {
            Self::Book => "book",
            Self::Manuscript => "manuscript",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        [Self::Book, Self::Manuscript].into_iter().find(|l| l.key() == key)
    }
}

/// A book PDF's page size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Trim {
    /// 5.5 × 8.5 in.
    #[default]
    Digest,
    A5,
}

impl Trim {
    fn key(self) -> &'static str {
        match self {
            Self::Digest => "digest",
            Self::A5 => "a5",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        [Self::Digest, Self::A5].into_iter().find(|t| t.key() == key)
    }
}

/// What to export: everything chosen in the dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub edition: Result<Option<Box<longhand_core::project::edition::Edition>>, String>,
    pub preset: &'static str,
    pub chapters: String,
    pub limit: String,
    pub record: bool,
    pub highlights: bool,
    pub book_id: Option<longhand_core::Slug>,
    /// Ephemeral collation overrides when launched from Collate.
    pub collation: Option<longhand_core::collation::CollationOverrides>,
    /// A fresh, optional name for the full project at export time.
    pub snapshot: Option<String>,
    pub format: Format,
    /// The lowest status exported; `None` exports every scene.
    pub min_status: Option<DocumentStatus>,
    /// For DOCX, ODT and a manuscript PDF.
    pub manuscript: ManuscriptOptions,
    pub pdf_layout: PdfLayout,
    pub trim: Trim,
    /// The EPUB's cover image (`[export] cover`), in the project.
    pub cover: Option<PathBuf>,
}

impl Request {
    #[cfg(feature = "pdf")]
    fn pdf_layout(&self) -> longhand_pdf::Layout {
        if let Ok(Some(edition)) = &self.edition {
            return longhand_pdf::Layout::Edition(edition.clone());
        }
        match self.pdf_layout {
            PdfLayout::Manuscript => longhand_pdf::Layout::Manuscript(self.manuscript.clone()),
            PdfLayout::Book => longhand_pdf::Layout::Book {
                trim: match self.trim {
                    Trim::Digest => longhand_pdf::Trim::Digest,
                    Trim::A5 => longhand_pdf::Trim::A5,
                },
            },
        }
    }
}

/// A manuscript's layout: DOCX, ODT, or PDF in the manuscript layout.
fn is_manuscript(format: Format, layout: PdfLayout) -> bool {
    match format {
        Format::Docx | Format::Odt => true,
        Format::Pdf => layout == PdfLayout::Manuscript,
        Format::Epub | Format::Markdown => false,
    }
}

/// An EPUB cover's bytes and media type.
fn read_cover(path: &Path) -> Result<(Vec<u8>, String), String> {
    let media_type = media_type(path).ok_or_else(|| {
        format!("the cover {} isn't a JPEG, PNG, WebP or GIF picture", path.file_name().unwrap_or_default().display())
    })?;
    let bytes = std::fs::read(path).map_err(|e| format!("the cover {}: {e}", path.display()))?;
    Ok((bytes, media_type.to_owned()))
}

/// A picture's media type, from its extension.
pub fn media_type(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => return None,
    })
}

/// What a book holds, for the dialog's summary line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    pub chapters: usize,
    pub scenes: usize,
    pub words: usize,
}

impl Summary {
    /// What `Book::from_project` would hold with `min_status`, from a book
    /// of every scene: a chapter with no scene left is dropped.
    pub fn of(book: &Book, min_status: Option<DocumentStatus>) -> Self {
        let mut summary = Self::default();
        for chapter in &book.chapters {
            let kept = chapter.scenes.iter().filter(|s| min_status.is_none_or(|min| s.status >= min));
            let (scenes, words) = kept.fold((0, 0), |(n, w), s| (n + 1, w + s.words));
            if scenes > 0 {
                summary.chapters += 1;
                summary.scenes += scenes;
                summary.words += words;
            }
        }
        summary
    }
}

impl Summary {
    /// "12 chapters, 48 scenes, 84,210 words", with the chapters by the name
    /// of their level.
    pub fn text(&self, level: &Level) -> String {
        let plural = |n: usize, one: &str, many: &str| {
            format!("{} {}", crate::workspace::format_count(n), if n == 1 { one } else { many })
        };
        let one = level.lower();
        format!(
            "{}, {}, {}",
            plural(self.chapters, &one, &longhand_core::levels::plural(&one)),
            plural(self.scenes, "scene", "scenes"),
            plural(self.words, "word", "words")
        )
    }
}

/// The name an export gets: the title, without characters a file name
/// can't have, and the extension.
pub fn file_name(title: &str, extension: &str) -> String {
    let safe: String =
        title.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '\0') || c.is_control() { '-' } else { c }).collect();
    let safe = safe.trim().trim_start_matches('.');
    let stem = if safe.is_empty() { "Manuscript" } else { safe };
    if extension == project_archive::EXTENSION {
        return project_archive::archive_path(stem.into()).display().to_string();
    }
    format!("{stem}.{extension}")
}

/// `path` with `.extension` added, unless it already ends in it.
pub fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    if extension == project_archive::EXTENSION {
        return project_archive::archive_path(path);
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some(e) if e.eq_ignore_ascii_case(extension) => path,
        _ => {
            let mut name = path.file_name().unwrap_or_default().to_os_string();
            name.push(".");
            name.push(extension);
            path.with_file_name(name)
        }
    }
}

// ---- The dialog ------------------------------------------------------------

/// Close the open dialog and open the manual at `section`, the way a picker
/// hands F1 to the workspace.
pub(crate) fn help(section: &'static str, window: &mut Window, cx: &mut App) {
    window.close_dialog(cx);
    cx.set_global(crate::manual::HelpRequest(section));
    // The dialog gives focus back to where it was, in the workspace, a
    // frame later; the request waits there for the workspace's handler.
    window.defer(cx, |window, cx| window.dispatch_action(Box::new(crate::workspace::Help), cx));
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that would import GPUI's `test` attribute.
    use std::path::{Path, PathBuf};

    use longhand_core::export::Format;
    use super::{Summary, file_name, formats, media_type, with_extension};

    #[test]
    fn file_names_come_from_the_title() {
        assert_eq!(file_name("Harbour", "docx"), "Harbour.docx");
        assert_eq!(file_name("Either/Or: A Novel", "epub"), "Either-Or- A Novel.epub");
        assert_eq!(file_name("  ", "md"), "Manuscript.md");
        assert_eq!(file_name(".hidden", "md"), "hidden.md");
    }

    #[test]
    fn the_extension_is_added_when_missing() {
        assert_eq!(with_extension("/x/Harbour".into(), "docx"), PathBuf::from("/x/Harbour.docx"));
        assert_eq!(with_extension("/x/Harbour.DOCX".into(), "docx"), PathBuf::from("/x/Harbour.DOCX"));
        assert_eq!(with_extension("/x/Harbour v2.1".into(), "pdf"), PathBuf::from("/x/Harbour v2.1.pdf"));
    }

    #[test]
    fn cover_media_types_come_from_the_extension() {
        assert_eq!(media_type(Path::new("research/cover.JPG")), Some("image/jpeg"));
        assert_eq!(media_type(Path::new("cover.png")), Some("image/png"));
        assert_eq!(media_type(Path::new("cover.webp")), Some("image/webp"));
        assert_eq!(media_type(Path::new("cover.tiff")), None);
        assert_eq!(media_type(Path::new("cover")), None);
    }

    #[test]
    fn pdf_is_offered_with_the_feature() {
        assert_eq!(formats().contains(&Format::Pdf), cfg!(feature = "pdf"));
        assert_eq!(formats()[0], Format::Docx);
    }

    #[test]
    fn summaries_count_and_pluralize() {
        let summary = Summary { chapters: 12, scenes: 48, words: 84_210 };
        use longhand_core::levels::{Level, Levels};
        let level = Levels::default().chapter_level().clone();
        assert_eq!(summary.text(&level), "12 chapters, 48 scenes, 84,210 words");
        assert_eq!(Summary { chapters: 1, scenes: 1, words: 1 }.text(&level), "1 chapter, 1 scene, 1 word");
        let act = Level { name: "Act".into(), ..level };
        assert_eq!(summary.text(&act), "12 acts, 48 scenes, 84,210 words");
    }
}
