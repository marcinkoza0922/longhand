//! The sheet for an event, a fact or a thread (`docs/design.md` §8, "In the
//! app (milestone 6)", "Record sheets"): a form, saved after a pause like an
//! entity sheet, under a header with the record's provenance and, if it's
//! stale, the scenes that changed and **Mark up to date**.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::entity::Provenance;
use longhand_core::{Project, Slug};

use super::{AnyRecord, StoryEvent};

pub const CONTEXT: &str = "RecordSheet";

pub struct RecordSheet {
    /// The record as loaded, for what the form doesn't edit.
    record: AnyRecord,
    focus: FocusHandle,
}

impl EventEmitter<StoryEvent> for RecordSheet {}

impl RecordSheet {
    pub fn new(record: AnyRecord, project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = (project, window);
        Self { record, focus: cx.focus_handle() }
    }

    pub fn id(&self) -> &Slug {
        self.record.id()
    }

    /// The record as edited.
    pub fn record(&self, cx: &App) -> AnyRecord {
        let _ = cx;
        self.record.clone()
    }

    /// After a save: an `agent` record the writer edited is now `human`.
    pub fn set_provenance(&mut self, provenance: Provenance, cx: &mut Context<Self>) {
        let _ = provenance;
        cx.notify();
    }

    /// The project changed: refresh reference choices, names and staleness
    /// (not the form's values; a changed record is reopened instead).
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        let _ = project;
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }
}

impl Focusable for RecordSheet {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for RecordSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("record-sheet")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .p_4()
            .text_color(cx.theme().muted_foreground)
            .child(format!("{} {} (milestone 6: not built yet)", self.record.kind().label(), self.record.id()))
    }
}
