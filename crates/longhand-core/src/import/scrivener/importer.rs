//! The Scrivener importer: walks the binder, turning the Draft into
//! chapters and scenes and everything else into notes and research files,
//! and gathers the warnings for what it flattened, dropped or skipped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::binder::{self, Binder, Item, Kind};
use super::files::Files;
use super::map_status;
use super::names::{NOTES, Names, RESEARCH};
use crate::filename::safe_name;
use crate::import::rtf::Dropped;
use crate::import::{ImportPlan, PlannedChapter, PlannedFile, PlannedNote, PlannedScene, PlannedSection};

pub(super) mod documents;

use documents::{Doc, compose};

/// An item's title, or "Untitled".
fn title_of(item: &Item) -> String {
    if item.title.is_empty() { "Untitled".into() } else { item.title.clone() }
}

/// The levels above the chapter that the new novel has
/// ([`crate::levels::Levels::default`]): parts.
const UPPER_LEVELS: usize = 1;

/// How many levels of sections a folder at the top of the Draft has in it:
/// none for a chapter, one for a part that holds chapters.
fn levels_above(item: &Item) -> usize {
    if item.children.is_empty() || !item.children.iter().all(Item::is_container) {
        return 0;
    }
    1 + item.children.iter().map(levels_above).max().unwrap_or(0)
}

pub(super) struct Importer<'a> {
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
    /// Titles of the folders of parts flattened: deeper than the levels.
    flattened: Vec<String>,
    /// Folders inside chapters, flattened.
    sub_folders: usize,
    not_compiled: usize,
    unreadable: usize,
    draft_media: usize,
    missing_media: usize,
    trashed: usize,
}

impl<'a> Importer<'a> {
    pub(super) fn new(binder: &'a Binder, files: Files) -> Self {
        Self {
            binder,
            files,
            plan: ImportPlan::default(),
            names: Names::default(),
            dropped: Dropped::default(),
            draft_dir: None,
            draft_title: "Draft".into(),
            found_draft: false,
            flattened: Vec::new(),
            sub_folders: 0,
            not_compiled: 0,
            unreadable: 0,
            draft_media: 0,
            missing_media: 0,
            trashed: 0,
        }
    }

    pub(super) fn run(&mut self) {
        let binder = self.binder;
        for item in &binder.items {
            match item.kind {
                Kind::Draft if !self.found_draft => {
                    self.found_draft = true;
                    self.draft_title = title_of(item);
                    self.note(item, Path::new(""));
                    for child in &item.children {
                        self.top_level(child);
                    }
                }
                Kind::Trash => self.trashed += item.count() - 1,
                // The Research folder's contents go at the top of notes/
                // and research/, beside its own text.
                Kind::Research => {
                    self.note(item, Path::new(""));
                    for child in &item.children {
                        self.research(child, Path::new(""));
                    }
                }
                Kind::Draft | Kind::Folder | Kind::Text | Kind::Other => self.research(item, Path::new("")),
            }
        }
    }

    /// An item at the top of the Draft.
    fn top_level(&mut self, item: &Item) {
        if self.draft_media(item) {
            return;
        }
        if !item.is_container() {
            let doc = self.read(item);
            let scene = self.scene(item, doc, &mut Vec::new());
            self.plan.chapters.push(PlannedChapter { title: title_of(item), scenes: vec![scene] });
        } else if !item.children.is_empty() && item.children.iter().all(Item::is_container) {
            // A part. Its own text, if any, is a chapter of one scene
            // before its other chapters.
            let up = levels_above(item);
            let start = self.plan.chapters.len();
            let section = (up <= UPPER_LEVELS).then(|| {
                self.plan.sections.push(PlannedSection { title: title_of(item), up, chapters: start..start });
                self.plan.sections.len() - 1
            });
            if section.is_none() {
                self.flattened.push(title_of(item));
            }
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
            let end = self.plan.chapters.len();
            if let Some(section) = section.and_then(|ix| self.plan.sections.get_mut(ix)) {
                section.chapters.end = end;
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
        if self.draft_media(item) {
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

    /// The synopsis and notes of a folder or a media item in the Draft that
    /// makes no scene: kept as a note in a folder named like the Draft.
    fn loose_note(&mut self, item: &Item, doc: Doc) {
        if !doc.is_empty() {
            let dir = self.draft_dir();
            self.add_note(item, doc, &dir);
        }
    }

    /// An item's text, synopsis and notes as a note in the folder `dir` of
    /// notes/, if it has any.
    fn note(&mut self, item: &Item, dir: &Path) {
        let doc = self.read(item);
        self.add_note(item, doc, dir);
    }

    fn add_note(&mut self, item: &Item, doc: Doc, dir: &Path) {
        let text = compose(&doc.synopsis, &doc.prose, doc.notes.as_deref());
        if !text.is_empty() {
            let path = self.names.file(NOTES, dir, &safe_name(&title_of(item)), ".md");
            self.plan.notes.push(PlannedNote { path, text });
        }
    }

    /// If `item`, in the Draft, is an image or other file, copy it to
    /// research/, in a folder named like the Draft. Returns whether that is
    /// all there is to it, its notes included: one with documents under it
    /// is a chapter or a folder besides.
    fn draft_media(&mut self, item: &Item) -> bool {
        if item.kind != Kind::Other {
            return false;
        }
        self.draft_media += 1;
        let dir = self.draft_dir();
        self.copy(item, &dir);
        let only_media = item.children.is_empty();
        if only_media {
            let doc = self.read(item);
            self.loose_note(item, doc);
        }
        only_media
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
        }
        self.note(item, dir);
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

    pub(super) fn finish(mut self) -> ImportPlan {
        let mut warnings = Vec::new();
        if !self.found_draft {
            warnings.push("The project has no Draft folder, so there is no manuscript to import.".to_owned());
        }
        // A part of nothing but images has no chapters.
        self.plan.sections.retain(|s| !s.chapters.is_empty());
        if !self.flattened.is_empty() {
            let n = self.flattened.len();
            let mut titles: Vec<String> = self.flattened.iter().take(5).map(|t| format!("“{t}”")).collect();
            if n > 5 {
                titles.push("…".into());
            }
            warnings.push(format!(
                "{} of parts {} flattened, since a new novel has only parts above its chapters; {} lost: {}.",
                count(n, "folder", "folders"),
                if n == 1 { "was" } else { "were" },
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
