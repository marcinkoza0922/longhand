//! Editing the outline's cells in place: text in a field, the status from a
//! list, the POV and the threads with the inspector's own pickers, and a
//! folder's title or synopsis inline.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{IndentInline, Input, InputEvent, InputState, OutdentInline};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::DocumentMeta;
use longhand_core::story::TimeSpec;

use super::super::{ItemRef, edited};
use super::{Column, OutlineView};
use crate::inspector::{STATUSES, StatusItem, parse_goal};
use crate::manuscript::FIELD_CONTEXT;
use crate::story::{DocumentPicker, StoryEvent, time_text};
use crate::workspace::Save;

/// The cell being typed in (either a document or a folder).
pub(super) struct Editing {
    pub(super) target: ItemRef,
    pub(super) column: Column,
    field: Field,
    _subscription: Subscription,
}

enum Field {
    Text(Entity<InputState>),
    Status(Entity<SelectState<Vec<StatusItem>>>),
}

enum DraftResult {
    None,
    Document(Box<DocumentMeta>),
    SectionTitle(Slug, String),
    SectionSynopsis(Slug, String),
}

impl Editing {
    pub(super) fn render(&self, label: &str, cx: &mut Context<OutlineView>) -> AnyElement {
        match &self.field {
            Field::Text(input) => div()
                .debug_selector({
                    let selector = match &self.target {
                        ItemRef::Document(id) => format!("outline-edit-{id}-{:?}", self.column),
                        ItemRef::Section(id) => format!("outline-edit-section-{id}-{:?}", self.column),
                    };
                    move || selector.clone()
                })
                .w_full()
                .key_context(FIELD_CONTEXT)
                .capture_action(cx.listener(|this, _: &IndentInline, window, cx| this.tab(true, window, cx)))
                .capture_action(cx.listener(|this, _: &OutdentInline, window, cx| this.tab(false, window, cx)))
                .on_action(cx.listener(|this, _: &Save, window, cx| {
                    if this.accept(window, cx) {
                        // The edit event must reach the workspace before Save.
                        window.dispatch_action(Box::new(Save), cx);
                    } else {
                        cx.propagate();
                    }
                }))
                .child(Input::new(input).small().aria_label(label.to_owned()))
                .into_any_element(),
            Field::Status(select) => Select::new(select)
                .small()
                .menu_width(rems(13.))
                .accessibility_label("Status")
                .into_any_element(),
        }
    }
}

impl OutlineView {
    /// Name the selected document or folder.
    pub fn edit_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.column = Column::Title;
        self.edit_cell(window, cx);
    }

    /// Edit the selected cell.
    pub(super) fn edit_cell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.arrival.clear();
        self.finish(cx);
        self.edit_error = None;
        match self.selected.clone() {
            Some(ItemRef::Section(id)) => self.edit_section_cell(id, window, cx),
            Some(ItemRef::Document(id)) => self.edit_document_cell(id, window, cx),
            None => {}
        }
    }

    fn edit_section_cell(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sec) = self.manuscript.section(&id).cloned() else { return };
        let (text, placeholder) = match self.column {
            Column::Title => (sec.title, "Title"),
            Column::Synopsis => (sec.synopsis, "What happens here"),
            Column::Status
            | Column::Pov
            | Column::Goal
            | Column::Words
            | Column::Time
            | Column::Threads
            | Column::Location
            | Column::Author => return,
        };
        self.start_text_edit(ItemRef::Section(id), text, placeholder, window, cx);
    }

    fn edit_document_cell(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scene) = self.manuscript.document(&id) else { return };
        let meta = scene.meta.clone();
        let (text, placeholder) = match self.column {
            Column::Title => (crate::scene_title::field_text(&meta.title).to_owned(), "Title"),
            Column::Synopsis => (meta.synopsis.clone(), "What happens"),
            Column::Goal => (meta.goal_words.map(|goal| goal.to_string()).unwrap_or_default(), "None"),
            Column::Time => {
                let text = meta.time.as_ref().map(|time| time_text::format(time, |id| self.is_document(id)));
                (text.unwrap_or_default(), "Undated")
            }
            Column::Status => return self.pick_status(meta, window, cx),
            Column::Pov => return cx.emit(StoryEvent::PickForDocument(DocumentPicker::Pov)),
            Column::Threads => return cx.emit(StoryEvent::PickForDocument(DocumentPicker::Threads)),
            Column::Author => (meta.author.clone().unwrap_or_default(), "Inherited author"),
            Column::Words | Column::Location => return,
        };
        self.start_text_edit(ItemRef::Document(meta.id), text, placeholder, window, cx);
    }

    fn start_text_edit(
        &mut self,
        target: ItemRef,
        text: String,
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(text));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => this.typed(cx),
            InputEvent::PressEnter { .. } => {
                this.accept(window, cx);
            }
            InputEvent::Blur => this.finish(cx),
            InputEvent::Focus => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.editing = Some(Editing { target, column: self.column, field: Field::Text(input), _subscription: subscription });
        cx.notify();
    }

    fn tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self.accept(window, cx) {
            self.step_column(forward, cx);
        }
    }

    fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.typed(cx);
        if self.edit_error.is_some() {
            return false;
        }
        self.finish(cx);
        self.focus.focus(window, cx);
        self.scroll_to_selection();
        true
    }

    /// Apply the complete draft exactly once. Re-read the current row so
    /// unrelated metadata changes during editing are preserved.
    pub(in crate::manuscript) fn finish(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.editing.take() else { return };
        match self.draft(&edit, cx) {
            Ok(DraftResult::Document(meta)) => self.apply(*meta, cx),
            Ok(DraftResult::SectionTitle(id, title)) => {
                if let Some(sec) = self.manuscript.sections.iter_mut().find(|s| s.id == id)
                    && sec.title != title
                {
                    sec.title.clone_from(&title);
                    cx.emit(StoryEvent::RenameSection { section: id, title });
                }
            }
            Ok(DraftResult::SectionSynopsis(id, synopsis)) => {
                if let Some(sec) = self.manuscript.sections.iter_mut().find(|s| s.id == id)
                    && sec.synopsis != synopsis
                {
                    sec.synopsis.clone_from(&synopsis);
                    cx.emit(StoryEvent::SectionSynopsis { section: id, synopsis });
                }
            }
            Ok(DraftResult::None) => {}
            Err(why) => {
                self.edit_error = Some(format!("Kept the previous {}. {why}", edit.column.label(&self.manuscript).to_lowercase()).into());
            }
        }
        self.rebuild(self.selected_row(), false, cx);
    }

    pub(super) fn stop_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = None;
        self.edit_error = None;
        self.rebuild(self.selected_row(), false, cx);
        self.focus.focus(window, cx);
        self.scroll_to_selection();
    }

    fn is_document(&self, id: &str) -> bool {
        self.manuscript.scenes.iter().any(|scene| scene.id().as_str() == id)
    }

    /// The time typed: none when empty. Keys Longhand doesn't know are kept.
    fn read_time(&self, typed: &str, meta: &DocumentMeta) -> Result<Option<TimeSpec>, String> {
        if typed.is_empty() {
            return Ok(None);
        }
        let extra = meta.time.as_ref().map(|time| time.extra.clone()).unwrap_or_default();
        time_text::parse(typed, &self.manuscript.calendars, |id| self.is_document(id))
            .map(|time| Some(TimeSpec { extra, ..time }))
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        self.edit_error = self.editing.as_ref().and_then(|edit| self.draft(edit, cx).err()).map(SharedString::from);
        cx.notify();
    }

    fn draft(&self, edit: &Editing, cx: &App) -> Result<DraftResult, String> {
        let Field::Text(input) = &edit.field else { return Ok(DraftResult::None) };
        let value = input.read(cx).value();
        let typed = value.trim();
        match &edit.target {
            ItemRef::Section(id) => match edit.column {
                Column::Title => {
                    if typed.is_empty() {
                        Err("A section needs a title.".into())
                    } else {
                        Ok(DraftResult::SectionTitle(id.clone(), typed.to_owned()))
                    }
                }
                Column::Synopsis => Ok(DraftResult::SectionSynopsis(id.clone(), typed.to_owned())),
                Column::Status
                | Column::Pov
                | Column::Goal
                | Column::Words
                | Column::Time
                | Column::Threads
                | Column::Location
                | Column::Author => Ok(DraftResult::None),
            },
            ItemRef::Document(id) => {
                let Some(scene) = self.manuscript.document(id) else { return Ok(DraftResult::None) };
                let mut meta = scene.meta.clone();
                match edit.column {
                    Column::Title => meta.title = crate::scene_title::stored(typed).to_owned(),
                    Column::Synopsis => meta.synopsis = typed.to_owned(),
                    Column::Goal => meta.goal_words = parse_goal(typed)?,
                    Column::Time => meta.time = self.read_time(typed, &meta)?,
                    Column::Author => {
                        let trimmed = typed.trim();
                        meta.author = (!trimmed.is_empty()).then(|| trimmed.to_owned());
                    }
                    Column::Status | Column::Pov | Column::Threads | Column::Words | Column::Location => {
                        return Ok(DraftResult::None);
                    }
                }
                Ok(DraftResult::Document(Box::new(meta)))
            }
        }
    }

    /// A document's details as edited here: shown at once, and handed on.
    fn apply(&mut self, meta: DocumentMeta, cx: &mut Context<Self>) {
        let Some(row) = self.manuscript.scenes.iter_mut().find(|scene| *scene.id() == meta.id) else { return };
        if let Some(event) = edited(&row.meta, |before| before.clone_from(&meta)) {
            row.meta = meta;
            cx.emit(event);
        }
    }

    fn pick_status(&mut self, meta: DocumentMeta, window: &mut Window, cx: &mut Context<Self>) {
        let select = cx.new(|cx| SelectState::new(STATUSES.map(StatusItem).to_vec(), None, window, cx));
        select.update(cx, |state, cx| state.set_selected_value(&meta.status, window, cx));
        let subscription = cx.subscribe_in(&select, window, move |this, select, _: &DismissEvent, window, cx| {
            let Some(edit) = this.editing.take() else { return };
            let state = select.read(cx);
            let focus = state.focus_handle(cx).is_focused(window);
            if let Some(&status) = state.selected_value()
                && status != meta.status
                && let ItemRef::Document(id) = &edit.target
                && let Some(scene) = this.manuscript.document(id)
            {
                this.apply(DocumentMeta { status, ..scene.meta.clone() }, cx);
            }
            this.rebuild(this.selected_row(), false, cx);
            if focus {
                this.focus.focus(window, cx);
            }
        });
        self.editing = Some(Editing {
            target: ItemRef::Document(meta.id),
            column: Column::Status,
            field: Field::Status(select.clone()),
            _subscription: subscription,
        });
        select.update(cx, |state, cx| state.open(window, cx));
        cx.notify();
    }
}
