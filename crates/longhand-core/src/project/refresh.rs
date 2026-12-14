//! Picking up changes made to the project folder by someone else: an
//! agent, a text editor, git (`docs/design/agents/conflicts.md`).
//!
//! [`Project::refresh`] has to be cheap: the MCP server calls it before
//! every tool call. It lists the project's folders and stats every file,
//! but reads only files whose stat (modification time, length, inode)
//! changed since the last refresh, and then compares what it read with
//! what's in memory, so Longhand's own writes, which change the stat but
//! not the content, count as no change.
//!
//! - Scenes and entity sheets compare as text with what Longhand would
//!   write ([`crate::document::Document::to_text`], which keeps the
//!   frontmatter as read), annotations and calendar files with what was
//!   last read or written; other TOML files (`longhand.toml`,
//!   `structure.toml`, entity types, events, facts, threads) compare by
//!   value, so a reformatted file is not a change.
//! - A file whose modification time is within [`RACY`] of now isn't
//!   trusted to be unchanged next time (a second write in the same tick
//!   could keep its stat), and is read again.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::{
    ANNOTATIONS_DIR, EntityFile, EntityMeta, EntityType, FORMAT_VERSION, MANIFEST_FILE, Manifest, Problem,
    SCENES_DIR, STRUCTURE_FILE, SceneAnnotations, SceneFile, SceneMeta, Structure, entity, files_with_extension,
    markdown_files,
};
use super::story::{Stored, parse_record, same_value};
use crate::story::calendar::{CALENDARS_DIR, Calendar};
use crate::story::records::{Event, Fact, Thread};
use crate::{Error, Project, Slug};

/// What [`Project::refresh`] found changed on disk. Each set holds ids that
/// were added, changed or removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternalChanges {
    /// Scene files (frontmatter or prose).
    pub scenes: BTreeSet<Slug>,
    /// Scenes whose annotations file changed.
    pub annotations: BTreeSet<Slug>,
    pub entities: BTreeSet<Slug>,
    pub entity_types: BTreeSet<Slug>,
    /// `manuscript/structure.toml`.
    pub structure: bool,
    /// `longhand.toml`.
    pub manifest: bool,
    /// Anything under `proposals/`.
    pub proposals: bool,
    pub calendars: BTreeSet<Slug>,
    pub events: BTreeSet<Slug>,
    pub facts: BTreeSet<Slug>,
    pub threads: BTreeSet<Slug>,
}

impl ExternalChanges {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// How recently modified a file may be for its stat to be trusted.
const RACY: Duration = Duration::from_secs(2);

/// What a file looked like when last seen, to tell whether to read it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stat {
    modified: Option<SystemTime>,
    len: u64,
    /// The file's inode: an atomic write (a rename) always makes a new one.
    inode: u64,
}

impl Stat {
    fn of(meta: &fs::Metadata) -> Self {
        #[cfg(unix)]
        let inode = std::os::unix::fs::MetadataExt::ino(meta);
        #[cfg(not(unix))]
        let inode = 0;
        Self { modified: meta.modified().ok(), len: meta.len(), inode }
    }

    /// Whether a later write could leave this stat as it is.
    fn is_racy(&self) -> bool {
        let now = SystemTime::now();
        self.modified.is_none_or(|t| !now.duration_since(t).is_ok_and(|age| age >= RACY))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    /// Its stat is as last seen: not read.
    Same,
    /// New, or its stat changed: read it.
    Changed,
    /// Not there (any more).
    Missing,
}

/// The stat of every project file as last seen by [`Project::refresh`].
#[derive(Debug, Default)]
pub(super) struct DiskCache {
    stats: HashMap<PathBuf, Stat>,
    /// Paths checked in this refresh; the others are forgotten at its end.
    visited: HashSet<PathBuf>,
    /// Every file under `proposals/`; `None` before the first refresh.
    proposals: Option<BTreeMap<PathBuf, Stat>>,
}

impl DiskCache {
    fn check(&mut self, path: &Path) -> Seen {
        self.visited.insert(path.to_path_buf());
        match fs::metadata(path) {
            Ok(meta) if meta.is_file() => {
                let stat = Stat::of(&meta);
                if self.stats.get(path) == Some(&stat) {
                    return Seen::Same;
                }
                if stat.is_racy() {
                    self.stats.remove(path);
                } else {
                    self.stats.insert(path.to_path_buf(), stat);
                }
                Seen::Changed
            }
            _ => {
                self.stats.remove(path);
                Seen::Missing
            }
        }
    }

    fn finish(&mut self) {
        let visited = std::mem::take(&mut self.visited);
        self.stats.retain(|path, _| visited.contains(path));
    }

    /// Whether anything under `dir` was added, changed or removed.
    fn proposals_changed(&mut self, dir: &Path) -> bool {
        let mut now = BTreeMap::new();
        walk_files(dir, &mut now);
        let changed = match &self.proposals {
            None => !now.is_empty(),
            Some(before) => before != &now,
        };
        self.proposals = Some(now);
        changed
    }
}

/// Every file under `dir` but hidden ones (temp files, swap files), with its stat.
fn walk_files(dir: &Path, out: &mut BTreeMap<PathBuf, Stat>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        match entry.metadata() {
            Ok(meta) if meta.is_dir() => walk_files(&path, out),
            Ok(meta) => {
                out.insert(path, Stat::of(&meta));
            }
            Err(_) => {}
        }
    }
}

/// Whether two values would write the same TOML.
fn same_toml<T: serde::Serialize>(a: &T, b: &T) -> bool {
    match (toml::Value::try_from(a), toml::Value::try_from(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

impl Project {
    /// Re-read every project file whose content differs from what Longhand
    /// last read or wrote, replacing what's in memory, and say what
    /// changed. Longhand's own writes don't count. Files that no longer
    /// parse are reported in [`Self::problems`] (replacing what was
    /// reported for them before) and the old version is kept in memory.
    ///
    /// - A scene whose prose changed has its annotations re-attached to the
    ///   new prose by fuzzy matching, as [`Self::reload_scene`] does.
    /// - A missing `longhand.toml` or `structure.toml` is left alone (a
    ///   checkout in progress, say); the version in memory stays.
    /// - Anything under `proposals/` changing only sets
    ///   [`ExternalChanges::proposals`]: proposals aren't kept in memory.
    ///
    /// The app calls this when the folder watcher fires; the MCP
    /// server before every tool call. Neither has unsaved state in
    /// `Project`: the app compares the result with its open editor
    /// (`docs/design/agents/conflicts.md`).
    pub fn refresh(&mut self) -> ExternalChanges {
        let mut changes = ExternalChanges::default();
        let default_calendar = self.manifest.timeline.calendar.clone();
        self.refresh_manifest(&mut changes);
        self.refresh_structure(&mut changes);
        let touched = self.refresh_scenes(&mut changes);
        self.refresh_annotation_files(&touched, &mut changes);
        let types = self.refresh_entity_types(&mut changes);
        if self.refresh_entities(&types, &mut changes) {
            self.rebuild_mentions();
        }
        self.refresh_calendars(&mut changes);
        if !changes.calendars.is_empty() || self.manifest.timeline.calendar != default_calendar {
            self.rebuild_calendars();
        }
        changes.events = self.refresh_records::<Event>();
        changes.facts = self.refresh_records::<Fact>();
        changes.threads = self.refresh_records::<Thread>();
        changes.proposals = self.disk.proposals_changed(&self.root.join(crate::proposal::PROPOSALS_DIR));
        self.disk.finish();
        changes
    }

    /// Replace what [`Self::problems`] says about `path`.
    fn replace_problems(&mut self, path: &Path, problems: impl IntoIterator<Item = Problem>) {
        self.problems.retain(|p| p.path != path);
        self.problems.extend(problems);
    }

    /// Report files a folder listing skipped (names that aren't ids), once
    /// per change of the file.
    fn report_listing(&mut self, problems: Vec<Problem>) {
        for problem in problems {
            if self.disk.check(&problem.path) == Seen::Changed {
                let path = problem.path.clone();
                self.replace_problems(&path, [problem]);
            }
        }
    }

    /// A file's text; `None` if it's gone, or can't be read (reported).
    fn read_or_report(&mut self, path: &Path) -> Option<String> {
        match fs::read_to_string(path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                let message = Error::io(path, e).to_string();
                self.replace_problems(path, [Problem { path: path.to_path_buf(), message }]);
                None
            }
        }
    }

    fn report(&mut self, path: &Path, message: impl Into<String>) {
        self.replace_problems(path, [Problem { path: path.to_path_buf(), message: message.into() }]);
    }

    fn refresh_manifest(&mut self, changes: &mut ExternalChanges) {
        let path = self.root.join(MANIFEST_FILE);
        if self.disk.check(&path) != Seen::Changed {
            return;
        }
        let Some(text) = self.read_or_report(&path) else { return };
        let manifest = match toml::from_str::<Manifest>(&text) {
            Ok(m) if m.format > FORMAT_VERSION => {
                let message = format!(
                    "this project now uses format {}, which this version of Longhand doesn't understand; \
                     kept the settings it opened with",
                    m.format
                );
                return self.report(&path, message);
            }
            Ok(m) => m,
            Err(e) => return self.report(&path, Error::parse(&path, e).to_string()),
        };
        self.replace_problems(&path, []);
        if !same_toml(&manifest, &self.manifest) {
            self.manifest = manifest;
            changes.manifest = true;
        }
    }

    fn refresh_structure(&mut self, changes: &mut ExternalChanges) {
        let path = self.root.join(STRUCTURE_FILE);
        if self.disk.check(&path) != Seen::Changed {
            return;
        }
        let Some(text) = self.read_or_report(&path) else { return };
        let structure = toml::from_str::<Structure>(&text)
            .map_err(|e| Error::parse(&path, e))
            .and_then(|s| s.validate().map_err(|e| Error::parse(&path, e)).map(|()| s));
        match structure {
            Ok(structure) => {
                self.replace_problems(&path, []);
                if structure != self.structure {
                    self.structure = structure;
                    changes.structure = true;
                }
            }
            Err(e) => self.report(&path, e.to_string()),
        }
    }

    /// Returns the scenes added or removed, whose annotations files need
    /// another look.
    fn refresh_scenes(&mut self, changes: &mut ExternalChanges) -> BTreeSet<Slug> {
        let mut listing = Vec::new();
        let listed = markdown_files(&self.root.join(SCENES_DIR), &mut listing);
        self.report_listing(listing);
        let mut touched = BTreeSet::new();

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: Vec<Slug> = self.scenes.keys().filter(|id| !ids.contains(id)).cloned().collect();
        for id in removed {
            self.scenes.remove(&id);
            self.words.remove(&id);
            self.mentions.remove_scene(&id);
            if self.annotations.remove(&id).is_some() | self.annotation_files.remove(&id).is_some() {
                changes.annotations.insert(id.clone());
            }
            let path = self.scene_path(&id);
            if self.structure.position(&id).is_some() {
                self.report(&path, format!("structure.toml lists scene {id}, but its file is gone"));
            } else {
                self.replace_problems(&path, []);
            }
            changes.scenes.insert(id.clone());
            touched.insert(id);
        }

        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            if self.scenes.get(&id).is_some_and(|scene| scene.to_text() == text) {
                continue;
            }
            let fallback = (id.clone(), id.to_string());
            let scene = match SceneFile::parse(&path, &text, || SceneMeta::new(fallback.0, fallback.1)) {
                Ok(scene) => scene,
                Err(e) => {
                    self.report(&path, e.to_string());
                    continue;
                }
            };
            if scene.meta().id != id {
                let message =
                    format!("frontmatter id {} doesn't match the file name; using {id}", scene.meta().id);
                self.report(&path, message);
            } else {
                self.replace_problems(&path, []);
            }
            self.words.insert(id.clone(), crate::text::word_count(scene.prose()));
            match self.scenes.insert(id.clone(), scene) {
                None => {
                    changes.scenes.insert(id.clone());
                    touched.insert(id.clone());
                }
                Some(old) => {
                    let new = &self.scenes[&id];
                    if old.meta() != new.meta() || old.prose() != new.prose() {
                        changes.scenes.insert(id.clone());
                    }
                    if old.prose() != new.prose()
                        && let Some(annotations) = self.annotations.get_mut(&id)
                    {
                        annotations.reanchor(old.prose());
                        annotations.attach(new.prose());
                    }
                }
            }
            self.update_scene_mentions(&id);
        }
        touched
    }

    /// `touched`: scenes added or removed, whose annotations files are
    /// looked at even if they didn't change.
    fn refresh_annotation_files(&mut self, touched: &BTreeSet<Slug>, changes: &mut ExternalChanges) {
        let mut listing = Vec::new();
        let listed = files_with_extension(&self.root.join(ANNOTATIONS_DIR), "jsonl", &mut listing);
        self.report_listing(listing);

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: BTreeSet<Slug> = (self.annotations.keys())
            .chain(self.annotation_files.keys())
            .filter(|id| !ids.contains(id))
            .cloned()
            .collect();
        for id in removed {
            self.annotations.remove(&id);
            self.annotation_files.remove(&id);
            let path = self.annotations_path(&id);
            self.replace_problems(&path, []);
            self.update_scene_mentions(&id);
            changes.annotations.insert(id);
        }

        for (id, path) in listed {
            match self.disk.check(&path) {
                Seen::Changed => {}
                Seen::Same if touched.contains(&id) => {}
                _ => continue,
            }
            let Some(prose) = self.scenes.get(&id).map(|s| s.prose().to_owned()) else {
                let message = format!("annotations for scene {id}, which doesn't exist (or didn't load); not loaded");
                self.report(&path, message);
                continue;
            };
            let Some(text) = self.read_or_report(&path) else { continue };
            if self.annotation_files.get(&id).map_or("", String::as_str) == text {
                continue;
            }
            let (mut annotations, bad) = SceneAnnotations::parse(&text);
            let problems = bad.into_iter().map(|b| Problem {
                path: path.clone(),
                message: format!("line {}: {}", b.line, b.message),
            });
            self.replace_problems(&path, problems.collect::<Vec<_>>());
            annotations.attach(&prose);
            if annotations.is_empty() {
                self.annotations.remove(&id);
            } else {
                self.annotations.insert(id.clone(), annotations);
            }
            self.annotation_files.insert(id.clone(), text);
            self.update_scene_mentions(&id);
            changes.annotations.insert(id);
        }
    }

    /// Returns the types added or changed, whose sheets are all looked at.
    fn refresh_entity_types(&mut self, changes: &mut ExternalChanges) -> BTreeSet<Slug> {
        let mut listing = Vec::new();
        let listed = files_with_extension(&self.root.join(entity::TYPES_DIR), "toml", &mut listing);
        self.report_listing(listing);
        let mut touched = BTreeSet::new();

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let before = self.entity_types.len();
        self.entity_types.retain(|(id, _)| {
            let keep = ids.contains(id);
            if !keep {
                changes.entity_types.insert(id.clone());
            }
            keep
        });
        let mut changed = before != self.entity_types.len();

        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            let mut ty = match toml::from_str::<EntityType>(&text) {
                Ok(ty) => ty,
                Err(e) => {
                    self.report(&path, Error::parse(&path, e).to_string());
                    continue;
                }
            };
            self.replace_problems(&path, []);
            ty.id = Some(id.clone());
            match self.entity_types.iter_mut().find(|(t, _)| t == &id) {
                Some((_, old)) if same_toml(old, &ty) => continue,
                Some((_, old)) => *old = ty,
                None => self.entity_types.push((id.clone(), ty)),
            }
            changed = true;
            changes.entity_types.insert(id.clone());
            touched.insert(id);
        }
        if changed {
            self.sort_entity_types();
        }
        touched
    }

    /// `touched`: types whose sheets are all read, changed or not. Returns
    /// whether any entity's names (or the set of entities) changed.
    fn refresh_entities(&mut self, touched: &BTreeSet<Slug>, changes: &mut ExternalChanges) -> bool {
        let mut listing = Vec::new();
        let mut listed = Vec::new();
        for (kind, ty) in &self.entity_types {
            let dir = self.root.join(entity::BIBLE_DIR).join(ty.plural.as_str());
            if dir.is_dir() {
                for (id, path) in markdown_files(&dir, &mut listing) {
                    listed.push((kind.clone(), ty.plural.clone(), id, path));
                }
            }
        }
        self.report_listing(listing);
        let mut names_changed = false;

        let paths: HashSet<&PathBuf> = listed.iter().map(|(_, _, _, path)| path).collect();
        let removed: Vec<Slug> = (self.entities.keys())
            .filter(|id| self.entity_path(id).is_none_or(|path| !paths.contains(&path)))
            .cloned()
            .collect();
        for id in removed {
            self.entities.remove(&id);
            changes.entities.insert(id);
            names_changed = true;
        }

        for (kind, plural, id, path) in listed {
            match self.disk.check(&path) {
                Seen::Changed => {}
                Seen::Same if touched.contains(&kind) => {}
                _ => continue,
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            match self.entities.get(&id) {
                Some(entity) if entity.meta().kind != kind => {
                    let message = format!("another entity already uses the id {id}; ids must be unique across all types");
                    self.report(&path, message);
                    continue;
                }
                Some(entity) if entity.to_text() == text => continue,
                _ => {}
            }
            let fallback = {
                let (id, kind) = (id.clone(), kind.clone());
                // As when the project opens (`Project::load_bible`).
                move || EntityMeta {
                    name: id.to_string(),
                    id,
                    kind,
                    aliases: Vec::new(),
                    provenance: Default::default(),
                    source_hashes: Default::default(),
                    extra: Default::default(),
                }
            };
            let entity = match EntityFile::parse(&path, &text, fallback) {
                Ok(entity) => entity,
                Err(e) => {
                    self.report(&path, e.to_string());
                    continue;
                }
            };
            if entity.meta().id != id {
                let message = format!(
                    "frontmatter id {} doesn't match the file name; file skipped until they match",
                    entity.meta().id
                );
                self.report(&path, message);
                continue;
            }
            if entity.meta().kind != kind {
                let message = format!(
                    "frontmatter type {} doesn't match the folder (bible/{plural} holds {kind} sheets); file skipped",
                    entity.meta().kind
                );
                self.report(&path, message);
                continue;
            }
            self.replace_problems(&path, []);
            match self.entities.insert(id.clone(), entity) {
                None => {
                    names_changed = true;
                    changes.entities.insert(id);
                }
                Some(old) => {
                    let (old_meta, new) = (old.meta(), &self.entities[&id]);
                    if old_meta.name != new.meta().name || old_meta.aliases != new.meta().aliases {
                        names_changed = true;
                    }
                    if old_meta != new.meta() || old.prose() != new.prose() {
                        changes.entities.insert(id);
                    }
                }
            }
        }
        names_changed
    }

    /// Calendar files compare as text: they're kept as the writer typed
    /// them. A file that no longer parses is reported, and the calendar
    /// keeps its last good text.
    fn refresh_calendars(&mut self, changes: &mut ExternalChanges) {
        let dir = self.root.join(CALENDARS_DIR);
        let mut listing = Vec::new();
        let listed = files_with_extension(&dir, "toml", &mut listing);
        self.report_listing(listing);

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: Vec<Slug> = self.story.calendar_texts.keys().filter(|id| !ids.contains(id)).cloned().collect();
        for id in removed {
            self.story.calendar_texts.remove(&id);
            changes.calendars.insert(id);
        }
        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            if self.story.calendar_texts.get(&id) == Some(&text) {
                continue;
            }
            match Calendar::parse(&text) {
                Ok(_) => {
                    self.replace_problems(&path, []);
                    self.story.calendar_texts.insert(id.clone(), text);
                    changes.calendars.insert(id);
                }
                Err(e) => self.report(&path, format!("calendar {id}: {e}")),
            }
        }
        self.forget_problems_of_missing_files(&dir);
    }

    /// Events, facts or threads: returns the ids added, changed or
    /// removed. A file that no longer parses (or whose id no longer
    /// matches its name) is reported, and the record in memory stays.
    fn refresh_records<R: Stored>(&mut self) -> BTreeSet<Slug> {
        let dir = self.root.join(R::KIND.dir());
        let mut listing = Vec::new();
        let listed = files_with_extension(&dir, "toml", &mut listing);
        self.report_listing(listing);
        let mut changed = BTreeSet::new();

        let ids: HashSet<&Slug> = listed.iter().map(|(id, _)| id).collect();
        let removed: Vec<Slug> = R::map(&self.story).keys().filter(|id| !ids.contains(id)).cloned().collect();
        for id in removed {
            R::map_mut(&mut self.story).remove(&id);
            changed.insert(id);
        }
        for (id, path) in listed {
            if self.disk.check(&path) != Seen::Changed {
                continue;
            }
            let Some(text) = self.read_or_report(&path) else { continue };
            match parse_record::<R>(&text, &id) {
                Ok(record) => {
                    self.replace_problems(&path, []);
                    if R::map(&self.story).get(&id).is_some_and(|old| same_value(old, &record)) {
                        continue;
                    }
                    R::map_mut(&mut self.story).insert(id.clone(), record);
                    changed.insert(id);
                }
                Err(message) => self.report(&path, message),
            }
        }
        self.forget_problems_of_missing_files(&dir);
        changed
    }

    /// Drop what [`Self::problems`] says about files in `dir` that are gone.
    fn forget_problems_of_missing_files(&mut self, dir: &Path) {
        self.problems.retain(|p| p.path.parent() != Some(dir) || p.path.exists());
    }
}

#[cfg(test)]
mod tests;
