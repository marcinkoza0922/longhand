//! Full-page History view (`docs/design/version-control/milestone-9.md#history`):
//! the commits of a document or of the whole project, read in the background,
//! and the selected commit's detail, a diff of the document or the files it
//! changed.
//!
//! Opened from the History button in the status bar or `ShowHistory`. The
//! workspace tells it which document to list ([`HistoryView::set_document`])
//! and when history may have changed ([`HistoryView::history_changed`]); the
//! view reads again the next time it is drawn.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::*;
use longhand_core::diff::{self, Diff};
use longhand_core::vcs::history::{self, CommitInfo, FileChange, Log};

use crate::bottom_panel::{
    Activate, SelectFirst, SelectLast, SelectNext, SelectPrevious, ToggleHistoryCompare,
    ToggleHistoryScope,
};

mod render;

pub use render::full_time;

/// The most commits listed.
pub const LIMIT: usize = 1000;

/// The document whose history is listed in `This document`.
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
pub(super) enum Compare {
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

/// What the History view asks the workspace to do.
#[derive(Debug, Clone, PartialEq)]
pub enum HistoryEvent {
    CopyRevision(String),
    /// Open a file a commit changed (relative to the project root).
    OpenFile(String),
    /// In Whole project: open the first file the commit changed that the app
    /// can open.
    OpenCommit(String),
    /// History's scope changed (kept in UI state).
    ScopeChanged(HistoryScope),
}

/// What a detail was read for: the commit, the scope, the comparison and
/// the document.
type DetailKey = (String, HistoryScope, Compare, Option<String>);

pub struct HistoryView {
    root: Option<PathBuf>,
    scope: HistoryScope,
    doc: Option<HistoryDoc>,
    /// `None` while reading.
    log: Option<Result<Log, String>>,
    /// Which scope and document `log` is for.
    log_key: Option<(HistoryScope, Option<String>)>,
    selected: usize,
    compare: Compare,
    detail: Option<(DetailKey, Detail)>,
    /// The history may have changed since `log` was read.
    stale: bool,
    /// Narrow windows alternate between a full-width comparison and the list.
    compact: bool,
    pub(crate) reflow: crate::page::reflow::Reflow,
    browsing: bool,
    focus: FocusHandle,
    list_scroll: ScrollHandle,
    detail_scroll: ScrollHandle,
    /// The detail being read, so drawing again doesn't restart it.
    loading_detail: Option<DetailKey>,
    _loading_log: Option<Task<()>>,
    _loading_detail: Option<Task<()>>,
}

impl EventEmitter<HistoryEvent> for HistoryView {}

impl Focusable for HistoryView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl HistoryView {
    pub fn new(root: &Path, scope: HistoryScope, cx: &mut Context<Self>) -> Self {
        Self {
            root: Some(root.to_path_buf()),
            scope,
            doc: None,
            log: None,
            log_key: None,
            selected: 0,
            compare: Compare::Commit,
            detail: None,
            stale: true,
            compact: false,
            reflow: Default::default(),
            browsing: false,
            focus: cx.focus_handle(),
            list_scroll: ScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            loading_detail: None,
            _loading_log: None,
            _loading_detail: None,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    pub fn scope(&self) -> HistoryScope {
        self.scope
    }

    pub fn set_scope(&mut self, scope: HistoryScope, cx: &mut Context<Self>) {
        if self.scope != scope {
            self.scope = scope;
            self.selected = 0;
            self.browsing = false;
            cx.emit(HistoryEvent::ScopeChanged(scope));
            cx.notify();
        }
    }

    pub fn doc(&self) -> Option<&HistoryDoc> {
        self.doc.as_ref()
    }

    /// The document to list in `This document` (`None`: nothing with a file).
    pub fn set_document(&mut self, doc: Option<HistoryDoc>, cx: &mut Context<Self>) {
        if self.doc != doc {
            self.doc = doc;
            self.browsing = false;
            if self.scope == HistoryScope::Document {
                cx.notify();
            }
        }
    }

    /// A commit was made, or files changed: read history again when shown.
    pub fn history_changed(&mut self, cx: &mut Context<Self>) {
        self.stale = true;
        self.detail = None;
        self.loading_detail = None;
        self._loading_detail = None;
        cx.notify();
    }

    pub fn set_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let compact = width < px(620.);
        if compact != self.compact {
            self.compact = compact;
            cx.notify();
        }
    }

    pub(super) fn commits(&self) -> &[CommitInfo] {
        match &self.log {
            Some(Ok(log)) => &log.commits,
            Some(Err(_)) | None => &[],
        }
    }

    pub(super) fn selected_commit(&self) -> Option<&CommitInfo> {
        self.commits().get(self.selected)
    }

    /// The document whose history is listed, if the scope is the document.
    pub(super) fn listed_doc(&self) -> Option<&HistoryDoc> {
        match self.scope {
            HistoryScope::Document => self.doc.as_ref(),
            HistoryScope::Project => None,
        }
    }

    fn wanted_key(&self) -> (HistoryScope, Option<String>) {
        (self.scope, self.listed_doc().map(|d| d.path.clone()))
    }

    /// The selected commit, and the document listed (in This document).
    /// `None` when the list shown was read for another scope or document, so
    /// a commit is never paired with a document it wasn't listed for.
    pub fn selected_history(&self) -> Option<(CommitInfo, Option<HistoryDoc>)> {
        if self.log_key.as_ref() != Some(&self.wanted_key()) {
            return None;
        }
        let commit = self.selected_commit()?.clone();
        Some((commit, self.listed_doc().cloned()))
    }

    #[cfg(test)]
    pub fn history_commits(&self) -> &[CommitInfo] {
        self.commits()
    }

    pub(super) fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        self.compare = match self.compare {
            Compare::Commit => Compare::Now,
            Compare::Now => Compare::Commit,
        };
        cx.notify();
    }

    pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.commits().len() {
            if index != self.selected {
                self.detail_scroll.set_offset(point(px(0.), px(0.)));
            }
            self.selected = index;
            self.list_scroll.scroll_to_item(index);
            cx.notify();
        }
    }

    /// Start reading the log or the selected commit's detail if what is
    /// shown is out of date. Called while drawing the view.
    pub(super) fn load(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else { return };
        let key = self.wanted_key();
        let wants_doc = key.0 == HistoryScope::Document;
        if wants_doc && key.1.is_none() {
            return;
        }
        if self.stale || self.log_key.as_ref() != Some(&key) {
            self.stale = false;
            let same_list = self.log_key.as_ref() == Some(&key);
            self.log_key = Some(key.clone());
            if !same_list {
                self.log = None;
                self.selected = 0;
            }
            let path = key.1.clone();
            let task = cx.background_spawn(async move { history::log(&root, path.as_deref(), LIMIT) });
            self._loading_log = Some(cx.spawn(async move |this, cx| {
                let log = task.await.map_err(|e| e.to_string());
                this.update(cx, |this, cx| {
                    let kept = this.selected_commit().map(|c| c.id.clone());
                    this.log = Some(log);
                    let commits = this.commits();
                    this.selected = kept
                        .and_then(|id| commits.iter().position(|c| c.id == id))
                        .unwrap_or(0)
                        .min(commits.len().saturating_sub(1));
                    this.detail = None;
                    this.loading_detail = None;
                    this._loading_detail = None;
                    cx.notify();
                })
                .ok();
            }));
            return;
        }
        let Some(commit) = self.selected_commit().cloned() else { return };
        let doc = self.listed_doc().cloned();
        let detail_key: DetailKey = (commit.id.clone(), key.0, self.compare, doc.as_ref().map(|d| d.path.clone()));
        if self.detail.as_ref().is_some_and(|(k, _)| k == &detail_key)
            || self.loading_detail.as_ref() == Some(&detail_key)
        {
            return;
        }
        let Some(root) = self.root.clone() else { return };
        let compare = self.compare;
        let task = cx.background_spawn(async move { read_detail(&root, &commit, doc.as_ref(), compare) });
        let wanted = detail_key.clone();
        self.loading_detail = Some(detail_key.clone());
        self._loading_detail = Some(cx.spawn(async move |this, cx| {
            let detail = task.await;
            this.update(cx, |this, cx| {
                this.loading_detail = None;
                this.detail = Some((wanted, detail));
                cx.notify();
            })
            .ok();
        }));
        // Keep showing the previous detail until this one is read, unless it
        // was for another commit.
        if self.detail.as_ref().is_some_and(|(k, _)| k.0 != detail_key.0) {
            self.detail = None;
        }
    }

    // ---- Actions ----------------------------------------------------------

    fn on_select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        let len = self.commits().len();
        if len > 0 {
            self.select((self.selected.min(len - 1) + 1).min(len - 1), cx);
        }
    }

    fn on_select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        let len = self.commits().len();
        if len > 0 {
            self.select(self.selected.min(len - 1).saturating_sub(1), cx);
        }
    }

    fn on_select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        if !self.commits().is_empty() {
            self.select(0, cx);
        }
    }

    fn on_select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        let len = self.commits().len();
        if len > 0 {
            self.select(len - 1, cx);
        }
    }

    fn on_activate(&mut self, _: &Activate, _: &mut Window, cx: &mut Context<Self>) {
        if self.compact && self.browsing {
            self.browsing = false;
            cx.notify();
            return;
        }
        match self.scope {
            HistoryScope::Document => self.toggle_compare(cx),
            HistoryScope::Project => {
                if let Some(commit) = self.selected_commit() {
                    cx.emit(HistoryEvent::OpenCommit(commit.id.clone()));
                }
            }
        }
    }

    fn on_toggle_scope(&mut self, _: &ToggleHistoryScope, _: &mut Window, cx: &mut Context<Self>) {
        let scope = match self.scope {
            HistoryScope::Document => HistoryScope::Project,
            HistoryScope::Project => HistoryScope::Document,
        };
        self.set_scope(scope, cx);
    }

    fn on_toggle_compare(&mut self, _: &ToggleHistoryCompare, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_compare(cx);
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
        p.save_document_prose(&old, "One ship.").unwrap();
        let mut vcs = Vcs::open_or_init(p.root()).unwrap();
        let author = vcs.author("Writer");
        vcs.commit_all(None, &author, &Default::default()).unwrap();
        p.change_document_id(&old, &new).unwrap();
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
        p.save_document_prose(&new, "Two ships.").unwrap();
        let changed = read(1, Compare::Now);
        assert!(changed.fields.is_empty());
        assert!(!changed.hunks.is_empty());
    }
}
