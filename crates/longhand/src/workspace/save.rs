//! Saving: the open document to disk (autosave, conflicts with changes made
//! outside the app) and the UI state.

use gpui_kit::*;
use longhand_core::Error;
use longhand_core::story::{Event, Fact, Thread};

use super::{AUTOSAVE_DELAY, Doc, Save, SaveState, Workspace, manual, settings};
use crate::binder::{BinderRef, StoryView};
use crate::ui_state::UiState;
use crate::zoom::Zoom;

impl Workspace {
    pub(super) fn on_save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.prose_editor(cx).filter(|e| e.read(cx).is_focused(window, cx));
        if !self.flush_typing(cx) { return; }
        if let Some(editor) = focused {
            editor.update(cx, |editor, cx| editor.focus(window, cx));
        }
        if let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|o| &o.doc)
            && !sheet.read(cx).is_view_mode()
        {
            let id = sheet.read(cx).id().clone();
            let sheet = sheet.clone();
            self.request_codex_save(&sheet, &id, window, cx);
            return;
        }
        let already_saved = !self.accept_inspector_draft(cx) && matches!(self.pane.save_state, SaveState::Saved);
        self.save_now(cx);
        if already_saved && matches!(self.pane.save_state, SaveState::Saved)
            && self.history_doc().is_some()
        {
            self.record_local_save();
        }
    }

    /// Mark the open document as having unsaved edits without scheduling an
    /// autosave (used for Codex entries, which require an explicit Save).
    pub(super) fn mark_unsaved(&mut self, cx: &mut Context<Self>) {
        if matches!(self.pane.save_state, SaveState::Conflict) {
            cx.notify();
            return;
        }
        self.pane.pending_save = None;
        self.pane.save_state = SaveState::Pending;
        cx.notify();
    }

    pub(super) fn schedule_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.schedule_save_inner(true, window, cx);
    }

    pub(super) fn schedule_save_prose(&mut self, notify: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.schedule_save_inner(notify, window, cx);
    }

    fn schedule_save_inner(&mut self, notify: bool, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.pane.save_state, SaveState::Conflict) {
            cx.notify();
            return;
        }
        let was_pending = matches!(self.pane.save_state, SaveState::Pending);
        self.pane.save_state = SaveState::Pending;
        self.pane.pending_save = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(AUTOSAVE_DELAY).await;
            this.update(cx, |this, cx| this.save_now(cx)).ok();
        }));
        self.schedule_commit(cx);
        self.search_changed(cx);
        if notify || !was_pending {
            cx.notify();
        }
    }

    /// Write the open document to disk if it changed.
    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        self.pane.pending_save = None;
        if self.pane.open.is_none() || matches!(self.pane.save_state, SaveState::Conflict) {
            return;
        }
        let mut codex_changed = false;
        if let Some(result) = self.save_story_doc(cx) {
            let changed = matches!(result, Ok(true));
            self.finish_save(result.map(|_| ()), false, cx);
            if changed {
                self.story_changed(cx);
            }
            return;
        }
        if let Some(result) = self.save_progress_doc(cx) {
            return self.finish_save(result, false, cx);
        }
        let Some(open) = &self.pane.open else { return };
        let result = match &open.doc {
            Doc::Scene(editor) => {
                let id = open.scene_id().expect("a scene").clone();
                if matches!(self.pane.save_state, SaveState::Saved)
                    && self.pending_meta.is_empty()
                    && self.project.scene(&id).is_some_and(|s| s.prose() == editor.read(cx).text_str())
                    && self.project.annotations_match(&id, editor.read(cx).annotations())
                {
                    return;
                }
                let text = editor.read(cx).text_str().to_owned();
                let words_before = self.project.scene_word_count(&id);
                let label = self.project.scene(&id).map(crate::scene_title::label);
                // The annotations' ranges refer to the editor's text, so they
                // are written after the prose.
                let annotations = editor.read(cx).annotations().clone();
                let result = self
                    .project
                    .save_scene_prose(&id, &text)
                    .and_then(|()| self.project.set_annotations(&id, annotations.clone()))
                    .and_then(|()| self.project.save_passages(&id, editor.read(cx).finding_passages()));
                if result.is_ok() {
                    let words_after = self.project.scene_word_count(&id);
                    // The running session counts the words (`writing`).
                    self.inspector_dirty = true;
                    // Someone else's annotations merged in on the way to disk.
                    let saved = self.project.annotations(&id);
                    if saved.to_jsonl(&text) != annotations.to_jsonl(&text) {
                        editor.update(cx, |editor, cx| editor.merge_annotations(&annotations, &saved, &text, cx));
                        self.review_changed(cx);
                    }
                    self.count_session_words(id.as_str(), words_before, words_after, cx);
                    self.review_dirty = true;
                    // The prose changed: records derived from it may be stale now.
                    self.update_stale(cx);
                    self.sync_findings(cx);
                    // A change to the opening words can rename an unnamed
                    // scene in the tree, including under an active filter.
                    if self.project.scene(&id).map(crate::scene_title::label) != label {
                        self.refresh_binder(cx);
                    }
                }
                result.map_err(SaveError::from)
            }
            Doc::Entity(sheet) => {
                let sheet = sheet.read(cx);
                let (mut meta, prose) = (sheet.meta(cx), sheet.prose(cx));
                // The writer's edits don't touch `source_hashes` (Mark up to
                // date and agents do): keep the project's.
                if let Some(entity) = self.project.entity(&meta.id) {
                    meta.source_hashes = entity.meta().source_hashes.clone();
                }
                let before = self.project.entity(&meta.id).map(|e| (e.meta().clone(), e.prose().to_owned()));
                let changed = before.as_ref().is_none_or(|(m, p)| m != &meta || p != &prose);
                let decisions = sheet.body().read(cx).annotations().ignored();
                let had_decisions = self.project.entry_annotations(&meta.id).is_some_and(|n| !n.ignored().is_empty());
                let result = self.project.save_entity(meta.clone(), &prose).and_then(|()| {
                    if had_decisions || !decisions.is_empty() {
                        self.project.save_proofreading(&longhand_core::review::Document::Entry(meta.id.clone()), decisions.to_vec())?;
                    }
                    Ok(())
                });
                if result.is_ok() && changed {
                    codex_changed = true;
                    let provenance = self.project.entity(&meta.id).map(|e| e.meta().provenance);
                    if let (Some(provenance), Doc::Entity(sheet)) = (provenance, &open.doc) {
                        sheet.update(cx, |sheet, cx| sheet.set_provenance(provenance, cx));
                    }
                }
                result.map_err(SaveError::from)
            }
            Doc::Note(note) => {
                open.note_path().map_or(Ok(()), |path| {
                    save_page(&mut self.project, path, note, false, cx)
                        .and_then(|()| self.project.save_note_decisions(path, open.prose(cx).expect("note editor").read(cx).annotations()))
                        .map_err(SaveError::from)
                })
            }
            Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(view)) => {
                let view = view.clone();
                if matches!(self.pane.save_state, SaveState::Saved)
                    && self.pending_meta.is_empty()
                    && !view.read(cx).has_dirty()
                {
                    return;
                }
                self.save_reading_editors(&view, cx)
            }
            Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => {
                if matches!(self.pane.save_state, SaveState::Saved) && self.pending_meta.is_empty() {
                    return;
                }
                Ok(())
            }
        };
        self.finish_save(result, codex_changed, cx);
        self.finish_entry_save(cx);
    }

    fn finish_entry_save(&mut self, cx: &mut Context<Self>) {
        if self.pane.is_saved()
            && let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|o| &o.doc)
            && !sheet.read(cx).is_view_mode()
        {
            self.edit_baselines.remove(sheet.read(cx).id());
            sheet.update(cx, |sheet, cx| sheet.set_view_mode(cx));
        }
    }

    /// Record how a save went, then what follows from it.
    fn finish_save(&mut self, result: Result<(), SaveError>, codex_changed: bool, cx: &mut Context<Self>) {
        // Merely opening or leaving an unchanged document isn't a new save.
        let edited = !matches!(self.pane.save_state, SaveState::Saved) || !self.pending_meta.is_empty();
        self.pane.save_state = match result {
            Ok(()) => SaveState::Saved,
            Err(SaveError::Core(Error::ChangedOnDisk(_))) => SaveState::Conflict,
            Err(SaveError::Core(e)) => SaveState::Failed(e.to_string().into()),
            Err(SaveError::Invalid(message)) => SaveState::Failed(format!("not saved: {message}").into()),
        };
        if matches!(self.pane.save_state, SaveState::Saved) {
            self.save_pending_meta(cx);
        }
        if edited || !matches!(self.pane.save_state, SaveState::Saved) {
            self.record_local_save();
        }
        if codex_changed {
            self.codex_changed(cx);
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    /// Resolve a conflict by reading the open document from disk, dropping
    /// the edits made in Longhand since the last save.
    pub(super) fn reload_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.pane.open else { return };
        let target = open.target.clone();
        let result = match &target {
            BinderRef::Scene(id) => self.project.reload_scene(id),
            BinderRef::Entity(id) => self.project.reload_entity(id),
            BinderRef::Event(id) => self.project.reload_record::<Event>(id),
            BinderRef::Fact(id) => self.project.reload_record::<Fact>(id),
            BinderRef::Thread(id) => self.project.reload_record::<Thread>(id),
            BinderRef::Note(path) => self.project.reload_note(path),
            BinderRef::Group(_)
            | BinderRef::Section(_)
            | BinderRef::EntityType(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Finding(_)
            | BinderRef::Calendar(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Research(_) | BinderRef::ResearchFolder(_) | BinderRef::NoteFolder(_) => Ok(()),
        };
        if let Err(e) = result.and_then(|()| self.reload_inspected_scenes()) {
            self.pane.save_state = SaveState::Failed(e.to_string().into());
            return cx.notify();
        }
        // This drops the inspector's unsaved edits too.
        self.reopen(true, window, cx);
        if matches!(target, BinderRef::Entity(_)) {
            self.codex_changed(cx);
        } else {
            self.refresh_binder(cx);
        }
    }

    /// Read again the scenes with unsaved edits made in the inspector from
    /// a story view, where the scene itself isn't open.
    fn reload_inspected_scenes(&mut self) -> longhand_core::Result<()> {
        let open = self.open_scene_id().cloned();
        for id in self.pending_meta.keys().filter(|id| open.as_ref() != Some(*id)) {
            self.project.reload_scene(id)?;
        }
        Ok(())
    }

    /// Resolve a conflict by writing Longhand's version over the file.
    /// Writes even though the project, having followed the change on disk
    /// (`external.rs`), no longer sees one.
    pub(super) fn keep_open(&mut self, cx: &mut Context<Self>) {
        let result = match self.keep_story_doc(cx) {
            Some(result) => result,
            None => self.keep_document(cx),
        };
        // So that the inspector's edits are written over what's there now.
        let result = result.and_then(|()| self.reload_inspected_scenes());
        self.pane.save_state = match result {
            Ok(()) => SaveState::Saved,
            Err(Error::ChangedOnDisk(_)) if self.open_note_path().is_some() => {
                self.report("The web reference block changed. Copy your edits to a separate file, then reload from disk.".into(), cx);
                SaveState::Conflict
            }
            Err(e) => SaveState::Failed(e.to_string().into()),
        };
        if matches!(self.pane.save_state, SaveState::Saved) {
            self.save_pending_meta(cx);
        }
        self.finish_entry_save(cx);
        self.record_local_save();
        cx.notify();
    }

    /// "Keep mine" for a scene, an entity sheet, a note or a type.
    fn keep_document(&mut self, cx: &mut Context<Self>) -> longhand_core::Result<()> {
        let Some(open) = &self.pane.open else { return Ok(()) };
        match &open.doc {
            Doc::Scene(editor) => {
                let id = open.scene_id().expect("a scene").clone();
                let text = editor.read(cx).text_str().to_owned();
                let annotations = editor.read(cx).annotations().clone();
                self.project
                    .overwrite_scene_prose(&id, &text)
                    .and_then(|()| self.project.set_annotations(&id, annotations))
                    .and_then(|()| self.project.save_passages(&id, editor.read(cx).finding_passages()))?;
                self.refresh_binder(cx);
                Ok(())
            }
            Doc::Entity(sheet) => {
                let sheet = sheet.read(cx);
                let (meta, prose) = (sheet.meta(cx), sheet.prose(cx));
                self.project.overwrite_entity(meta, &prose)
            }
            Doc::Note(note) => {
                open.note_path().map_or(Ok(()), |path| save_page(&mut self.project, path, note, true, cx))
            }
            Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => Ok(()),
        }
    }

    pub(super) fn persist_ui_state(&self, cx: &App) {
        // With the split view open, what was open before it: the import
        // isn't reopened.
        if self.aside || self.ui_state.is_none() {
            // Not about the pane that doesn't lead (or no UI state file in tests).
            return;
        }
        let item = match (&self.pane.open, &self.import) {
            (Some(open), Some(import)) if open.target == BinderRef::Import => {
                import.previous.as_ref().map(|p| p.id().to_string())
            }
            (open, _) => open.as_ref().map(|open| open.target.id().to_string()),
        };
        let cursor = self.prose_editor(cx).map_or(0, |editor| editor.read(cx).cursor(cx));
        let (binder, inspector, show_bottom_panel) = self.chosen_panels();
        let mut state = UiState {
            scene: self.open_scene_id().map(|id| id.to_string()),
            item,
            cursor,
            cursors: self.kept_cursors(cx),
            scrolls: self.kept_scrolls(cx),
            binder_tab: self.binder_tab,
            hide_binder: !binder,
            hide_inspector: !inspector,
            show_bottom_panel,
            bottom_tab: Some(self.bottom_panel.read(cx).tab().key().to_owned()),
            inspector_tab: Some(self.inspector.read(cx).tab().key().to_owned()),
            marks: self.chosen_marks(),
            toolbars: self.toolbars,
            pane_split: self.panels.saved_split(),
            show_empty_types: self.show_empty_types,
            inspector_collapsed: self.inspector.read(cx).collapsed_overrides(),
            history_scope: Some(self.history_view.read(cx).scope().key().to_owned()),
            recent_commands: self.recent_commands.clone(),
            last_type: self.last_type.as_ref().map(ToString::to_string),
            recent: self.recent_items.clone(),
            views: self.current_view_states(cx),
            story_view: Some(self.story_doc.views.last.key().to_owned()),
            manuscript_view: Some(self.manuscript_doc.last.key().to_owned()),
            progress: self.writing.progress.clone(),
            session: self.writing.running.clone(),
            export: self.export_state.clone(),
            search: self.search.ui_state(cx),
            draft: crate::editor::draft::Screen::current(cx),
            zoom: Some(Zoom::get(cx)).filter(|zoom| *zoom != Zoom::default()).map(Zoom::percent),
            ..UiState::default()
        };
        self.panels.save_to(&mut state);
        self.save_panes_to(&mut state);
        self.ui_state.save(&state);
    }

    /// The story views' remembered modes, the open view's as it is now.
    pub(super) fn current_view_states(&self, cx: &App) -> std::collections::BTreeMap<String, toml::Table> {
        let mut states = self.view_states.clone();
        if let Some((view, _)) = &self.settings {
            states.insert(settings::VIEW_KEY.to_owned(), settings::view_state(view.read(cx).page()));
        }
        self.save_reading_mode_place(&mut states);
        for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
            let (key, state) = match &open.doc {
                Doc::Timeline(v) => (StoryView::Timeline.key(), v.read(cx).view_state()),
                Doc::Knowledge(v) => (StoryView::Knowledge.key(), v.read(cx).view_state()),
                Doc::Issues(v) => (StoryView::Issues.key(), v.read(cx).view_state()),
                Doc::Manuscript(doc) => (doc.view().key(), doc.view_state(cx)),
                Doc::Manual(v) => (manual::VIEW_KEY, manual::view_state(&v.read(cx).location())),
                Doc::Scene(_)
                | Doc::Entity(_)
                | Doc::Note(_)
                | Doc::Record(_)
                | Doc::Calendar(_)
                | Doc::Progress(_)
                | Doc::History(_)
                | Doc::Research(_)
                | Doc::Import(_) => continue,
            };
            states.insert(key.to_owned(), state);
        }
        states
    }
}

/// Why the open document couldn't be saved.
pub(super) enum SaveError {
    Core(Error),
    /// The edited record or calendar is not valid yet.
    Invalid(String),
}

impl From<Error> for SaveError {
    fn from(e: Error) -> Self {
        Self::Core(e)
    }
}

fn save_page(
    project: &mut longhand_core::Project,
    path: &longhand_core::note::NotePath,
    doc: &super::doc::NoteDoc,
    keep: bool,
    cx: &mut Context<Workspace>,
) -> longhand_core::Result<()> {
    let (fields, prose) = doc.content(cx);
    let super::doc::NoteDoc::Text(editor) = doc else {
        return if keep {
            project.overwrite_note(path, fields.as_ref(), &prose)
        } else {
            project.save_note(path, fields.as_ref(), &prose)
        };
    };
    let body = editor.read(cx);
    let base = body.page_base.as_ref().expect("text pages retain their original file");
    project.save_text_page(path, base, &prose, body.repairing_page, keep)?;
    let saved = project.note(path).expect("a successful save caches the page");
    let changed = saved.to_text() != base.to_text();
    if !body.repairing_page && (saved.has_web_block() && saved.prose() != prose || saved.protected_range().is_some()) {
        editor.update(cx, |body, cx| {
            body.repairing_page = true;
            body.suspend_web(cx);
        });
    }
    if changed {
        editor.update(cx, |body, _| body.page_base = Some(saved.clone()));
    }
    Ok(())
}
