//! The History tab's state (`docs/design/version-control/milestone-9.md#history`):
//! the commits of the open document or of the whole project, read in the
//! background, and the selected commit's detail, a diff of the document or
//! the files it changed.
//!
//! The workspace says which document is open and when the history may have
//! changed ([`BottomPanel::set_history_document`],
//! [`BottomPanel::history_changed`]); the tab reads it again the next time
//! it is drawn.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::*;
use longhand_core::diff::{self, Diff};
use longhand_core::vcs::history::{self, CommitInfo, FileChange, Log};

use super::BottomPanel;

/// The most commits listed.
pub const LIMIT: usize = 1000;

/// The open document, as History shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryDoc {
    /// Relative to the project root, with `/` separators.
    pub path: String,
    /// "Scene Dockside".
    pub label: String,
    pub kind: DiffKind,
}

/// How a document's versions are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    /// Scene details, then prose.
    Scene,
    /// Frontmatter fields, then prose: entity sheets and Markdown notes.
    Entity,
    /// A story record's keys: events, facts, threads.
    Record,
    /// By line, in a fixed-width font: entity types, calendars.
    Lines,
    /// Binary research gets a byte comparison instead of a text diff.
    Research,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryScope {
    Document,
    Project,
}

impl HistoryScope {
    pub fn key(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Project => "project",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Document, Self::Project].into_iter().find(|s| s.key() == key)
    }
}

/// What the document's diff compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compare {
    /// The commit's parent's version → the commit's.
    Commit,
    /// The commit's version → the file now.
    Now,
}

#[derive(Debug, Clone)]
pub(super) enum Detail {
    /// The diff, with a note when the file is missing on one side (and the
    /// other side is diffed against nothing).
    Diff(Arc<Diff>, Option<&'static str>),
    /// The file doesn't exist on either side.
    Missing(&'static str),
    File(String),
    Changes(Vec<FileChange>),
    Failed(String),
}

/// What a detail was read for: the commit, the scope, the comparison and
/// the document.
type DetailKey = (String, HistoryScope, Compare, Option<String>);

pub(super) struct History {
    root: Option<PathBuf>,
    pub scope: HistoryScope,
    pub doc: Option<HistoryDoc>,
    /// `None` while reading.
    pub log: Option<Result<Log, String>>,
    /// Which scope and document `log` is for.
    log_key: Option<(HistoryScope, Option<String>)>,
    pub selected: usize,
    pub compare: Compare,
    pub detail: Option<(DetailKey, Detail)>,
    /// The history may have changed since `log` was read.
    stale: bool,
    /// The detail being read, so drawing again doesn't restart it.
    loading_detail: Option<DetailKey>,
    _loading_log: Option<Task<()>>,
    _loading_detail: Option<Task<()>>,
}

impl History {
    pub fn new(scope: HistoryScope) -> Self {
        Self {
            root: None,
            scope,
            doc: None,
            log: None,
            log_key: None,
            selected: 0,
            compare: Compare::Commit,
            detail: None,
            stale: true,
            loading_detail: None,
            _loading_log: None,
            _loading_detail: None,
        }
    }

    pub fn commits(&self) -> &[CommitInfo] {
        match &self.log {
            Some(Ok(log)) => &log.commits,
            Some(Err(_)) | None => &[],
        }
    }

    pub fn selected_commit(&self) -> Option<&CommitInfo> {
        self.commits().get(self.selected)
    }

    /// The document whose history is listed, if the scope is the document.
    pub fn listed_doc(&self) -> Option<&HistoryDoc> {
        match self.scope {
            HistoryScope::Document => self.doc.as_ref(),
            HistoryScope::Project => None,
        }
    }

    fn wanted_key(&self) -> (HistoryScope, Option<String>) {
        (self.scope, self.listed_doc().map(|d| d.path.clone()))
    }
}

impl BottomPanel {
    /// The project whose history to read.
    pub fn set_history_root(&mut self, root: &Path) {
        self.history.root = Some(root.to_path_buf());
        self.history.stale = true;
    }

    /// The open document (`None`: nothing with a file is open).
    pub fn set_history_document(&mut self, doc: Option<HistoryDoc>, cx: &mut Context<Self>) {
        if self.history.doc != doc {
            self.history.doc = doc;
            if self.history.scope == HistoryScope::Document {
                cx.notify();
            }
        }
    }

    /// A commit was made, or files changed: read history again when shown.
    pub fn history_changed(&mut self, cx: &mut Context<Self>) {
        self.history.stale = true;
        self.history.detail = None;
        // A detail being read may already be out of date: read it again.
        self.history.loading_detail = None;
        self.history._loading_detail = None;
        if self.tab == super::Tab::History {
            cx.notify();
        }
    }

    pub fn history_scope(&self) -> HistoryScope {
        self.history.scope
    }

    pub fn set_history_scope(&mut self, scope: HistoryScope, cx: &mut Context<Self>) {
        if self.history.scope != scope {
            self.history.scope = scope;
            self.history.selected = 0;
            cx.emit(super::BottomPanelEvent::HistoryScopeChanged(scope));
            cx.notify();
        }
    }

    /// The selected commit, and the document listed (in This document).
    /// `None` when the list shown was read for another scope or document
    /// (the panel was hidden, or is reading), so a commit is never paired
    /// with a document it wasn't listed for.
    pub fn selected_history(&self) -> Option<(CommitInfo, Option<HistoryDoc>)> {
        if self.history.log_key.as_ref() != Some(&self.history.wanted_key()) {
            return None;
        }
        let commit = self.history.selected_commit()?.clone();
        Some((commit, self.history.listed_doc().cloned()))
    }

    /// The commits listed (empty while reading).
    #[cfg(test)]
    pub fn history_commits(&self) -> &[CommitInfo] {
        self.history.commits()
    }

    pub(super) fn toggle_history_compare(&mut self, cx: &mut Context<Self>) {
        self.history.compare = match self.history.compare {
            Compare::Commit => Compare::Now,
            Compare::Now => Compare::Commit,
        };
        cx.notify();
    }

    pub fn select_history(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.history.commits().len() {
            if index != self.history.selected {
                self.detail_scroll.set_offset(point(px(0.), px(0.)));
            }
            self.history.selected = index;
            self.list_scroll.scroll_to_item(index);
            cx.notify();
        }
    }

    /// Start reading the log or the selected commit's detail if what is
    /// shown is out of date. Called while drawing the tab.
    pub(super) fn load_history(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.history.root.clone() else { return };
        let key = self.history.wanted_key();
        let wants_doc = key.0 == HistoryScope::Document;
        if wants_doc && key.1.is_none() {
            return;
        }
        if self.history.stale || self.history.log_key.as_ref() != Some(&key) {
            self.history.stale = false;
            let same_list = self.history.log_key.as_ref() == Some(&key);
            self.history.log_key = Some(key.clone());
            if !same_list {
                self.history.log = None;
                self.history.selected = 0;
            }
            let path = key.1.clone();
            let task = cx.background_spawn(async move { history::log(&root, path.as_deref(), LIMIT) });
            self.history._loading_log = Some(cx.spawn(async move |this, cx| {
                let log = task.await.map_err(|e| e.to_string());
                this.update(cx, |this, cx| {
                    let kept = this.history.selected_commit().map(|c| c.id.clone());
                    this.history.log = Some(log);
                    let commits = this.history.commits();
                    this.history.selected = kept
                        .and_then(|id| commits.iter().position(|c| c.id == id))
                        .unwrap_or(0)
                        .min(commits.len().saturating_sub(1));
                    this.history.detail = None;
                    this.history.loading_detail = None;
                    this.history._loading_detail = None;
                    cx.notify();
                })
                .ok();
            }));
            return;
        }
        let Some(commit) = self.history.selected_commit().cloned() else { return };
        let doc = self.history.listed_doc().cloned();
        let detail_key: DetailKey = (commit.id.clone(), key.0, self.history.compare, doc.as_ref().map(|d| d.path.clone()));
        if self.history.detail.as_ref().is_some_and(|(k, _)| k == &detail_key)
            || self.history.loading_detail.as_ref() == Some(&detail_key)
        {
            return;
        }
        let Some(root) = self.history.root.clone() else { return };
        let compare = self.history.compare;
        let task = cx.background_spawn(async move { read_detail(&root, &commit, doc.as_ref(), compare) });
        let wanted = detail_key.clone();
        self.history.loading_detail = Some(detail_key.clone());
        self.history._loading_detail = Some(cx.spawn(async move |this, cx| {
            let detail = task.await;
            this.update(cx, |this, cx| {
                this.history.loading_detail = None;
                this.history.detail = Some((wanted, detail));
                cx.notify();
            })
            .ok();
        }));
        // Keep showing the previous detail until this one is read, unless it
        // was for another commit.
        if self.history.detail.as_ref().is_some_and(|(k, _)| k.0 != detail_key.0) {
            self.history.detail = None;
        }
    }
}

/// The detail of `commit`: with a document, its diff; otherwise the files
/// the commit changed.
fn read_detail(root: &Path, row: &CommitInfo, doc: Option<&HistoryDoc>, compare: Compare) -> Detail {
    let commit = &row.id;
    let Some(doc) = doc else {
        return history::changes(root, commit).map_or_else(|e| Detail::Failed(e.to_string()), Detail::Changes);
    };
    let Some(version) = &row.version else { return Detail::Missing("No document selected.") };
    let path = &version.path;
    let sides = match compare {
        Compare::Commit => {
            let before = version.moved_from.as_ref().unwrap_or(path);
            history::file_before(root, commit, before)
                .and_then(|old| Ok((old, history::file_at(root, commit, path)?)))
        }
        Compare::Now => history::file_at(root, commit, path).map(|old| {
            let now = if doc.kind == DiffKind::Research {
                longhand_core::research::file_path(root, &doc.path).ok().and_then(|p| std::fs::read(p).ok())
            } else {
                std::fs::read(root.join(&doc.path)).ok()
            };
            let old = old.map(|bytes| {
                if path == &doc.path || doc.kind == DiffKind::Research {
                    return bytes;
                }
                history::under_current_id(&bytes, path, &doc.path).map(String::into_bytes).unwrap_or(bytes)
            });
            (old, now)
        }),
    };
    let (old, new) = match sides {
        Err(e) => return Detail::Failed(e.to_string()),
        Ok(sides) => sides,
    };
    if doc.kind == DiffKind::Research {
        let size = |file: &Option<Vec<u8>>| file.as_ref().map_or_else(|| "Absent".to_owned(), |b| format!("{} bytes", b.len()));
        let change = if old == new { "Identical contents" } else { "Different contents" };
        return Detail::File(format!("{change}   ·   {} → {}", size(&old), size(&new)));
    }
    let note = match (&old, &new, compare) {
        (None, None, _) => return Detail::Missing("The file doesn't exist in this version."),
        (Some(_), Some(_), _) => None,
        (None, Some(_), Compare::Commit) => Some("This commit created the file."),
        (None, Some(_), Compare::Now) => Some("The file didn't exist in this version."),
        (Some(_), None, Compare::Commit) => Some("This commit deleted the file."),
        (Some(_), None, Compare::Now) => Some("The file no longer exists."),
    };
    let text = |bytes: Option<Vec<u8>>| String::from_utf8_lossy(&bytes.unwrap_or_default()).into_owned();
    let (old, new) = (text(old), text(new));
    let diff = match doc.kind {
        DiffKind::Scene => diff::scene(&old, &new),
        DiffKind::Entity => diff::entity(&old, &new),
        DiffKind::Record => diff::record(&old, &new),
        DiffKind::Lines | DiffKind::Research => diff::lines(&old, &new),
    };
    Detail::Diff(Arc::new(diff), note)
}

#[cfg(test)]
mod tests {
    use super::{Compare, Detail, DiffKind, HistoryDoc, history, read_detail};
    use longhand_core::{Project, Slug, vcs::Vcs};

    #[test]
    fn a_move_diffs_the_parent_path_and_compares_the_old_prose_under_the_new_id() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let (old, new) = (Slug::new("untitled-scene").unwrap(), Slug::new("port").unwrap());
        p.save_scene_prose(&old, "One ship.").unwrap();
        let mut vcs = Vcs::open_or_init(p.root()).unwrap();
        let author = vcs.author("Writer");
        vcs.commit_all(None, &author, &Default::default()).unwrap();
        p.change_scene_id(&old, &new).unwrap();
        vcs.commit_all(None, &author, &Default::default()).unwrap();
        let path = "manuscript/scenes/port.html";
        let doc = HistoryDoc { path: path.into(), label: "Port".into(), kind: DiffKind::Scene };
        let rows = history::log(p.root(), Some(path), 10).unwrap().commits;
        let root = p.root().to_owned();
        let read = |i: usize, compare| {
            let Detail::Diff(diff, None) = read_detail(&root, &rows[i], Some(&doc), compare) else {
                panic!("a diff of two existing files")
            };
            diff
        };
        let movement = read(0, Compare::Commit);
        assert!(movement.hunks.is_empty());
        assert_eq!(movement.fields.len(), 1);
        assert!(read(1, Compare::Now).is_empty());
        p.save_scene_prose(&new, "Two ships.").unwrap();
        let changed = read(1, Compare::Now);
        assert!(changed.fields.is_empty());
        assert!(!changed.hunks.is_empty());
    }
}
