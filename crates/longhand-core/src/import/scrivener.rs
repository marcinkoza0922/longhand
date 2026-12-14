//! Scrivener import (`docs/design/import-export/import.md`): a `.scriv`
//! folder (Scrivener 3, `Files/Data/<UUID>/`, or 2, `Files/Docs/<n>.rtf`)
//! to an [`ImportPlan`].
//!
//! The Draft folder becomes the manuscript:
//!
//! - each top-level folder, or text with children, is a chapter; its own
//!   text, if any, is its first scene;
//! - its texts are scenes, deeper levels flattened into it in order. A
//!   sub-folder's title is kept as `scrivener_folder` on the first scene
//!   from it, since a heading would be exported;
//! - each top-level text with no children is a chapter of one scene;
//! - folders that hold only folders (parts) are flattened, their titles
//!   lost, with a warning: structure has no parts yet.
//!
//! The Research folder, and any other top-level item outside the Draft
//! and the Trash: texts become notes, other files (images, PDFs) are
//! copied to `research/`, both keeping the folder tree. The Trash is
//! skipped.
//!
//! Per scene: synopsis → `synopsis`; status → `status` when it is one of
//! ours or one of Scrivener's defaults (`map_status`), else
//! `scrivener_status`; label → `label`; not included in compile →
//! `compile: false`; the document's notes → the scene's notes.

mod binder;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use self::binder::{Binder, Item, Kind};
use super::rtf::{self, Dropped};
use super::{ImportPlan, PlannedChapter, PlannedFile, PlannedNote, PlannedScene};
use crate::scene::SceneStatus;
use crate::{Error, Result};

/// The project's title: the `.scriv` folder's name without the extension.
pub fn title(scriv: &Path) -> String {
    scriv.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Imported".into())
}

/// Read the `.scriv` folder at `scriv` into a plan. `scriv` may also be
/// the `.scrivx` file inside it.
pub fn plan(scriv: &Path) -> Result<ImportPlan> {
    let (root, scrivx) = find_scrivx(scriv)?;
    let bytes = std::fs::read(&scrivx).map_err(|e| Error::io(&scrivx, e))?;
    let binder = Binder::parse(&rtf::decode_text(&bytes)).map_err(|message| Error::parse(&scrivx, message))?;
    let files = Files::new(&root, &binder);
    let mut importer = Importer::new(&binder, files);
    importer.run();
    Ok(importer.finish())
}

/// The `.scrivx` of a `.scriv` folder: the one named like the folder, or
/// the only one there. Returns the folder and the file.
fn find_scrivx(scriv: &Path) -> Result<(PathBuf, PathBuf)> {
    let is_scrivx = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("scrivx"));
    if scriv.is_file() && is_scrivx(scriv) {
        let root = scriv.parent().unwrap_or(Path::new(".")).to_path_buf();
        return Ok((root, scriv.to_path_buf()));
    }
    let entries = std::fs::read_dir(scriv).map_err(|e| Error::io(scriv, e))?;
    let mut found: Vec<PathBuf> =
        entries.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && is_scrivx(p)).collect();
    found.sort();
    let stem = title(scriv);
    let chosen = match found.iter().find(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() == stem)) {
        Some(p) => p.clone(),
        None if found.len() == 1 => found.remove(0),
        None if found.is_empty() => {
            return Err(Error::Invalid(format!(
                "{} has no .scrivx file: it isn't a Scrivener project",
                scriv.display()
            )));
        }
        None => {
            return Err(Error::Invalid(format!(
                "{} has several .scrivx files, and none is named like the folder",
                scriv.display()
            )));
        }
    };
    Ok((scriv.to_path_buf(), chosen))
}

/// Our status for a Scrivener status name, case-insensitive: ours by name,
/// and Scrivener's default list.
///
/// | Scrivener                  | Longhand  |
/// |----------------------------|-----------|
/// | To Do                      | `idea`    |
/// | In Progress, First Draft   | `draft`   |
/// | Revised Draft              | `revised` |
/// | Final Draft, Done          | `final`   |
pub(crate) fn map_status(name: &str) -> Option<SceneStatus> {
    Some(match name.trim().to_lowercase().as_str() {
        "idea" | "to do" | "todo" => SceneStatus::Idea,
        "outline" => SceneStatus::Outline,
        "draft" | "first draft" | "in progress" => SceneStatus::Draft,
        "revised" | "revised draft" => SceneStatus::Revised,
        "final" | "final draft" | "done" => SceneStatus::Final,
        _ => return None,
    })
}

/// Where the project keeps its documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// Scrivener 3: `Files/Data/<UUID>/content.rtf`, `synopsis.txt`,
    /// `notes.rtf`, `content.comments`, `content.<ext>`.
    Data,
    /// Scrivener 2 and earlier: `Files/Docs/<ID>.rtf`, `<ID>_synopsis.txt`,
    /// `<ID>_notes.rtf`, `<ID>.links` or `<ID>.comments`, `<ID>.<ext>`.
    Docs,
}

/// The files of one binder item. Missing ones are `None`: an empty
/// document has no file.
#[derive(Debug, Default)]
struct ItemFiles {
    content: Option<PathBuf>,
    synopsis: Option<PathBuf>,
    notes: Option<PathBuf>,
    /// The comments and linked footnotes beside the text.
    comments: Option<PathBuf>,
    /// A media file: an image, a PDF.
    media: Option<PathBuf>,
}

/// Finds each item's files.
struct Files {
    layout: Layout,
    data: PathBuf,
    docs: PathBuf,
    /// `Files/Docs` listed once: file names by the ID they start with.
    docs_listing: HashMap<String, Vec<String>>,
}

impl Files {
    /// Pick the layout from the ids the binder has and the files that
    /// exist: Scrivener 2.x projects have UUIDs too, but keep their files
    /// under their numbers.
    fn new(root: &Path, binder: &Binder) -> Self {
        let data = root.join("Files").join("Data");
        let docs = root.join("Files").join("Docs");
        let mut docs_listing: HashMap<String, Vec<String>> = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&docs) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().into_owned();
                let id: String = name.chars().take_while(|c| c.is_ascii_digit()).collect();
                if !id.is_empty() {
                    docs_listing.entry(id).or_default().push(name);
                }
            }
        }
        for names in docs_listing.values_mut() {
            names.sort();
        }
        let (mut data_hits, mut docs_hits, mut uuids, mut ids) = (0, 0, 0, 0);
        let mut stack: Vec<&Item> = binder.items.iter().collect();
        while let Some(item) = stack.pop() {
            if let Some(uuid) = item.uuid.as_deref().filter(|u| is_safe_id(u)) {
                uuids += 1;
                data_hits += usize::from(data.join(uuid).is_dir());
            }
            if let Some(id) = item.id.as_deref().filter(|i| is_safe_id(i)) {
                ids += 1;
                docs_hits += usize::from(docs_listing.contains_key(id));
            }
            stack.extend(&item.children);
        }
        let layout = if data_hits != docs_hits {
            if data_hits > docs_hits { Layout::Data } else { Layout::Docs }
        } else if data.is_dir() || ids == 0 || (uuids > 0 && !docs.is_dir()) {
            // No document has a file: go by the folders and ids there are.
            Layout::Data
        } else {
            Layout::Docs
        };
        Self { layout, data, docs, docs_listing }
    }

    fn of(&self, item: &Item) -> ItemFiles {
        // The extension the binder records, for a media item's file.
        let ext = item.file_extension.as_deref().filter(|e| is_safe_extension(e) && !e.eq_ignore_ascii_case("rtf"));
        let is_media = item.kind == Kind::Other;
        match self.layout {
            Layout::Data => {
                let Some(uuid) = item.uuid.as_deref().filter(|u| is_safe_id(u)) else { return ItemFiles::default() };
                let dir = self.data.join(uuid);
                let existing = |name: &str| Some(dir.join(name)).filter(|p| p.is_file());
                // `content.<ext>`; if the binder doesn't say which, the one
                // there is.
                let media = || {
                    ext.and_then(|e| existing(&format!("content.{e}"))).or_else(|| {
                        let mut names: Vec<String> = std::fs::read_dir(&dir)
                            .into_iter()
                            .flatten()
                            .filter_map(|e| e.ok())
                            .map(|e| e.file_name().to_string_lossy().into_owned())
                            .filter(|n| n.strip_prefix("content.").is_some_and(is_media_extension))
                            .collect();
                        names.sort();
                        names.first().and_then(|n| existing(n))
                    })
                };
                ItemFiles {
                    content: existing("content.rtf").or_else(|| existing("content.rtfd/TXT.rtf")),
                    synopsis: existing("synopsis.txt"),
                    notes: existing("notes.rtf").or_else(|| existing("notes.rtfd/TXT.rtf")),
                    comments: existing("content.comments"),
                    media: if is_media { media() } else { None },
                }
            }
            Layout::Docs => {
                let Some(id) = item.id.as_deref().filter(|i| is_safe_id(i)) else { return ItemFiles::default() };
                let Some(names) = self.docs_listing.get(id) else { return ItemFiles::default() };
                let existing = |name: &str| Some(self.docs.join(name)).filter(|p| p.is_file());
                let media = || {
                    ext.and_then(|e| existing(&format!("{id}.{e}"))).or_else(|| {
                        names
                            .iter()
                            .filter(|n| {
                                n.strip_prefix(id).and_then(|r| r.strip_prefix('.')).is_some_and(is_media_extension)
                            })
                            .find_map(|n| existing(n))
                    })
                };
                ItemFiles {
                    content: existing(&format!("{id}.rtf")).or_else(|| existing(&format!("{id}.rtfd/TXT.rtf"))),
                    synopsis: existing(&format!("{id}_synopsis.txt")),
                    notes: existing(&format!("{id}_notes.rtf")),
                    comments: existing(&format!("{id}.comments")).or_else(|| existing(&format!("{id}.links"))),
                    media: if is_media { media() } else { None },
                }
            }
        }
    }
}

/// A UUID or numeric ID that is safe to use in a path.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn is_safe_extension(ext: &str) -> bool {
    !ext.is_empty() && ext.len() <= 16 && ext.chars().all(|c| c.is_ascii_alphanumeric())
}

/// An extension of a media file, not of one of Scrivener's own files.
fn is_media_extension(ext: &str) -> bool {
    is_safe_extension(ext)
        && !["rtf", "rtfd", "comments", "links", "styles", "txt", "checksum"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
}

/// A document's text, read and converted.
#[derive(Debug, Default)]
struct Doc {
    prose: String,
    synopsis: String,
    notes: Option<String>,
}

impl Doc {
    fn has_prose(&self) -> bool {
        !self.prose.trim().is_empty()
    }
}

/// Unique paths, for notes and research files. Folders are claimed in
/// both, so their trees stay parallel.
#[derive(Default)]
struct Names {
    taken: HashSet<String>,
}

impl Names {
    /// `dir/stem.ext`, or `dir/stem 2.ext`… if taken (case-insensitive).
    /// `ext` includes its dot, or is empty.
    fn file(&mut self, space: char, dir: &Path, stem: &str, ext: &str) -> PathBuf {
        (1..)
            .map(|n| dir.join(if n == 1 { format!("{stem}{ext}") } else { format!("{stem} {n}{ext}") }))
            .find(|path| self.taken.insert(Self::key(space, path)))
            .unwrap_or_default()
    }

    fn dir(&mut self, parent: &Path, name: &str) -> PathBuf {
        (1..)
            .map(|n| parent.join(if n == 1 { name.to_owned() } else { format!("{name} {n}") }))
            .find(|path| {
                let (notes, research) = (Self::key(NOTES, path), Self::key(RESEARCH, path));
                if self.taken.contains(&notes) || self.taken.contains(&research) {
                    return false;
                }
                self.taken.insert(notes);
                self.taken.insert(research);
                true
            })
            .unwrap_or_default()
    }

    fn key(space: char, path: &Path) -> String {
        format!("{space}:{}", path.to_string_lossy().to_lowercase())
    }
}

const NOTES: char = 'n';
const RESEARCH: char = 'r';

/// A title as a file name: no path separators or characters Windows
/// refuses, no leading dot, not too long; "Untitled" if nothing is left.
fn safe_name(title: &str) -> String {
    let replaced: String =
        title
            .chars()
            .map(|c| {
                if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                    '-'
                } else {
                    c
                }
            })
            .collect();
    let mut name: String = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    name = name.trim_start_matches(['.', ' ']).trim_end_matches(['.', ' ']).to_owned();
    if name.chars().count() > 100 {
        name = name.chars().take(100).collect::<String>().trim_end_matches(['.', ' ']).to_owned();
    }
    if name.is_empty() {
        return "Untitled".into();
    }
    let reserved = ["con", "prn", "aux", "nul"];
    let lower = name.to_lowercase();
    let device = lower.len() == 4
        && (lower.starts_with("com") || lower.starts_with("lpt"))
        && lower.as_bytes()[3].is_ascii_digit();
    if reserved.contains(&lower.as_str()) || device {
        name.push('_');
    }
    name
}

/// An item's title, or "Untitled".
fn title_of(item: &Item) -> String {
    if item.title.is_empty() { "Untitled".into() } else { item.title.clone() }
}

struct Importer<'a> {
    binder: &'a Binder,
    files: Files,
    plan: ImportPlan,
    names: Names,
    dropped: Dropped,
    /// Where loose notes and media from the Draft go: a folder named like
    /// the Draft, claimed when first needed.
    draft_dir: Option<PathBuf>,
    draft_title: String,
    found_draft: bool,
    /// Titles of the parts flattened.
    parts: Vec<String>,
    /// Folders inside chapters, flattened.
    sub_folders: usize,
    not_compiled: usize,
    unreadable: usize,
    draft_media: usize,
    missing_media: usize,
    trashed: usize,
}

impl<'a> Importer<'a> {
    fn new(binder: &'a Binder, files: Files) -> Self {
        Self {
            binder,
            files,
            plan: ImportPlan::default(),
            names: Names::default(),
            dropped: Dropped::default(),
            draft_dir: None,
            draft_title: "Draft".into(),
            found_draft: false,
            parts: Vec::new(),
            sub_folders: 0,
            not_compiled: 0,
            unreadable: 0,
            draft_media: 0,
            missing_media: 0,
            trashed: 0,
        }
    }

    fn run(&mut self) {
        let binder = self.binder;
        for item in &binder.items {
            match item.kind {
                Kind::Draft if !self.found_draft => {
                    self.found_draft = true;
                    self.draft_title = title_of(item);
                    for child in &item.children {
                        self.top_level(child);
                    }
                }
                Kind::Trash => self.trashed += item.count() - 1,
                // The Research folder's contents go at the top of notes/
                // and research/.
                Kind::Research => {
                    for child in &item.children {
                        self.research(child, Path::new(""));
                    }
                }
                _ => self.research(item, Path::new("")),
            }
        }
    }

    /// An item at the top of the Draft.
    fn top_level(&mut self, item: &Item) {
        if item.kind == Kind::Other && item.children.is_empty() {
            self.draft_media(item);
        } else if !item.is_container() {
            let doc = self.read(item);
            let scene = self.scene(item, doc, &mut Vec::new());
            self.plan.chapters.push(PlannedChapter { title: title_of(item), scenes: vec![scene] });
        } else if !item.children.is_empty() && item.children.iter().all(Item::is_container) {
            // A part: its chapters stand on their own. Its own text, if any,
            // is a chapter of one scene before them.
            self.parts.push(title_of(item));
            let doc = self.read(item);
            if doc.has_prose() {
                let scene = self.scene(item, doc, &mut Vec::new());
                self.plan.chapters.push(PlannedChapter { title: title_of(item), scenes: vec![scene] });
            } else {
                self.loose_note(item, doc);
            }
            for child in &item.children {
                self.top_level(child);
            }
        } else {
            self.chapter(item);
        }
    }

    fn chapter(&mut self, item: &Item) {
        let mut scenes = Vec::new();
        let doc = self.read(item);
        if doc.has_prose() {
            scenes.push(self.scene(item, doc, &mut Vec::new()));
        } else {
            self.loose_note(item, doc);
        }
        let mut folders = Vec::new();
        for child in &item.children {
            self.flatten(child, &mut scenes, &mut folders);
        }
        self.plan.chapters.push(PlannedChapter { title: title_of(item), scenes });
    }

    /// An item inside a chapter: a scene, or a sub-folder whose scenes join
    /// the chapter's in order. `folders` holds the titles of the folders
    /// entered since the last scene, for that scene's `scrivener_folder`.
    fn flatten(&mut self, item: &Item, scenes: &mut Vec<PlannedScene>, folders: &mut Vec<String>) {
        if item.kind == Kind::Other && item.children.is_empty() {
            self.draft_media(item);
            return;
        }
        let doc = self.read(item);
        if !item.is_container() {
            scenes.push(self.scene(item, doc, folders));
            return;
        }
        self.sub_folders += 1;
        folders.push(title_of(item));
        let before = scenes.len();
        if doc.has_prose() {
            scenes.push(self.scene(item, doc, folders));
        } else {
            self.loose_note(item, doc);
        }
        for child in &item.children {
            self.flatten(child, scenes, folders);
        }
        if scenes.len() == before {
            // An empty folder: its title has no scene to go on.
            folders.pop();
        }
    }

    /// A scene from a document, with its metadata.
    fn scene(&mut self, item: &Item, doc: Doc, folders: &mut Vec<String>) -> PlannedScene {
        let mut extra = BTreeMap::new();
        if let Some(label) = self.binder.label(item) {
            extra.insert("label".to_owned(), label.into());
        }
        let mut status = None;
        if let Some(name) = self.binder.status(item) {
            status = map_status(name);
            if status.is_none() {
                extra.insert("scrivener_status".to_owned(), name.into());
            }
        }
        if !item.include_in_compile {
            extra.insert("compile".to_owned(), false.into());
            self.not_compiled += 1;
        }
        if !folders.is_empty() {
            extra.insert("scrivener_folder".to_owned(), folders.join(" / ").into());
            folders.clear();
        }
        PlannedScene {
            title: title_of(item),
            prose: doc.prose,
            synopsis: doc.synopsis,
            status,
            extra,
            notes: doc.notes,
        }
    }

    /// A folder's synopsis and notes, when its text is empty and makes no
    /// scene: kept as a note in a folder named like the Draft.
    fn loose_note(&mut self, item: &Item, doc: Doc) {
        let text = compose(&doc.synopsis, "", doc.notes.as_deref());
        if text.is_empty() {
            return;
        }
        let dir = self.draft_dir();
        let path = self.names.file(NOTES, &dir, &safe_name(&title_of(item)), ".md");
        self.plan.notes.push(PlannedNote { path, text });
    }

    /// An image or other file in the Draft: copied to research/, in a
    /// folder named like the Draft.
    fn draft_media(&mut self, item: &Item) {
        self.draft_media += 1;
        let dir = self.draft_dir();
        self.copy(item, &dir);
    }

    fn draft_dir(&mut self) -> PathBuf {
        if self.draft_dir.is_none() {
            let name = safe_name(&self.draft_title);
            self.draft_dir = Some(self.names.dir(Path::new(""), &name));
        }
        self.draft_dir.clone().unwrap_or_default()
    }

    /// An item outside the Draft, in the folder `dir` of notes/ and
    /// research/.
    fn research(&mut self, item: &Item, dir: &Path) {
        if item.kind == Kind::Other {
            self.copy(item, dir);
        } else {
            let doc = self.read(item);
            let text = compose(&doc.synopsis, &doc.prose, doc.notes.as_deref());
            if !text.is_empty() {
                let path = self.names.file(NOTES, dir, &safe_name(&title_of(item)), ".md");
                self.plan.notes.push(PlannedNote { path, text });
            }
        }
        if !item.children.is_empty() {
            let sub = self.names.dir(dir, &safe_name(&title_of(item)));
            for child in &item.children {
                self.research(child, &sub);
            }
        }
    }

    /// Copy a media item's file into research/`dir`, named after its title.
    fn copy(&mut self, item: &Item, dir: &Path) {
        let Some(source) = self.files.of(item).media else {
            self.missing_media += 1;
            return;
        };
        let ext = source.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let dest = self.names.file(RESEARCH, dir, &safe_name(&title_of(item)), &ext);
        self.plan.research.push(PlannedFile { source, dest });
    }

    /// Read an item's text, synopsis and notes. A missing file is empty.
    fn read(&mut self, item: &Item) -> Doc {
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

    fn finish(mut self) -> ImportPlan {
        let mut warnings = Vec::new();
        if !self.found_draft {
            warnings.push("The project has no Draft folder, so there is no manuscript to import.".to_owned());
        }
        if !self.parts.is_empty() {
            let n = self.parts.len();
            let mut titles: Vec<String> = self.parts.iter().take(5).map(|t| format!("“{t}”")).collect();
            if n > 5 {
                titles.push("…".into());
            }
            warnings.push(format!(
                "{} flattened, since Longhand has no parts yet; {} lost: {}.",
                count(n, "part was", "parts were"),
                if n == 1 { "its title is" } else { "their titles are" },
                titles.join(", ")
            ));
        }
        if self.sub_folders > 0 {
            let n = self.sub_folders;
            warnings.push(format!(
                "{} inside chapters {} flattened into them; each title is kept as scrivener_folder on its first scene.",
                count(n, "folder", "folders"),
                if n == 1 { "was" } else { "were" }
            ));
        }
        if self.not_compiled > 0 {
            let n = self.not_compiled;
            warnings.push(format!(
                "{} included in Scrivener's compile; {} marked compile: false.",
                count(n, "document isn't", "documents aren't"),
                if n == 1 { "it's" } else { "they're" }
            ));
        }
        warnings.extend(self.dropped.warnings().into_iter().map(|w| format!("{w} (not imported yet).")));
        if self.draft_media > 0 {
            let n = self.draft_media;
            warnings.push(format!(
                "{} in the Draft {} copied to research/.",
                count(n, "image or other file", "images or other files"),
                if n == 1 { "was" } else { "were" }
            ));
        }
        if self.missing_media > 0 {
            warnings.push(format!(
                "{}, and {} skipped.",
                count(self.missing_media, "image or other file is missing", "images or other files are missing"),
                if self.missing_media == 1 { "was" } else { "were" }
            ));
        }
        if self.unreadable > 0 {
            warnings.push(format!(
                "{} couldn't be read, and {} imported empty.",
                count(self.unreadable, "file", "files"),
                if self.unreadable == 1 { "its document was" } else { "their documents were" }
            ));
        }
        if self.binder.too_deep {
            warnings.push(format!(
                "The binder is nested more than {} levels deep; the deeper items were skipped.",
                binder::MAX_DEPTH
            ));
        }
        if self.trashed > 0 {
            warnings.push(format!("The Trash ({}) was skipped.", count(self.trashed, "item", "items")));
        }
        self.plan.warnings = warnings;
        self.plan
    }
}

/// "1 part", "3 parts".
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A note's text: the synopsis, the text, and the document's notes under a
/// heading; empty if all are.
fn compose(synopsis: &str, prose: &str, notes: Option<&str>) -> String {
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
fn count_comments(bytes: &[u8]) -> Option<(usize, usize)> {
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
