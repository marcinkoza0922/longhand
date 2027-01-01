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
//! - Documents, entity sheets and notes compare as text with what was last read or
//!   written ([`crate::document::Document::to_text`]), and so do
//!   annotations and calendar files; other TOML files (`longhand.toml`,
//!   `structure.toml`, entity types, events, facts, threads) compare by
//!   value, so a reformatted file is not a change.
//! - A file whose modification time is within [`RACY`] of now isn't
//!   trusted to be unchanged next time (a second write in the same tick
//!   could keep its stat), and is read again.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::Problem;
use crate::note::NotePath;
use crate::story::records::{Fact, Thread};
use crate::{Error, Project, Slug};

/// What [`Project::refresh`] found changed on disk. Each set holds ids that
/// were added, changed or removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternalChanges {
    /// Document files with changed HTML metadata or prose, by document ID.
    pub documents: BTreeSet<Slug>,
    /// Documents whose annotations file changed.
    pub annotations: BTreeSet<Slug>,
    pub entry_feedback: BTreeSet<Slug>,
    pub entities: BTreeSet<Slug>,
    pub entity_types: BTreeSet<Slug>,
    /// `manuscript/structure.toml`.
    pub structure: bool,
    /// `longhand.toml`.
    pub manifest: bool,
    /// Anything under `suggestions/`.
    pub record_suggestions: bool,
    pub calendars: BTreeSet<Slug>,
    pub events: BTreeSet<Slug>,
    pub facts: BTreeSet<Slug>,
    pub threads: BTreeSet<Slug>,
    /// Issues or the locations of their passages.
    pub issues: BTreeSet<Slug>,
    pub reviews: bool,
    pub notes: BTreeSet<NotePath>,
    /// The folders in `notes/`.
    pub note_folders: bool,
    pub research: bool,
    /// `codex/units.toml`, `codex/travel/frames.toml`, or `codex/travel/modes.toml`.
    pub world: bool,
    /// Route files under `codex/travel/routes/`.
    pub routes: BTreeSet<Slug>,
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
    /// Every file under `suggestions/`; `None` before the first refresh.
    record_suggestions: Option<BTreeMap<PathBuf, Stat>>,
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
    fn record_suggestions_changed(&mut self, dir: &Path) -> bool {
        let mut now = BTreeMap::new();
        walk_files(dir, &mut now);
        let changed = match &self.record_suggestions {
            None => !now.is_empty(),
            Some(before) => before != &now,
        };
        self.record_suggestions = Some(now);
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
    /// - A document whose prose changed has its annotations re-attached to the
    ///   new prose by fuzzy matching, as [`Self::reload_document`] does.
    /// - Issue passages also follow changes to the prose.
    /// - A missing `longhand.toml` or `structure.toml` is left alone (a
    ///   checkout in progress, say); the version in memory stays.
    /// - Anything under `suggestions/` changing only sets
    ///   [`ExternalChanges::record_suggestions`]. Suggestions are read on demand.
    ///
    /// The app calls this when the folder watcher fires; the MCP
    /// server before every tool call. Neither has unsaved state in
    /// `Project`: the app compares the result with its open editor
    /// (`docs/design/agents/conflicts.md`).
    pub fn refresh(&mut self) -> ExternalChanges {
        let mut changes = ExternalChanges::default();
        if let Err(error) = super::review_format::check(&self.root) {
            self.report(&self.root.clone(), error.to_string());
            return changes;
        }
        let default_calendar = self.manifest.timeline.calendar.clone();
        self.refresh_manifest(&mut changes);
        self.refresh_structure(&mut changes);
        let touched = self.refresh_documents(&mut changes);
        self.refresh_annotation_files(&touched, &mut changes);
        let types = self.refresh_entity_types(&mut changes);
        let entities_before = changes.entities.len();
        let types_changed = !changes.entity_types.is_empty();
        if self.refresh_entities(&types, &mut changes) {
            self.rebuild_mentions();
        }
        if types_changed || changes.entities.len() != entities_before {
            let prev_events = self.story.events.clone();
            self.rebuild_events();
            for (id, ev) in &self.story.events {
                if prev_events.get(id) != Some(ev) {
                    changes.events.insert(id.clone());
                }
            }
            for id in prev_events.keys() {
                if !self.story.events.contains_key(id) {
                    changes.events.insert(id.clone());
                }
            }
        }
        self.refresh_entry_feedback(&mut changes);
        self.refresh_calendars(&mut changes);
        if !changes.calendars.is_empty() || self.manifest.timeline.calendar != default_calendar {
            self.rebuild_calendars();
        }
        if self.refresh_predicates() {
            changes.facts.extend(self.story.facts.keys().cloned());
        }
        changes.facts.extend(self.refresh_records::<Fact>());
        changes.threads = self.refresh_records::<Thread>();
        self.refresh_world(&mut changes);
        self.refresh_issues(&mut changes);
        self.refresh_reviews(&mut changes);
        self.refresh_notes(&mut changes);
        changes.research = self.refresh_research();
        changes.record_suggestions = self.disk.record_suggestions_changed(&self.root.join(crate::record_suggestion::SUGGESTIONS_DIR));
        self.disk.finish();
        if changes.manifest || changes.structure || !changes.documents.is_empty() {
            self.check_templates();
        }
        changes
    }

    /// Replace what [`Self::problems`] says about `path`.
    pub(super) fn replace_problems(&mut self, path: &Path, problems: impl IntoIterator<Item = Problem>) {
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

    /// Drop what [`Self::problems`] says about files in `dir` that are gone.
    fn forget_problems_of_missing_files(&mut self, dir: &Path) {
        self.problems.retain(|p| p.path.parent() != Some(dir) || p.path.exists());
    }
}

mod codex;
mod findings;
mod feedback;
mod manuscript;
mod notes;
mod records;

#[cfg(test)]
mod tests;
