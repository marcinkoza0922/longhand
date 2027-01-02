//! Bottom panel navigation and checked record decisions.
mod feedback;
mod checks;
pub(super) use checks::Checks;
mod decisions;
mod dissolve;
mod source;
mod locations;
mod preview;
mod draft;

use std::rc::Rc;

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::project::Stored;
use longhand_core::story::{Event, Fact, Thread};
use longhand_core::record_suggestion::{RecordSuggestion, RecordSuggestionState, Target};

use super::Workspace;
use crate::binder::BinderRef;
use crate::bottom_panel::{BottomPanel, BottomPanelEvent, Tab};
use crate::story::issues_view::RecordSuggestionItem;
use crate::editor::annotations::{author_label, time_label};

mod planning;

actions!(
    workspace,
    [
        /// Show or hide Search and Highlights.
        ToggleBottomPanel,
        /// Show the bottom panel and move the keyboard to it.
        FocusBottomPanel,
        /// The open document's spelling and grammar issues, as a list.
        ShowDiagnostics,
        /// Accept the focused suggestion.
        AcceptSuggestion,
        /// Reject the focused suggestion.
        RejectSuggestion,
        /// Go to the next open review item.
        NextReviewItem,
        /// Go to the previous open review item.
        PreviousReviewItem,
    ]
);


impl Workspace {
    fn save_review_sources(&mut self,cx:&mut Context<Self>)->Result<(),String>{
        if !self.pane.is_saved() && matches!(self.pane.open.as_ref().map(|o|&o.doc),Some(crate::workspace::Doc::Entity(_))){
            self.save_now(cx);
        }
        if self.beside_unsaved(){
            self.in_other_pane(cx,|ws,cx|{
                if matches!(ws.pane.open.as_ref().map(|o|&o.doc),Some(crate::workspace::Doc::Entity(_))){
                    ws.save_now(cx);
                }
            });
        }
        self.save_both(cx)
    }

    pub(crate) fn review_changed(&mut self, cx: &mut Context<Self>) {
        self.review_dirty = true;
        self.beside_dirty = true;
        cx.notify();
    }

    pub(super) fn sync_bottom_panel(&mut self, cx: &mut Context<Self>) {
        self.sync_search_file(cx);
        let current = self.annotated_document(cx).map(|(id, _)| id);
        self.bottom_panel.update(cx, |panel, cx| panel.set_highlight_document(current, cx));
        self.sync_checks(cx);
        if self.review_dirty {
            self.review_dirty = false;
            let workspace = cx.entity().downgrade();
            cx.defer(move |cx| { workspace.update(cx, Self::refresh_feedback).ok(); });
        }
    }

    /// A story record's name, kind and binder item for its suggestion row.
    fn record_target<R: Stored>(&self, id: &Slug) -> (String, String, Option<BinderRef>) {
        let record = self.project.record::<R>(id);
        let name = record.map_or_else(|| id.to_string(), |r| r.title().to_owned());
        (name, R::KIND.label().to_owned(), record.map(|_| BinderRef::story(R::KIND, id.clone())))
    }

    fn record_suggestion_item(&self, suggestion: &RecordSuggestion) -> RecordSuggestionItem {
        let (record, kind, target) = match &suggestion.target {
            Target::Entity(id) => {
                let entity = self.project.entity(id);
                let name = entity.map_or_else(|| id.to_string(), |e| e.meta().name.clone());
                let kind = entity
                    .and_then(|e| self.project.entity_type(&e.meta().kind))
                    .map_or_else(|| "Entry".to_owned(), |t| t.name.clone());
                (name, kind, entity.map(|_| BinderRef::Entity(id.clone())))
            }
            Target::EntityType(id) => {
                let ty = self.project.entity_type(id);
                let name = ty.map_or_else(|| id.to_string(), |t| t.name.clone());
                (name, "Type".to_owned(), ty.map(|_| BinderRef::EntityType(id.clone())))
            }
            Target::Event(id) => self.record_target::<Event>(id),
            Target::Fact(id) => self.record_target::<Fact>(id),
            Target::Thread(id) => self.record_target::<Thread>(id),
            Target::DeleteTravel(item) => (format!("Delete {}", item.label()), "Travel".into(), None),
            Target::View(id) => (id.to_string(),"Custom view".into(),None),
            Target::Field {target,key} => (format!("{target} · {key}"),"Planning field".into(),None),
            Target::FieldValue {target,item,key} => (format!("{target} · {item} · {key}"),"Assessment".into(),BinderRef::of_record_suggestion(&suggestion.target)),
        };
        RecordSuggestionItem {
            reviewed: Rc::new(suggestion.clone()),
            record,
            kind,
            author: author_label(&suggestion.author),
            created: time_label(&suggestion.created),
            task: suggestion.task.clone(),
            note: suggestion.explanation(),
            planning: suggestion.planning(),
            preview: matches!(suggestion.target,Target::View(_)),
            state: self.project.record_suggestion_state(suggestion),
            is_type: matches!(suggestion.target, Target::EntityType(_)),
            target,
        }
    }

    // ---- Events and actions -----------------------------------------------

    pub(super) fn on_bottom_panel_event(
        &mut self,
        _: &Entity<BottomPanel>,
        event: &BottomPanelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            BottomPanelEvent::JumpHighlight(document_id, id) => {
                self.open_document(document_id.clone(), true, window, cx);
                if self.is_open(&BinderRef::Document(document_id.clone())) {
                    self.jump_to_annotation(id, window, cx);
                }
            }
            BottomPanelEvent::EditHighlight(document_id, id, color) => self.edit_listed_highlight(document_id, id, *color, cx),
        }
    }

    fn edit_listed_highlight(
        &mut self,
        document_id: &Slug,
        id: &str,
        color: Option<longhand_core::annotation::HighlightColor>,
        cx: &mut Context<Self>,
    ) {
        if let Some(editor) = self.panes().filter_map(|pane| pane.open.as_ref())
            .find_map(|open| open.editor_for_document(document_id, cx))
        {
            editor.update(cx, |editor, cx| editor.edit_highlight(id, color, cx));
            return;
        }
        let mut notes = self.project.annotations(document_id);
        if notes.edit_highlight(id, color).is_none() {
            return;
        }
        if let Err(error) = self.project.set_annotations(document_id, notes) {
            return self.report(format!("Couldn’t update highlight. {error}").into(), cx);
        }
        if let Some(color) = color {
            crate::editor::highlight::recent(color, cx);
        }
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.schedule_commit(cx);
    }

    /// Save edits before comparing the target with the reviewed suggestion.
    /// A replacement suggestion needs a fresh decision (docs/spec/review.md#review-019).
    fn accept_record_suggestion(&mut self, suggestion: &RecordSuggestion, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = self.save_review_sources(cx) {
            return self.report(e.into(), cx);
        }
        if self.project.open_record_suggestion(&suggestion.id).as_ref().ok() != Some(suggestion) {
            self.report("The suggestion changed. Review it again.".into(), cx);
            return self.review_changed(cx);
        }
        if suggestion.planning() { return self.decide_plans(std::slice::from_ref(suggestion),true,cx); }
        let target = BinderRef::of_record_suggestion(&suggestion.target);
        match self.project.record_suggestion_state(suggestion) {
            RecordSuggestionState::TargetMissing => self.report("The original was deleted. You can only reject this suggestion.".into(), cx),
            RecordSuggestionState::Current => self.finish_accept(suggestion, target.as_ref(), window, cx),
            RecordSuggestionState::TargetChanged => {
                self.report("The suggestion conflicts with your edits. Review the differences and ask for a new suggestion.".into(), cx);
                self.review_changed(cx);
            }
        }
    }

    fn finish_accept(&mut self, suggestion: &RecordSuggestion, target: Option<&BinderRef>, window: &mut Window, cx: &mut Context<Self>) {
        let open = target.is_some_and(|target| self.is_open(target));
        let name = target.map_or_else(|| suggestion.path.clone(), |t| self.title_of(t).unwrap_or_else(|| t.id().to_string()));
        if !self.commit_first(&format!("The change to “{name}” wasn't accepted"), cx) {
            return;
        }
        match self.project.accept_reviewed(suggestion) {
            Ok(()) => {
                self.notice = None;
                if open {
                    // Keeps the cursor, and the keyboard where it was.
                    let focused = self.prose_editor(cx).is_some_and(|editor| editor.read(cx).is_focused(window, cx));
                    self.reopen(focused, window, cx);
                }
                if matches!(suggestion.target, Target::DeleteTravel(_)) {
                    self.refresh_sheet_knowledge(cx);
                    self.novel_settings_reload(cx);
                }
                self.codex_changed(cx);
                self.beside_dirty = true;
                self.schedule_commit(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
        self.review_changed(cx);
    }

    fn reject_record_suggestion(&mut self, suggestion: &RecordSuggestion, cx: &mut Context<Self>) {
        match self.project.reject_reviewed(suggestion) {
            Ok(()) => {
                self.notice = None;
                self.schedule_commit(cx);
            }
            Err(e) => self.report_error(e, cx),
        }
        self.review_changed(cx);
    }

    pub(super) fn on_toggle_bottom_panel(&mut self, _: &ToggleBottomPanel, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_bottom(window, cx);
    }

    /// Show or hide the bottom panel. The keyboard doesn't stay in a hidden one.
    pub(super) fn set_bottom_panel_shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom_panel = shown;
        if self.show_bottom_panel {
            self.history_changed(cx);
        }
        if !self.show_bottom_panel && self.bottom_panel.read(cx).focus_handle(cx).contains_focused(window, cx) {
            self.on_focus_editor(&super::FocusEditor, window, cx);
        }
        self.persist_ui_state(cx);
        cx.notify();
    }

    pub(super) fn on_focus_bottom_panel(&mut self, _: &FocusBottomPanel, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.bottom_panel.read(cx).tab();
        self.show_bottom_panel_at(tab, window, cx);
    }

    /// Show the panel at a tab, with the keyboard in it.
    pub(super) fn show_bottom_panel_at(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.show_bottom_panel = true;
        self.sync_bottom_panel(cx);
        self.bottom_panel.update(cx, |panel, cx| {
            panel.set_tab(tab, cx);
            panel.focus(window, cx);
        });
        self.persist_ui_state(cx);
        cx.notify();
    }

}
