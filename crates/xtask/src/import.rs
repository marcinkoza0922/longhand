//! `cargo xtask shot --import SOURCE`: what the app imports, without its
//! file dialog (the app reads `LONGHAND_IMPORT`). SOURCE is a `.scriv`
//! folder (the Scrivener preview, on the welcome screen), a manuscript file
//! (the split view, in the sample project), or an eight-chapter generated
//! manuscript as Markdown, DOCX or ODT via the app's own exporters.

use std::fs;
use std::path::{Path, PathBuf};

use longhand_core::Project;
use longhand_core::export::{self, Contact, ManuscriptOptions};
use longhand_core::manuscript::{Book, BookOptions};

use crate::Result;

/// The file or folder to import for `spec`, writing a sample under `out`
/// if it names one.
pub fn source(spec: &str, out: &Path) -> Result<PathBuf> {
    match spec {
        "sample-md" => sample(out, Sample::Markdown),
        "sample-docx" => sample(out, Sample::Docx),
        "sample-odt" => sample(out, Sample::Odt),
        path => Ok(Path::new(path).canonicalize().map_err(|e| format!("--import {path}: {e}"))?),
    }
}

/// Whether the app imports `path` as a new project (on the welcome screen).
pub fn is_scrivener(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("scriv") || e.eq_ignore_ascii_case("scrivx"))
}

const CHAPTERS: &[(&str, &[&str])] = &[
    ("The Harbour", &["Arrival", "The Harbourmaster", "Lamps"]),
    ("Tide Tables", &["Morning", "The Ledger"]),
    ("The Admiralty", &["Waiting Rooms", "The Audience", "Stairs", "Outside"]),
    ("Salt", &["The Warehouse", "Night Work"]),
    ("The Letter", &["Ink", "Seal", "Delivery"]),
    ("Weather", &["Squall", "After"]),
    ("The Summer House", &["1157", "Return", "Keys"]),
    ("Departure", &["Dawn", "The Quay"]),
];

const SENTENCES: &[&str] = &[
    "The ship came in on the evening tide, low in the water and quiet.",
    "Mara counted the lamps along the quay and lost count twice.",
    "Somewhere behind the warehouses a bell rang for the change of watch.",
    "*Not yet*, she told herself, and kept walking.",
    "Hale had written the letter in a hand that leaned forward, as if in a hurry.",
    "The harbourmaster's ledger smelled of tar and old rain.",
    "Nobody at the Admiralty would say who had sent for her.",
    "Gulls argued over something on the slipway.",
    "She folded the map along its old creases and put it away.",
    "The wind came round to the west before midnight.",
];

/// The `n`th of [`SENTENCES`], going round.
fn sentence(n: usize) -> &'static str {
    SENTENCES.iter().cycle().nth(n).copied().unwrap_or_default()
}

enum Sample {
    Markdown,
    Docx,
    Odt,
}

/// A manuscript of [`CHAPTERS`] from a throwaway project.
fn sample(out: &Path, format: Sample) -> Result<PathBuf> {
    let dir = out.join("import-sample");
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    let mut project = Project::create(dir.join("project"), "Harbour")?;
    let first_chapter = project.chapters().next().ok_or("a new project has a chapter")?;
    let first = first_chapter.id.clone();
    let untitled = project.structure.documents().next().ok_or("a new project has a scene")?.clone();
    let mut n = 0;
    for (ix, (title, document_titles)) in CHAPTERS.iter().enumerate() {
        let chapter = if ix == 0 {
            project.rename_section(&first, title)?;
            first.clone()
        } else {
            project.create_chapter(title)?
        };
        for (at, document_title) in document_titles.iter().enumerate() {
            let paragraphs: Vec<String> = (0..4 + (n % 3))
                .map(|p| (0..3).map(|s| sentence(n + p * 3 + s)).collect::<Vec<_>>().join(" "))
                .collect();
            let prose = paragraphs.join("\n\n");
            if n == 0 {
                // Reuse the new project's first document.
                project.rename_document(&untitled, document_title)?;
                project.save_document_prose(&untitled, &prose)?;
            } else {
                project.insert_document_with(&chapter, at, document_title, &prose, |_| {})?;
            }
            n += 1;
        }
    }
    let book = Book::from_project(&project, None, &BookOptions::default())?;
    let contact = Contact { legal_name: "Margaret Hale".into(), lines: vec!["1 Quay Street, Calder".into()] };
    let options = ManuscriptOptions { contact, ..Default::default() };
    let (name, bytes) = match format {
        Sample::Docx => ("Draft.docx", export::docx(&book, &options)?),
        Sample::Odt => ("Draft.odt", export::odt(&book, &options)?),
        Sample::Markdown => ("Draft.md", export::markdown(&book).into_bytes()),
    };
    let path = dir.join(name);
    fs::write(&path, bytes)?;
    Ok(path.canonicalize()?)
}

#[cfg(test)]
mod tests {
    use longhand_core::import::split;

    use super::*;

    #[test]
    fn the_samples_split_into_their_chapters() {
        let dir = tempfile::tempdir().unwrap();
        let scenes: usize = CHAPTERS.iter().map(|(_, scenes)| scenes.len()).sum();
        let md = source("sample-md", dir.path()).unwrap();
        let doc = split::read_markdown(&fs::read_to_string(&md).unwrap());
        let plan = split::split(&doc, &split::guess_rules(&doc));
        assert_eq!(plan.chapters.len(), CHAPTERS.len());
        assert_eq!(plan.scene_count(), scenes);

        let docx = source("sample-docx", dir.path()).unwrap();
        let word = longhand_core::import::docx::read(&fs::read(&docx).unwrap()).unwrap();
        let odt = source("sample-odt", dir.path()).unwrap();
        let writer = longhand_core::import::odt::read(&fs::read(&odt).unwrap()).unwrap();
        for doc in [word, writer] {
            let plan = split::split(&doc, &split::guess_rules(&doc));
            assert_eq!(plan.chapters.len(), CHAPTERS.len(), "generated cover omitted");
            assert_eq!(plan.scene_count(), scenes);
        }
        assert!(is_scrivener(Path::new("Harbour.scriv")) && !is_scrivener(&docx) && !is_scrivener(&odt));
    }
}
