//! Following changes made to the project folder outside the app: agents
//! through the MCP server, a text editor, git
//! (`docs/design/agents/conflicts.md`, "In the app").
//!
//! A `notify` watcher on the project folder raises a [`Signal`] from its
//! own thread; the workspace waits for it on the main thread and, once no
//! event came for [`DEBOUNCE`], calls [`Workspace::refresh_from_disk`]:
//! [`longhand_core::Project::refresh`] identifies the changes to apply.
//!
//! - The open document changed on disk: with no unsaved edits it is opened
//!   again from the project (cursor kept); with unsaved edits the save
//!   state becomes [`SaveState::Conflict`] at once, so autosave stops and
//!   the status bar offers **Reload from disk** / **Keep mine**. Keep mine
//!   writes over the file without the on-disk check (which no longer
//!   fires: the project now holds the disk version).
//! - Merge changes to the open document's annotations into the live editor
//!   without prompting (`ProseEditor::merge_annotations`).
//! - A deleted document closes if clean. A dirty pane stays open for recovery.
//! - Entry or type changes refresh the binder, links, cards and checker
//!   through `codex_changed`. Document and structure changes refresh the
//!   binder. Manifest changes refresh the checker. Issues, suggestions and
//!   annotations refresh the feedback shown in Review and Issues.
//!
//! Longhand's own writes raise events too; `refresh` finds nothing changed
//! for them, so they cost a directory scan and a few stats.

use std::collections::BTreeSet;
use std::future::poll_fn;
use std::path::{Component, Path};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use std::time::Duration;

use gpui_kit::*;
use longhand_core::annotation::DocumentAnnotations;
use longhand_core::{ExternalChanges, Slug};
use notify::event::{AccessKind, AccessMode};
use notify::{Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher as _};

use super::{Doc, SaveState, Workspace};
use crate::binder::BinderRef;

/// How long the folder must be quiet before the workspace looks at it.
pub(super) const DEBOUNCE: Duration = Duration::from_millis(200);

/// The folder watcher and the task that follows it; dropping it stops both.
pub(super) struct FolderWatcher {
    _watcher: RecommendedWatcher,
    _task: Task<()>,
}

/// Raised on the watcher's thread, awaited on the main thread.
#[derive(Default)]
pub(crate) struct Signal {
    state: Mutex<SignalState>,
}

#[derive(Default)]
struct SignalState {
    raised: bool,
    waker: Option<Waker>,
}

impl Signal {
    pub(crate) fn raise(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.raised = true;
        if let Some(waker) = state.waker.take() {
            waker.wake();
        }
    }

    /// Whether it was raised since last taken; lowers it.
    pub(crate) fn take(&self) -> bool {
        std::mem::take(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()).raised)
    }

    /// Wait until it is raised, and lower it.
    async fn wait(&self) {
        poll_fn(|cx| {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if std::mem::take(&mut state.raised) {
                Poll::Ready(())
            } else {
                state.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        })
        .await
    }
}

/// Watch `root` recursively, raising `signal` for every event that can
/// matter to the project ([`is_relevant`]).
pub(crate) fn watch(root: &Path, signal: Arc<Signal>) -> notify::Result<RecommendedWatcher> {
    let base = root.to_path_buf();
    let handler = move |event: notify::Result<Event>| match event {
        Ok(event) if is_relevant(&base, &event) => signal.raise(),
        Ok(_) => {}
        // Events may have been lost (a queue overflow): look anyway.
        Err(_) => signal.raise(),
    };
    // No open events: `refresh` reads files, and must not wake itself up.
    let config = notify::Config::default().with_event_kinds(EventKindMask::CORE | EventKindMask::ACCESS_CLOSE);
    let mut watcher = RecommendedWatcher::new(handler, config)?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    Ok(watcher)
}

/// Whether an event can change the project: not a read, and about a file
/// that isn't hidden (`.git/`, our `.name.tmp` files), an editor's swap or
/// backup file, or an export (`exports/`).
pub(crate) fn is_relevant(root: &Path, event: &Event) -> bool {
    match event.kind {
        EventKind::Access(AccessKind::Close(AccessMode::Write)) => {}
        EventKind::Access(_) => return false,
        EventKind::Any | EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) | EventKind::Other => {}
    }
    event.paths.is_empty() || event.paths.iter().any(|path| is_project_path(root, path))
}

fn is_project_path(root: &Path, path: &Path) -> bool {
    let relative = path.strip_prefix(root).unwrap_or(path);
    if relative.file_name().is_some_and(|name| name == ".gitignore") || relative.starts_with("research") {
        return !relative.components().any(|c| c.as_os_str() == ".git");
    }
    let hidden = relative.components().any(|c| match c {
        Component::Normal(name) => {
            let name = name.to_string_lossy();
            name.starts_with('.') || name == "target"
        }
        Component::Prefix(_) | Component::RootDir | Component::CurDir | Component::ParentDir => false,
    });
    let name = relative.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    let scratch = name.ends_with('~')
        || name.ends_with(".swp")
        || name.ends_with(".swx")
        || name.ends_with(".tmp")
        || name.starts_with('#')
        || name == "4913"; // Vim's test file
    let export = relative.starts_with(super::export::EXPORTS_DIR);
    !hidden && !scratch && !export
}

impl Workspace {
    /// Start following changes to the project folder. Logs and does
    /// nothing if the folder can't be watched.
    pub(super) fn watch_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let signal = Arc::new(Signal::default());
        let watcher = match watch(self.project.root(), signal.clone()) {
            Ok(watcher) => watcher,
            Err(e) => {
                eprintln!("longhand: can't watch {} for changes: {e}", self.project.root().display());
                return;
            }
        };
        let task = cx.spawn_in(window, async move |this, cx| {
            loop {
                signal.wait().await;
                // Until the folder has been quiet for a while.
                loop {
                    cx.background_executor().timer(DEBOUNCE).await;
                    if !signal.take() {
                        break;
                    }
                }
                if this.update_in(cx, |this, window, cx| this.refresh_from_disk(window, cx)).is_err() {
                    break;
                }
            }
        });
        self.folder_watcher = Some(FolderWatcher { _watcher: watcher, _task: task });
    }

    /// Pick up whatever changed in the project folder, and follow it.
    pub(crate) fn refresh_from_disk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Keep the pre-refresh annotations as the common base for merging
        // external changes with unsaved edits (docs/spec/persistence.md#save-015).
        let base = self.open_document_id().map(|id| self.project.annotations(id));
        let known = self.project.problems.clone();
        self.check_missing(cx);
        self.in_other_pane(cx, Self::check_missing);
        let changes = self.project.refresh();
        self.reload_related(cx);
        for problem in self.project.problems.iter().filter(|p| !known.contains(p)) {
            eprintln!("longhand: {}: {}", problem.path.display(), problem.message);
        }
        if !changes.is_empty() {
            self.apply_external_changes(&changes, base, window, cx);
            if (changes.manifest || changes.structure || !changes.documents.is_empty() || !changes.entities.is_empty())
                && let Some(dialog) = self.export_dialog.as_ref().and_then(WeakEntity::upgrade)
            {
                dialog.update(cx, |d, cx| {
                    #[cfg(feature = "pdf")]
                    d.refresh_edition(&self.project, window, cx);
                    d.source_changed(cx);
                });
            }
            self.search_changed(cx);
        }
        self.refresh_research_status(cx);
        // A changed file: History's Compared with now, or a commit made
        // along with it.
        self.history_changed(cx);
        // `stats/sessions.jsonl` isn't part of the project's model: Progress
        // reads it again (after a merge, say), whatever changed.
        self.read_session_totals();
        self.refresh_datasets(cx);
        self.refresh_progress(cx);
        // `longhand.toml` may have changed, or broken, or been fixed.
        self.novel_settings_reload(cx);
    }

    /// Apply changes from [`longhand_core::Project::refresh`]. `base` holds the active
    /// document's annotations before refresh.
    pub(crate) fn apply_external_changes(
        &mut self,
        changes: &ExternalChanges,
        base: Option<DocumentAnnotations>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if changes.manifest || changes.structure || !changes.documents.is_empty() || !changes.entities.is_empty() {
            self.reading_mode_changed(window, cx);
        }
        self.follow_open_document(changes, base, window, cx);
        self.in_other_pane(cx, |this, cx| this.follow_open_document(changes, None, window, cx));
        self.beside_dirty = true;
        if !changes.entities.is_empty() || !changes.entity_types.is_empty() {
            self.codex_changed(cx);
        } else {
            if !changes.documents.is_empty() || changes.structure || !changes.notes.is_empty() || changes.note_folders || changes.research {
                self.refresh_binder(cx);
            }
            if changes.manifest {
                self.language_changed(cx);
            }
        }
        if changes.record_suggestions || !changes.annotations.is_empty() || !changes.entry_feedback.is_empty() || !changes.issues.is_empty() {
            self.review_changed(cx);
        }
        if changes.manifest {
            self.refresh_palette(cx);
            self.refresh_styles(cx);
            self.review_changed(cx);
        }
        // A document edit can change times, threads or the freshness of a source.
        let story = !changes.calendars.is_empty()
            || !changes.events.is_empty()
            || !changes.facts.is_empty()
            || !changes.threads.is_empty()
            || !changes.issues.is_empty()
            || !changes.documents.is_empty()
            || changes.structure
            || changes.manifest;
        if story {
            self.story_changed(cx);
        }
        if changes.world || !changes.routes.is_empty() {
            self.refresh_sheet_knowledge(cx);
        }
        self.inspector_dirty = true;
        cx.notify();
    }

    fn follow_open_document(
        &mut self,
        changes: &ExternalChanges,
        base: Option<DocumentAnnotations>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.check_missing(cx) { return; }
        let Some(open) = &self.pane.open else { return };
        let target = open.target.clone();
        // What the open document is, its id and whether it changed.
        let of = |what, id: &Slug, changed: &BTreeSet<Slug>| Some((what, id.to_string(), changed.contains(id)));
        let document = match &target {
            BinderRef::Document(id) => of("scene", id, &changes.documents),
            BinderRef::Entity(id) => of("entry", id, &changes.entities),
            BinderRef::EntityType(id) => of("type", id, &changes.entity_types),
            BinderRef::Calendar(id) => of("calendar", id, &changes.calendars),
            BinderRef::Event(id) => of("event", id, &changes.events),
            BinderRef::Fact(id) => of("fact", id, &changes.facts),
            BinderRef::Thread(id) => of("thread", id, &changes.threads),
            BinderRef::Research(path) => {
                let changed = matches!(&open.doc, Doc::Research(view) if view.read(cx).file_changed(self));
                Some(("research file", path.clone(), changed))
            }
            BinderRef::Note(path) => Some(("note", path.to_string(), changes.notes.contains(path))),
            // Views follow every change (`story_changed`); nothing to reload.
            BinderRef::Group(_) | BinderRef::Section(_) | BinderRef::View(_) | BinderRef::Manuscript(_) | BinderRef::Issue(_) | BinderRef::Manual | BinderRef::Settings | BinderRef::History | BinderRef::Import | BinderRef::ResearchFolder(_) | BinderRef::NoteFolder(_) => {
                None
            }
        };
        let changed = document.as_ref().is_some_and(|(_, _, changed)| *changed);
        // A sheet's form follows its type (and any ancestor type it inherits from).
        let type_changed = match &open.doc {
            Doc::Entity(sheet) => self.project.entity(sheet.read(cx).id()).is_some_and(|e| {
                changes.entity_types.iter().any(|t| self.project.entity_type_is_or_subtype_of(&e.meta().kind, t))
            }),
            Doc::Note(note) => note.content(cx).0.and_then(|fields| fields.kind()).is_some_and(|kind| {
                changes.entity_types.iter().any(|t| self.project.entity_type_is_or_subtype_of(&kind, t))
            }),
            Doc::Document(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => false,
        };
        // A Story view can hold pending inspector edits for a document.
        let inspected = self.pane.pending_meta.keys().any(|id| changes.documents.contains(id));
        let saved = matches!(self.pane.save_state, SaveState::Saved);

        if (changed || type_changed) && let Some(editor) = open.prose(cx)
            && editor.read(cx).has_typed_draft()
        {
            editor.update(cx, |editor, cx| editor.stale_draft(cx));
            return;
        }

        if saved && changed
            && !self.exists(&target)
            && let Some((what, id, _)) = document
        {
            self.close_open(cx);
            // A note is known by its path, so moving it looks the same.
            let gone = if matches!(what, "note" | "research file") { "moved or deleted" } else { "deleted" };
            self.report(format!("The open {what} {id} was {gone} outside Longhand.").into(), cx);
        } else if (changed || type_changed) && saved {
            let focus = self.prose_editor(cx).is_some_and(|editor| editor.read(cx).is_focused(window, cx));
            self.reopen(focus, window, cx);
        } else {
            if changed || inspected {
                // Refresh already accepted the disk version into the project.
                // Only the pane still knows there is a conflict. Stop autosave
                // until the writer decides (`docs/spec/persistence.md#save-012`).
                self.pane.pending_save = None;
                self.pane.save_state = SaveState::Conflict;
                self.record_local_save();
            }
            if let (BinderRef::Document(id), Some(base), Some(Doc::Document(editor))) =
                (&target, base, self.pane.open.as_ref().map(|open| &open.doc))
                && changes.annotations.contains(id)
                && let Some(scene) = self.project.document(id)
            {
                let theirs = self.project.annotations(id);
                editor.update(cx, |editor, cx| editor.merge_annotations(&base, &theirs, scene.prose(), cx));
            }
        }
    }

    /// Open the open document again from the project, keeping the cursor:
    /// after it was reloaded from disk.
    pub(super) fn reopen(&mut self, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.pane.open else { return };
        let target = open.target.clone();
        let prev_focus = window.focused(cx);
        let prev_sheet_mode = if let Doc::Entity(sheet) = &open.doc {
            Some(sheet.read(cx).mode())
        } else {
            None
        };
        let cursor = open.prose(cx).map_or(0, |editor| editor.read(cx).cursor(cx));
        let inspector_anyway = self.pane.inspector_anyway;
        let visited = self.pane.places.is_visited();
        self.close_open(cx);
        self.open_item(target, focus, window, cx);
        self.pane.inspector_anyway = inspector_anyway;
        if visited {
            self.pane.places.visited();
        }
        if let (Some(mode), Some(Doc::Entity(sheet))) = (prev_sheet_mode, self.pane.open.as_ref().map(|o| &o.doc)) {
            sheet.update(cx, |sheet, cx| sheet.set_mode(mode, window, cx));
        }
        if let Some(editor) = self.prose_editor(cx) {
            editor.update(cx, |editor, cx| editor.set_cursor(cursor, window, cx));
        }
        let in_sheet_view = matches!(
            self.pane.open.as_ref().map(|o| &o.doc),
            Some(Doc::Entity(sheet)) if sheet.read(cx).is_view_mode()
        );
        if !focus {
            if let Some(handle) = prev_focus {
                handle.focus(window, cx);
            } else if in_sheet_view {
                self.focus_open(window, cx);
            }
        } else if in_sheet_view {
            self.focus_open(window, cx);
        }
    }
}

#[cfg(test)]
mod tests;
