//! The story views and records in the workspace
//! (`docs/design/ui/views/README.md`): opening record sheets and calendars
//! (the views are in `story_doc`), saving them, and the commands that make,
//! change and review story records.

use std::rc::Rc;

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::calendar::GREGORIAN_TOML;
use longhand_core::story::{Event, Fact, RecordKind, Thread};

use super::{
    Doc, MarkUpToDate, NewCalendar, NewEvent, NewFact, NewThread, OpenDoc, TrackCodexFact, Workspace,
};
use super::binder_panel::Landing;
use crate::binder::BinderRef;
use crate::story::calendar_editor::CalendarEditor;
use crate::story::record_sheet::RecordSheet;
use crate::story::{AnyRecord, StoryEvent};

impl Workspace {
    /// Open an event, fact or thread in a record sheet.
    pub(super) fn open_record(
        &mut self,
        kind: RecordKind,
        id: Slug,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind == RecordKind::Event {
            self.open_entity(id, focus, window, cx);
            return;
        }
        let target = BinderRef::story(kind, id.clone());
        if !self.show_open(&target, window, cx) {
            let again = id.clone();
            if !self.may_open(move |this, window, cx| this.open_record(kind, again, focus, window, cx), window, cx) {
                return;
            }
            let record = match kind {
                RecordKind::Event => self.project.record::<Event>(&id).cloned().map(AnyRecord::Event),
                RecordKind::Fact => self.project.record::<Fact>(&id).cloned().map(AnyRecord::Fact),
                RecordKind::Thread => self.project.record::<Thread>(&id).cloned().map(AnyRecord::Thread),
            };
            let Some(record) = record else { return };
            let sheet = cx.new(|cx| RecordSheet::new(record, &self.project, window, cx));
            let subscription =
                cx.subscribe_in(&sheet, window, |this, sheet, event, window, cx| {
                    this.on_story_event(sheet.entity_id(), event, window, cx);
                });
            self.set_open(OpenDoc { target, doc: Doc::Record(sheet), _subscription: subscription }, cx);
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    /// Open a calendar's text; the built-in Gregorian read-only.
    pub(super) fn open_calendar(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::Calendar(id.clone());
        if !self.show_open(&target, window, cx) {
            let again = id.clone();
            if !self.may_open(move |this, window, cx| this.open_calendar(again, focus, window, cx), window, cx) {
                return;
            }
            let text = match self.project.calendar_text(&id) {
                Some(text) => text.to_owned(),
                None if self.project.calendars().get(&id).is_some() => GREGORIAN_TOML.to_owned(),
                None => return,
            };
            let editor = cx.new(|cx| CalendarEditor::new(id, text, &self.project, window, cx));
            let subscription =
                cx.subscribe_in(&editor, window, |this, editor, event, window, cx| {
                    this.on_story_event(editor.entity_id(), event, window, cx);
                });
            self.set_open(OpenDoc { target, doc: Doc::Calendar(editor), _subscription: subscription }, cx);
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    /// What the story view or sheet `from` says.
    pub(super) fn on_story_event(
        &mut self,
        from: EntityId,
        event: &StoryEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let from_progress_modal = self.progress_dialog.as_ref().is_some_and(|d| d.entity_id() == from);
        match event {
            // The document beside was brought up to date, not used.
            StoryEvent::Selected(selection) if self.is_doc_beside(from) => {
                if let Some(beside) = self.beside.as_deref_mut() {
                    beside.story_selection = selection.clone();
                }
                return;
            }
            StoryEvent::Changed if from_progress_modal => {
                self.save_progress_dialog(cx);
                return;
            }
            StoryEvent::Selected(_) | StoryEvent::Changed | StoryEvent::StateChanged => {}
            StoryEvent::Open(_)
            | StoryEvent::OpenToSide(_)
            | StoryEvent::OpenPassage(_) if from_progress_modal => {
                self.close_progress_modal(window, cx);
            }
            StoryEvent::Open(_)
            | StoryEvent::OpenToSide(_)
            | StoryEvent::OpenPassage(_)
            | StoryEvent::OpenDocument { .. }
            | StoryEvent::MountEditor { .. }
            | StoryEvent::NewChildSection { .. }
            | StoryEvent::ScopeSection(_)
            | StoryEvent::ShowInFolder(_)
            | StoryEvent::SectionSynopsis { .. }
            | StoryEvent::RenameSection { .. }
            | StoryEvent::AddItem { .. }
            | StoryEvent::DeleteItem(_)
            | StoryEvent::SetDefaultCalendar(_)
            | StoryEvent::CustomizeBuiltinCalendar(_)
            | StoryEvent::PromoteFieldFact
            | StoryEvent::AddCharacterKnowledge { .. }
            | StoryEvent::SaveFact(_)
            | StoryEvent::MarkUpToDate(_)
            | StoryEvent::ReviewFact(_)
            | StoryEvent::DocumentMeta(_)
            | StoryEvent::BatchDocumentMeta(_)
            | StoryEvent::PlaceDocument { .. }
            | StoryEvent::PlaceDocuments { .. }
            | StoryEvent::ReorderCards(_)
            | StoryEvent::InsertDocument { .. }
            | StoryEvent::DuplicateDocument(_)
            | StoryEvent::PickForDocument(_)
            | StoryEvent::OutlineThread(_)
            | StoryEvent::FilterDocuments(_)
            | StoryEvent::ChooseTime
            | StoryEvent::SetStage(..)
            | StoryEvent::ProgressFeedback(..)
            | StoryEvent::ProgressSnapshot
            | StoryEvent::SelectRevisionScope(_)
            | StoryEvent::Create(_) => self.lead_from(from, window, cx),
        }
        match event {
            StoryEvent::Open(item) => self.open_item(item.clone(), true, window, cx),
            StoryEvent::OpenToSide(item) => self.open_to_side(item.clone(), window, cx),
            StoryEvent::OpenPassage(id) => self.open_passage(id, None, window, cx),
            StoryEvent::OpenDocument { scene, at } => self.edit_while_reading(scene, *at, window, cx),
            StoryEvent::MountEditor { scene, at } => {
                if let Some(crate::manuscript::ManuscriptDoc::Reading(view)) = self.manuscript().cloned() {
                    self.mount_inline_editor(&view, scene, *at, window, cx);
                }
            }
            StoryEvent::NewChildSection { level } => {
                self.new_child_from_reader(level, window, cx);
            }
            StoryEvent::ScopeSection(section) => {
                self.scope_manuscript(section.clone(), window, cx);
            }
            StoryEvent::ShowInFolder(item) => {
                self.show_in_folder(item, window, cx);
                if let Some(doc) = self.manuscript() {
                    doc.flash_item(item, cx);
                }
            }
            StoryEvent::SectionSynopsis { section, synopsis } => {
                self.section_synopsis_edited(section, synopsis, cx);
            }
            StoryEvent::RenameSection { section, title } => {
                if let Err(e) = self.project.rename_section(section, title) {
                    self.report_error(e, cx);
                } else {
                    self.structure_changed(cx);
                }
            }
            StoryEvent::AddItem { parent, level } => {
                self.add_item_in(parent.clone(), level, window, cx);
            }
            StoryEvent::DeleteItem(item) => {
                if self.can_delete(item) {
                    self.ask_to_delete(item.clone(), window, cx);
                }
            }
            StoryEvent::SetDefaultCalendar(id) => {
                match self.project.set_default_calendar(Some(id)) {
                    Ok(()) => {
                        self.story_changed(cx);
                        self.schedule_commit(cx);
                    }
                    Err(e) => self.report_error(e, cx),
                }
            }
            StoryEvent::CustomizeBuiltinCalendar(id) => {
                if self.project.calendar_text(id).is_none() {
                    let name = self
                        .project
                        .calendars()
                        .get(id)
                        .map_or_else(|| "Gregorian".to_owned(), |c| c.name.clone());
                    let text = longhand_core::story::CalendarSystem::Gregorian.toml_template(&name);
                    match self.project.save_calendar_text(id, &text) {
                        Ok(()) => {
                            self.story_changed(cx);
                            self.schedule_commit(cx);
                            self.reopen(true, window, cx);
                        }
                        Err(e) => self.report_error(e, cx),
                    }
                }
            }
            StoryEvent::PromoteFieldFact => self.open_promote_field_fact_picker(window, cx),
            StoryEvent::AddCharacterKnowledge { fact, anchor } => {
                self.open_add_knowledge_character_picker(fact.clone(), anchor.clone(), window, cx);
            }
            StoryEvent::Selected(selection) => {
                if self.pane.story_selection != *selection {
                    // Edits to the document shown before are written first.
                    self.save_now(cx);
                    self.pane.story_selection = selection.clone();
                    self.follow_in_binder(selection.as_ref(), cx);
                    self.inspector_dirty = true;
                    cx.notify();
                }
            }
            StoryEvent::Changed => self.schedule_save(window, cx),
            StoryEvent::SaveFact(fact) => match self.project.save_record(fact.as_ref().clone()) {
                Ok(()) => {
                    self.story_changed(cx);
                    self.schedule_commit(cx);
                }
                Err(e) => self.report_error(e, cx),
            },
            StoryEvent::MarkUpToDate(record) => self.mark_up_to_date(record.clone(), cx),
            StoryEvent::ReviewFact(id) => self.review_fact(id, window, cx),
            StoryEvent::Create(create) => self.create_for(create, window, cx),
            StoryEvent::DocumentMeta(meta) => {
                self.inspector_dirty = true;
                self.document_meta_edited(meta, window, cx);
            }
            StoryEvent::BatchDocumentMeta(metas) => {
                self.inspector_dirty = true;
                for meta in metas {
                    self.document_meta_edited(meta, window, cx);
                }
            }
            StoryEvent::PlaceDocument { scene, section, at } => {
                let landing = Landing::Scene { section: section.clone(), at: *at };
                self.land(&BinderRef::Document(scene.clone()), landing, window, cx);
            }
            StoryEvent::PlaceDocuments { scenes, section, at } => {
                self.place_documents(scenes, section, *at, window, cx);
            }
            StoryEvent::ReorderCards(movement) => self.reorder_cards(movement, window, cx),
            StoryEvent::InsertDocument { section, at } => {
                self.insert_scene_at(section, *at, window, cx);
            }
            StoryEvent::DuplicateDocument(scene) => {
                self.duplicate_document(scene, cx);
            }
            StoryEvent::ChooseTime => self.choose_event_time(window, cx),
            StoryEvent::PickForDocument(what) => self.pick_for_document(*what, window, cx),
            StoryEvent::OutlineThread(id) => {
                let mut filters = self.planning.filters.clone();
                filters.thread = Some(id.clone());
                self.filter_documents(filters, cx);
                self.switch_manuscript(crate::binder::ManuscriptView::Outline, window, cx);
            }
            StoryEvent::FilterDocuments(filters) => self.filter_documents(filters.clone(), cx),
            StoryEvent::SetStage(book, stage) => self.set_stage(book.as_ref(), *stage, cx),
            StoryEvent::ProgressSnapshot => {
                self.close_progress_modal(window, cx);
                self.on_save_snapshot(&super::snapshots::SaveSnapshot, window, cx);
            }
            StoryEvent::ProgressFeedback(book, kind, outcome, checks) => {
                self.close_progress_modal(window, cx);
                self.open_view(crate::binder::StoryView::Issues, true, window, cx);
                if let Some(view) = self.issues() {
                    view.update(cx, |view, cx| view.show_progress(book.clone(), *kind, *outcome, *checks, window, cx));
                }
            }
            StoryEvent::SelectRevisionScope(book) => {
                self.writing.progress.book = book.clone();
                self.progress_settings_changed(cx);
            }
            StoryEvent::StateChanged => {
                if matches!(self.manuscript(), Some(crate::manuscript::ManuscriptDoc::Threads(_))) {
                    self.refresh_open_view(cx);
                } else if matches!(self.pane.open.as_ref().map(|open| &open.doc), Some(Doc::Knowledge(_))) {
                    // A scrub or order change can affect every state without selecting another fact.
                    self.inspector_dirty = true;
                    cx.notify();
                }
                self.persist_ui_state(cx);
            }
        }
    }

    /// After story records, documents' times or threads, or the Codex changed:
    /// refresh the binder, the inspector, Review and the open view or
    /// sheet.
    pub(super) fn story_changed(&mut self, cx: &mut Context<Self>) {
        self.clear_story_cache();
        if *self.cards.calendars != *self.project.calendars() {
            self.cards.calendars = Rc::new(self.project.calendars().clone());
            self.refresh_open_doc(cx);
        }
        match self.pane.open.as_ref().map(|open| &open.doc) {
            Some(Doc::Record(sheet)) => sheet.update(cx, |sheet, cx| sheet.project_changed(&self.project, cx)),
            Some(Doc::Calendar(editor)) => editor.update(cx, |editor, cx| editor.project_changed(&self.project, cx)),
            _ => self.refresh_open_view(cx),
        }
        self.refresh_sheet_knowledge(cx);
        self.sync_issues(cx);
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.update_stale(cx);
        self.refresh_binder(cx);
    }

    /// Save the open record sheet or calendar, if it's one. `None` if the
    /// open document is something else.
    pub(super) fn save_story_doc(&mut self, cx: &mut Context<Self>) -> Option<Result<bool, super::SaveError>> {
        let (record_sheet, calendar) = match &self.pane.open.as_ref()?.doc {
            Doc::Record(sheet) => (Some(sheet.clone()), None),
            Doc::Calendar(editor) => (None, Some(editor.clone())),
            Doc::Document(_)
            | Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Research(_) | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => return None,
        };
        Some(match (record_sheet, calendar) {
            (Some(sheet), _) => {
                let record = sheet.read(cx).record(cx);
                let result = match record.clone() {
                    AnyRecord::Event(r) => self.save_if_changed(r),
                    AnyRecord::Fact(r) => self.save_if_changed(r),
                    AnyRecord::Thread(r) => self.save_if_changed(r),
                };
                if let (Ok(true), Some(provenance)) = (&result, self.record_provenance(&record)) {
                    sheet.update(cx, |sheet, cx| sheet.set_provenance(provenance, cx));
                }
                result
            }
            (None, Some(editor)) => {
                let editor = editor.read(cx);
                let (id, text) = (editor.id().clone(), editor.text(cx));
                if editor.is_read_only() || self.project.calendar_text(&id) == Some(text.as_str()) {
                    Ok(false)
                } else if let Err(problem) = editor.preview() {
                    Err(super::SaveError::Invalid(problem.message.clone()))
                } else {
                    self.project.save_calendar_text(&id, &text).map(|()| true).map_err(super::SaveError::from)
                }
            }
            (None, None) => return None,
        })
    }

    fn save_if_changed<R: longhand_core::project::Stored + PartialEq>(
        &mut self,
        record: R,
    ) -> Result<bool, super::SaveError> {
        if self.project.record::<R>(record.id()) == Some(&record) {
            return Ok(false);
        }
        self.project.save_record(record).map(|()| true).map_err(super::SaveError::from)
    }

    pub(super) fn record_provenance(&self, record: &AnyRecord) -> Option<longhand_core::entity::Provenance> {
        use longhand_core::story::StoryRecord as _;
        match record {
            AnyRecord::Event(r) => self.project.record::<Event>(&r.id).map(|r| r.provenance()),
            AnyRecord::Fact(r) => self.project.record::<Fact>(&r.id).map(|r| r.provenance()),
            AnyRecord::Thread(r) => self.project.record::<Thread>(&r.id).map(|r| r.provenance()),
        }
    }

    /// "Keep mine" for a record sheet or calendar.
    pub(super) fn keep_story_doc(&mut self, cx: &mut Context<Self>) -> Option<longhand_core::Result<()>> {
        let record = match &self.pane.open.as_ref()?.doc {
            Doc::Record(sheet) => Some(sheet.read(cx).record(cx)),
            Doc::Calendar(_) => None,
            Doc::Document(_)
            | Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Research(_) | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => return None,
        };
        Some(match record {
            Some(record) => match record {
                AnyRecord::Event(r) => self.project.overwrite_record(r),
                AnyRecord::Fact(r) => self.project.overwrite_record(r),
                AnyRecord::Thread(r) => self.project.overwrite_record(r),
            },
            None => {
                let Some(Doc::Calendar(editor)) = self.pane.open.as_ref().map(|open| &open.doc) else { return None };
                let editor = editor.read(cx);
                let (id, text) = (editor.id().clone(), editor.text(cx));
                self.project.save_calendar_text(&id, &text)
            }
        })
    }

    // ---- Commands -----------------------------------------------------------

    pub(super) fn on_new_event(&mut self, _: &NewEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.new_record(RecordKind::Event, window, cx);
    }

    pub(super) fn on_new_fact(&mut self, _: &NewFact, window: &mut Window, cx: &mut Context<Self>) {
        let init = super::fact_groups::FactBuilderInit {
            subject: self.target_entity(cx),
            open_after_create: true,
            ..super::fact_groups::FactBuilderInit::default()
        };
        self.open_fact_builder(init, window, cx);
    }

    pub(super) fn on_track_codex_fact(&mut self, _: &TrackCodexFact, window: &mut Window, cx: &mut Context<Self>) {
        self.open_view(crate::binder::StoryView::Knowledge, true, window, cx);
        if matches!(self.pane.open.as_ref().map(|open| &open.doc), Some(Doc::Knowledge(_))) {
            self.open_promote_field_fact_picker(window, cx);
        }
    }

    pub(super) fn on_new_thread(&mut self, _: &NewThread, window: &mut Window, cx: &mut Context<Self>) {
        self.new_record(RecordKind::Thread, window, cx);
    }

    pub(super) fn on_new_calendar(&mut self, _: &NewCalendar, window: &mut Window, cx: &mut Context<Self>) {
        self.new_calendar(window, cx);
    }

    /// Mark up to date the binder's selection, or the open record or
    /// entity, or the record selected in the open view.
    pub(super) fn on_mark_up_to_date(&mut self, _: &MarkUpToDate, _: &mut Window, cx: &mut Context<Self>) {
        match self.up_to_date_target(cx) {
            Some(record) => self.mark_up_to_date(record, cx),
            None => self.report("Select an entry, event, fact or thread to mark up to date.".into(), cx),
        }
    }
}
