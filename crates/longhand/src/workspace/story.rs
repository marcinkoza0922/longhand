//! The story views and records in the workspace
//! (`docs/design/ui/views/README.md`): opening the timeline, the knowledge
//! matrix, the thread graph, record sheets and calendars; saving them;
//! the commands that make, change and review story records.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::calendar::GREGORIAN_TOML;
use longhand_core::story::{Event, Fact, RecordKind, Thread};

use super::{
    Doc, MarkUpToDate, NewCalendar, NewEvent, NewFact, NewThread, OpenDoc, OpenKnowledge, OpenThreads, OpenTimeline,
    Workspace,
};
use crate::binder::{BinderRef, StoryView};
use crate::story::calendar_editor::CalendarEditor;
use crate::story::knowledge_view::KnowledgeView;
use crate::story::record_sheet::RecordSheet;
use crate::story::thread_graph::ThreadGraph;
use crate::story::timeline_view::TimelineView;
use crate::story::{AnyRecord, StoryEvent};

impl Workspace {
    /// Open the timeline, the knowledge matrix or the thread graph.
    pub(super) fn open_view(&mut self, view: StoryView, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::View(view);
        if !self.is_open(&target) {
            if !self.may_open(move |this, window, cx| this.open_view(view, focus, window, cx), window, cx) {
                return;
            }
            let state = self.view_states.get(view.key()).cloned().unwrap_or_default();
            let (doc, subscription) = match view {
                StoryView::Timeline => {
                    let v = cx.new(|cx| {
                        let mut v = TimelineView::new(&self.project, window, cx);
                        v.restore_view_state(&state, cx);
                        v
                    });
                    let s = cx.subscribe_in(&v, window, |this, _, event, window, cx| this.on_story_event(event, window, cx));
                    (Doc::Timeline(v), s)
                }
                StoryView::Knowledge => {
                    let v = cx.new(|cx| {
                        let mut v = KnowledgeView::new(&self.project, window, cx);
                        v.restore_view_state(&state, cx);
                        v
                    });
                    let s = cx.subscribe_in(&v, window, |this, _, event, window, cx| this.on_story_event(event, window, cx));
                    (Doc::Knowledge(v), s)
                }
                StoryView::Threads => {
                    let v = cx.new(|cx| {
                        let mut v = ThreadGraph::new(&self.project, window, cx);
                        v.restore_view_state(&state, cx);
                        v
                    });
                    let s = cx.subscribe_in(&v, window, |this, _, event, window, cx| this.on_story_event(event, window, cx));
                    (Doc::Threads(v), s)
                }
                StoryView::Progress => self.new_progress_doc(window, cx),
            };
            self.set_open(OpenDoc { target, doc, _subscription: subscription }, cx);
            // The view starts with a row selected: the inspector shows it
            // from the start, not only once the selection moves.
            self.story_selection = self.view_selection(cx);
            self.inspector_dirty = true;
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    /// What the open story view has selected, if a view is open.
    fn view_selection(&self, cx: &App) -> Option<BinderRef> {
        match &self.open.as_ref()?.doc {
            Doc::Timeline(v) => v.read(cx).selected(),
            Doc::Knowledge(v) => v.read(cx).selected(),
            Doc::Threads(v) => v.read(cx).selected(),
            Doc::Scene(_)
            | Doc::Entity(_)
            | Doc::Type(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Progress(_)
            | Doc::Import(_) => None,
        }
    }

    /// Open an event, fact or thread in a record sheet.
    pub(super) fn open_record(
        &mut self,
        kind: RecordKind,
        id: Slug,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = BinderRef::story(kind, id.clone());
        if !self.is_open(&target) {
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
                cx.subscribe_in(&sheet, window, |this, _, event, window, cx| this.on_story_event(event, window, cx));
            self.set_open(OpenDoc { target, doc: Doc::Record(sheet), _subscription: subscription }, cx);
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    /// Open a calendar's text; the built-in Gregorian read-only.
    pub(super) fn open_calendar(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::Calendar(id.clone());
        if !self.is_open(&target) {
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
                cx.subscribe_in(&editor, window, |this, _, event, window, cx| this.on_story_event(event, window, cx));
            self.set_open(OpenDoc { target, doc: Doc::Calendar(editor), _subscription: subscription }, cx);
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    pub(super) fn on_story_event(&mut self, event: &StoryEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            StoryEvent::Open(item) => self.open_item(item.clone(), true, window, cx),
            StoryEvent::Selected(selection) => {
                if self.story_selection != *selection {
                    // Edits to the scene shown before are written first.
                    self.save_now(cx);
                    self.story_selection = selection.clone();
                    self.inspector_dirty = true;
                    cx.notify();
                }
            }
            StoryEvent::Changed => self.schedule_save(window, cx),
            StoryEvent::SaveFact(fact) => match self.project.save_record(fact.clone()) {
                Ok(()) => {
                    self.story_changed(cx);
                    self.schedule_commit(cx);
                }
                Err(e) => self.report_error(e, cx),
            },
            StoryEvent::MarkUpToDate(record) => self.mark_up_to_date(record.clone(), cx),
            StoryEvent::StateChanged => self.persist_ui_state(cx),
        }
    }

    /// After story records, scenes' times or threads, or the bible changed:
    /// refresh the binder, the inspector, Review and the open view or
    /// sheet.
    pub(super) fn story_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = &self.open {
            match &open.doc {
                Doc::Timeline(v) => v.update(cx, |v, cx| v.project_changed(&self.project, cx)),
                Doc::Knowledge(v) => v.update(cx, |v, cx| v.project_changed(&self.project, cx)),
                Doc::Threads(v) => v.update(cx, |v, cx| v.project_changed(&self.project, cx)),
                Doc::Record(sheet) => sheet.update(cx, |sheet, cx| sheet.project_changed(&self.project, cx)),
                Doc::Calendar(editor) => editor.update(cx, |editor, cx| editor.project_changed(&self.project, cx)),
                Doc::Scene(_) | Doc::Entity(_) | Doc::Type(_) | Doc::Manual(_) | Doc::Settings(_) | Doc::Progress(_) | Doc::Import(_) => {}
            }
        }
        // Chapters' words and goals, and the manuscript's.
        self.refresh_progress(cx);
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.update_stale(cx);
        self.refresh_binder(cx);
    }

    /// Save the open record sheet or calendar, if it's one. `None` if the
    /// open document is something else.
    pub(super) fn save_story_doc(&mut self, cx: &mut Context<Self>) -> Option<Result<bool, super::SaveError>> {
        let (record_sheet, calendar) = match &self.open.as_ref()?.doc {
            Doc::Record(sheet) => (Some(sheet.clone()), None),
            Doc::Calendar(editor) => (None, Some(editor.clone())),
            Doc::Scene(_)
            | Doc::Entity(_)
            | Doc::Type(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Threads(_)
            | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Progress(_)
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

    fn record_provenance(&self, record: &AnyRecord) -> Option<longhand_core::entity::Provenance> {
        use longhand_core::story::StoryRecord as _;
        match record {
            AnyRecord::Event(r) => self.project.record::<Event>(&r.id).map(|r| r.provenance()),
            AnyRecord::Fact(r) => self.project.record::<Fact>(&r.id).map(|r| r.provenance()),
            AnyRecord::Thread(r) => self.project.record::<Thread>(&r.id).map(|r| r.provenance()),
        }
    }

    /// "Keep mine" for a record sheet or calendar.
    pub(super) fn keep_story_doc(&mut self, cx: &mut Context<Self>) -> Option<longhand_core::Result<()>> {
        let record = match &self.open.as_ref()?.doc {
            Doc::Record(sheet) => Some(sheet.read(cx).record(cx)),
            Doc::Calendar(_) => None,
            Doc::Scene(_)
            | Doc::Entity(_)
            | Doc::Type(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Threads(_)
            | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Progress(_)
            | Doc::Import(_) => return None,
        };
        Some(match record {
            Some(record) => match record {
                AnyRecord::Event(r) => self.project.overwrite_record(r),
                AnyRecord::Fact(r) => self.project.overwrite_record(r),
                AnyRecord::Thread(r) => self.project.overwrite_record(r),
            },
            None => {
                let Some(Doc::Calendar(editor)) = self.open.as_ref().map(|open| &open.doc) else { return None };
                let editor = editor.read(cx);
                let (id, text) = (editor.id().clone(), editor.text(cx));
                self.project.save_calendar_text(&id, &text)
            }
        })
    }

    // ---- Commands -----------------------------------------------------------

    pub(super) fn on_open_timeline(&mut self, _: &OpenTimeline, window: &mut Window, cx: &mut Context<Self>) {
        self.open_view(StoryView::Timeline, true, window, cx);
    }

    pub(super) fn on_open_knowledge(&mut self, _: &OpenKnowledge, window: &mut Window, cx: &mut Context<Self>) {
        self.open_view(StoryView::Knowledge, true, window, cx);
    }

    pub(super) fn on_open_threads(&mut self, _: &OpenThreads, window: &mut Window, cx: &mut Context<Self>) {
        self.open_view(StoryView::Threads, true, window, cx);
    }

    pub(super) fn on_new_event(&mut self, _: &NewEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.new_record(RecordKind::Event, window, cx);
    }

    pub(super) fn on_new_fact(&mut self, _: &NewFact, window: &mut Window, cx: &mut Context<Self>) {
        self.new_record(RecordKind::Fact, window, cx);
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
            None => self.report("Select a record or an entity to mark up to date.".into(), cx),
        }
    }
}
