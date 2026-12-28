//! The History tab in the workspace (`docs/design/version-control/milestone-9.md#history`):
//! which document's history it lists, restoring a version, undoing an agent
//! task, and opening the files a commit changed.

use std::path::Path;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::TYPES_DIR;
use longhand_core::note::NotePath;
use longhand_core::scene::SCENES_DIR;
use longhand_core::story::calendar::CALENDARS_DIR;
use longhand_core::story::RecordKind;
use longhand_core::vcs::history;
use longhand_core::vcs::undo::{self, UndoAction, UndoPlan};

use super::{Doc, OpenDoc, Workspace};
use crate::binder::BinderRef;
use crate::history_view::{DiffKind, HistoryDoc, HistoryEvent, HistoryView, full_time};

actions!(
    workspace,
    [
        /// The commits of the open document or of the whole project.
        ShowHistory,
        /// Write the version selected in History over the open document.
        RestoreVersion,
        /// Reverse the agent's commit selected in History.
        UndoAgentTask,
    ]
);

/// How often History checks for commits made outside the app.
const HEAD_POLL: std::time::Duration = std::time::Duration::from_secs(3);

impl Workspace {
    /// The open document's file, as History lists it.
    pub(super) fn history_doc(&self) -> Option<HistoryDoc> {
        let target = &self.pane.open.as_ref()?.target;
        self.history_item(target)
    }

    pub(super) fn current_history_doc(&self, cx: &App) -> Option<HistoryDoc> {
        if matches!(self.pane.open.as_ref().map(|o| &o.doc), Some(Doc::History(_))) {
            return self.history_view.read(cx).doc().cloned();
        }
        self.history_doc()
    }

    pub(super) fn history_item(&self, target: &BinderRef) -> Option<HistoryDoc> {
        let (path, kind) = match target {
            BinderRef::Scene(id) => (self.project.scene_path(id), DiffKind::Scene),
            BinderRef::Entity(id) => (self.project.entity_path(id)?, DiffKind::Entity),
            BinderRef::EntityType(id) => (self.project.entity_type_path(id), DiffKind::Lines),
            BinderRef::Calendar(id) => (self.project.calendar_path(id), DiffKind::Lines),
            BinderRef::Event(id) => (self.project.entity_path(id)?, DiffKind::Entity),
            BinderRef::Fact(id) => (self.record_path(RecordKind::Fact, id), DiffKind::Record),
            BinderRef::Thread(id) => (self.record_path(RecordKind::Thread, id), DiffKind::Record),
            BinderRef::Finding(id) => (self.project.finding_path(id), DiffKind::Record),
            BinderRef::Note(path) if path.is_plain_text() || self.project.note(path).is_some_and(|n| n.has_web_block()) => {
                (self.project.note_file(path), DiffKind::Lines)
            }
            BinderRef::Note(path) => (self.project.note_file(path), DiffKind::Entity),
            BinderRef::Research(path) => (self.project.root().join(path), DiffKind::Research),
            BinderRef::NoteFolder(_) | BinderRef::ResearchFolder(_) => return None,
            BinderRef::Group(_) | BinderRef::Section(_) | BinderRef::View(_) | BinderRef::Manuscript(_) | BinderRef::Manual | BinderRef::Settings | BinderRef::History | BinderRef::Import => {
                return None;
            }
        };
        let relative = path.strip_prefix(self.project.root()).ok()?;
        let path = relative.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        let kind_label = match target {
            BinderRef::Scene(_) => "Scene",
            BinderRef::Entity(_) => "Entry",
            BinderRef::EntityType(_) | BinderRef::Calendar(_) => "",
            BinderRef::Event(_) => "Event",
            BinderRef::Fact(_) => "Fact",
            BinderRef::Thread(_) => "Thread",
            BinderRef::Finding(_) => "Issue",
            BinderRef::Note(_) => "Note",
            BinderRef::Research(_) => "Research",
            BinderRef::NoteFolder(_) | BinderRef::ResearchFolder(_) => "",
            BinderRef::Group(_) | BinderRef::Section(_) | BinderRef::View(_) | BinderRef::Manuscript(_) | BinderRef::Manual | BinderRef::Settings | BinderRef::History | BinderRef::Import => "",
        };
        let title = self.title_of(target).unwrap_or_else(|| path.clone());
        let label = if kind_label.is_empty() { title } else { format!("{kind_label} {title}") };
        Some(HistoryDoc { path, label, kind })
    }

    fn record_path(&self, kind: RecordKind, id: &Slug) -> std::path::PathBuf {
        self.project.root().join(kind.dir()).join(format!("{id}.toml"))
    }

    /// Follow commits made outside the app (agents commit from the MCP
    /// server's process, without changing any file then): while History is
    /// shown, check HEAD every [`HEAD_POLL`].
    pub(super) fn watch_head(&mut self, cx: &mut Context<Self>) {
        let root = self.project.root().to_path_buf();
        self.head_watch = Some(cx.spawn(async move |this, cx| {
            let mut last: Option<Option<String>> = None;
            loop {
                cx.background_executor().timer(HEAD_POLL).await;
                let Ok(shown) = this.update(cx, |this, _| {
                    matches!(this.pane.open.as_ref().map(|o| &o.doc), Some(Doc::History(_)))
                }) else {
                    break;
                };
                if !shown {
                    // Showing History again reads it anew.
                    last = None;
                    continue;
                }
                let root = root.clone();
                let head = cx.background_spawn(async move { history::head_id(&root) }).await;
                if last.as_ref().is_some_and(|last| *last != head) {
                    this.update(cx, |this, cx| this.history_changed(cx)).ok();
                }
                last = Some(head);
            }
        }));
    }

    /// A commit was made or the folder changed: History reads again.
    pub(super) fn history_changed(&mut self, cx: &mut Context<Self>) {
        self.history_view.update(cx, |view, cx| view.history_changed(cx));
    }

    pub(super) fn on_history_event(
        &mut self,
        _: &Entity<HistoryView>,
        event: &HistoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            HistoryEvent::OpenFile(path) => self.open_history_file(path, window, cx),
            HistoryEvent::OpenCommit(id) => self.open_history_commit(id, window, cx),
            HistoryEvent::ScopeChanged(_) => self.persist_ui_state(cx),
        }
    }

    pub(super) fn on_show_history(&mut self, _: &ShowHistory, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane.target() == Some(&BinderRef::History) {
            self.leave_history(window, cx);
        } else {
            self.open_history(true, window, cx);
        }
    }

    /// Back to what was open before History, else the most recent document.
    fn leave_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.travel(true, true, window, cx) != super::places::Travel::Nowhere {
            return;
        }
        let previous = self
            .recent_items
            .iter()
            .filter_map(|id| BinderRef::parse(id))
            .find(|item| *item != BinderRef::History && self.exists(item));
        match previous {
            Some(item) => self.open_item(item, true, window, cx),
            None => {
                self.close_open(cx);
                self.on_focus_binder(&super::FocusBinder, window, cx);
            }
        }
    }

    /// Open the full-page History view in the editor area, remembering the
    /// document that was open before it so `This document` continues to list
    /// its commits.
    pub(super) fn open_history(&mut self, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_open(&BinderRef::History, window, cx) {
            self.history_changed(cx);
            if focus {
                self.focus_open(window, cx);
            }
            return;
        }
        if !self.may_open(move |this, window, cx| this.open_history(focus, window, cx), window, cx) {
            return;
        }
        let doc = self.history_doc();
        self.history_view.update(cx, |view, cx| {
            view.set_document(doc, cx);
            view.history_changed(cx);
        });
        let view = self.history_view.clone();
        let subscription = cx.observe(&view, |_, _, cx| cx.notify());
        self.set_open(OpenDoc { target: BinderRef::History, doc: Doc::History(view), _subscription: subscription }, cx);
        if focus {
            self.focus_open(window, cx);
        }
    }

    pub(super) fn on_restore_version(&mut self, _: &RestoreVersion, window: &mut Window, cx: &mut Context<Self>) {
        if self.vcs.is_none() {
            return self.report("This project isn't under version control.".into(), cx);
        }
        let selected = self.history_view.read(cx).selected_history();
        let Some((commit, Some(doc))) = selected else {
            return self.report("Select a version of the open document in History (This document).".into(), cx);
        };
        let when = full_time(commit.time);
        let title = format!("Restore {} to {when}?", doc.label);
        let description = if self.project.pages().any(|(path, page)| path.to_project() == doc.path && page.bookmark().is_some()) {
            "Longhand saves the current version in History first. Restore the source, excerpts and observations here and keep today’s attachments."
        } else {
            "Longhand saves the current version in History before restoring."
        };
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, commit, doc, when) = (this.clone(), commit.id.clone(), doc.clone(), when.clone());
            alert.confirm().title(title.clone()).description(description).ok_text("Restore").on_ok(
                move |_, window, cx| {
                    this.update(cx, |this, cx| this.restore_version(&commit, &doc, &when, window, cx)).ok();
                    true
                },
            )
        });
    }

    /// Commit, write `doc` as it was in `commit`, reload it, and commit that.
    /// If the first commit fails, nothing is restored.
    pub(super) fn restore_version(&mut self, commit: &str, doc: &HistoryDoc, when: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_all_to_leave(cx) || self.current_history_doc(cx).as_ref() != Some(doc) {
            return self.report("The document changed or has unsaved edits. Nothing was restored.".into(), cx);
        }
        if !self.commit_first(&format!("{} wasn't restored", doc.label), cx) {
            return;
        }
        match history::restore_document(self.project.root(), commit, &doc.path) {
            Ok(history::Restoration::Restored) => {}
            Ok(history::Restoration::InspectCopy) => {
                let this = cx.entity().downgrade();
                let (revision, name) = (commit.to_owned(), format!("{} at {when}", doc.label));
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, revision, name) = (this.clone(), revision.clone(), name.clone());
                    alert.confirm().title("Inspect this version in a copy?")
                        .description("Longhand couldn't match the document’s kind, identity or references. Nothing was replaced. Open the project as it was then in a new folder.")
                        .ok_text("Open as a copy…")
                        .on_ok(move |_, window, cx| {
                            this.update(cx, |ws, cx| ws.copy_revision(revision.clone(), name.clone(), window, cx)).ok();
                            true
                        })
                });
                return;
            }
            Err(e) => return self.report_error(e, cx),
        }
        self.refresh_from_disk(window, cx);
        if !self.commit_blocking(Some(format!("Restored {} to {when}", lowercase_first(&doc.label))), cx) {
            return self.report("Restored the file, but the new version couldn't be committed.".into(), cx);
        }
        self.report_info(format!("Restored {} to {when}.", doc.label).into(), None, cx);
    }

    pub(super) fn on_undo_agent_task(&mut self, _: &UndoAgentTask, window: &mut Window, cx: &mut Context<Self>) {
        if self.vcs.is_none() {
            return self.report("This project isn't under version control.".into(), cx);
        }
        let selected = self.history_view.read(cx).selected_history();
        let Some((commit, _)) = selected.filter(|(c, _)| c.agent.is_some()) else {
            return self.report("Select an agent's commit in History to undo its task.".into(), cx);
        };
        // Judge the plan against everything saved and committed.
        if !self.commit_first("Nothing was undone", cx) {
            return;
        }
        let plan = match undo::plan(self.project.root(), &commit.id) {
            Ok(plan) => plan,
            Err(e) => return self.report_error(e, cx),
        };
        if plan.writes().next().is_none() {
            let message = if plan.kept().next().is_some() {
                format!("Nothing to undo: every file “{}” changed has changed again since.", plan.summary)
            } else {
                format!("“{}” is already undone.", plan.summary)
            };
            return self.report(message.into(), cx);
        }
        let title = format!("Undo “{}”?", plan.summary);
        let description = describe_plan(&plan);
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, plan) = (this.clone(), plan.clone());
            alert.confirm().title(title.clone()).description(description.clone()).ok_text("Undo task").on_ok(
                move |_, window, cx| {
                    this.update(cx, |this, cx| this.undo_agent_task(&plan, window, cx)).ok();
                    true
                },
            )
        });
    }

    /// Undo the task `shown` was planned for. The plan is made again first,
    /// against the files as they are now, since an agent or the writer may
    /// have changed one while the dialog was open: a file changed since is
    /// then kept, never overwritten.
    pub(super) fn undo_agent_task(&mut self, shown: &UndoPlan, window: &mut Window, cx: &mut Context<Self>) {
        self.save_now(cx);
        let plan = match undo::plan(self.project.root(), &shown.commit) {
            Ok(plan) => plan,
            Err(e) => return self.report_error(e, cx),
        };
        if let Err(e) = plan.apply(self.project.root()) {
            return self.report_error(e, cx);
        }
        self.refresh_from_disk(window, cx);
        self.commit_blocking(Some(format!("Undid agent task: {}", plan.summary)), cx);
        let kept: Vec<&str> = plan.kept().map(|s| s.path.as_str()).collect();
        if kept.is_empty() {
            self.report_info(format!("Undid “{}”.", plan.summary).into(), None, cx);
        } else {
            let detail = format!("Changed since, so left as they are: {}", kept.join(", "));
            let message = format!("Undid “{}”; {} left as they are.", plan.summary, files(kept.len()));
            self.report_info(message.into(), Some(detail.into()), cx);
        }
    }

    /// Open a file a commit changed, if the app can open it.
    pub(super) fn open_history_file(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.item_for_path(path) {
            Some(item) => self.open_item(item, false, window, cx),
            None => self.report(format!("{path} isn't something Longhand opens, or no longer exists.").into(), cx),
        }
    }

    /// Open the first file `commit` changed that the app can open.
    pub(super) fn open_history_commit(&mut self, commit: &str, window: &mut Window, cx: &mut Context<Self>) {
        let changes = match history::changes(self.project.root(), commit) {
            Ok(changes) => changes,
            Err(e) => return self.report_error(e, cx),
        };
        match changes.iter().find_map(|c| self.item_for_path(&c.path)) {
            Some(item) => self.open_item(item, false, window, cx),
            None => self.report("Nothing this commit changed is something Longhand opens.".into(), cx),
        }
    }

    /// The binder item a project file is, if it still exists.
    fn item_for_path(&self, path: &str) -> Option<BinderRef> {
        let in_dir = |dir: &str, ext: &str| -> Option<Slug> {
            let rest = path.strip_prefix(dir)?.strip_prefix('/')?;
            let stem = rest.strip_suffix(ext)?;
            (!stem.contains('/')).then(|| Slug::new(stem).ok()).flatten()
        };
        if let Some(id) = in_dir(SCENES_DIR, ".html").or_else(|| in_dir(longhand_core::annotation::ANNOTATIONS_DIR, ".jsonl")) {
            self.project.scene(&id).map(|_| BinderRef::Scene(id))
        } else if let Some(id) = in_dir(TYPES_DIR, ".toml") {
            self.project.entity_type(&id).map(|_| BinderRef::EntityType(id))
        } else if let Some(id) = in_dir(CALENDARS_DIR, ".toml") {
            self.project.calendars().get(&id).map(|_| BinderRef::Calendar(id))
        } else if let Some(id) = in_dir(RecordKind::Event.dir(), ".toml") {
            self.project.record::<longhand_core::story::Event>(&id).map(|_| BinderRef::Event(id))
        } else if let Some(id) = in_dir(RecordKind::Fact.dir(), ".toml") {
            self.project.record::<longhand_core::story::Fact>(&id).map(|_| BinderRef::Fact(id))
        } else if let Some(id) = in_dir(RecordKind::Thread.dir(), ".toml") {
            self.project.record::<longhand_core::story::Thread>(&id).map(|_| BinderRef::Thread(id))
        } else if let Some(id) = in_dir(longhand_core::issue::ISSUES_DIR, ".toml") {
            self.project.finding(&id).map(|_| BinderRef::Finding(id))
        } else if path.starts_with("research/") {
            let item = BinderRef::Research(path.to_owned());
            self.exists(&item).then_some(item)
        } else if let Some(note) = NotePath::from_project(path) {
            self.project.note(&note).map(|_| BinderRef::Note(note))
        } else {
            let file = Path::new(path);
            let stem = file.file_stem()?.to_str()?;
            let id = Slug::new(stem).ok()?;
            let entity = path.starts_with("codex/") && path.ends_with(".md");
            entity.then(|| self.project.entity(&id).map(|_| BinderRef::Entity(id))).flatten()
        }
    }
}

/// What undoing will do, for the confirmation.
fn describe_plan(plan: &UndoPlan) -> String {
    let count = |f: fn(&UndoAction) -> bool| plan.steps.iter().filter(|s| f(&s.action)).count();
    let restored = count(|a| matches!(a, UndoAction::Restore(_)));
    let deleted = count(|a| matches!(a, UndoAction::Delete | UndoAction::Merge(None)));
    let merged = count(|a| matches!(a, UndoAction::Merge(Some(_))));
    let mut parts = Vec::new();
    if restored > 0 {
        parts.push(format!("{} put back as they were before the task", files(restored)));
    }
    if deleted > 0 {
        parts.push(format!("{} the task added deleted", files(deleted)));
    }
    if merged > 0 {
        parts.push(format!("the task's comments taken out of {}, keeping newer ones", files(merged)));
    }
    let mut text = format!("{}.", capitalize(&parts.join("; ")));
    let kept: Vec<&str> = plan.kept().map(|s| s.path.as_str()).collect();
    if !kept.is_empty() {
        text.push_str(&format!(" Changed since, so left as they are: {}.", kept.join(", ")));
    }
    text.push_str(" Your work is committed first, and the task stays in History.");
    text
}

fn files(n: usize) -> String {
    if n == 1 { "1 file".to_owned() } else { format!("{n} files") }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// "Scene Dockside" → "scene Dockside", for the middle of a sentence.
fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}
