//! Editing the outline's cells in place: text in a field, the status from a
//! list, the POV and the threads with the inspector's own pickers.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{IndentInline, Input, InputEvent, InputState, OutdentInline};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::SceneMeta;
use longhand_core::story::TimeSpec;

use super::super::edited;
use super::{Column, OutlineView};
use crate::inspector::{STATUSES, StatusItem, parse_goal};
use crate::manuscript::FIELD_CONTEXT;
use crate::story::{ScenePicker, StoryEvent, time_text};
use crate::workspace::Save;

/// The cell being typed in.
pub(super) struct Editing {
    pub(super) scene: Slug,
    pub(super) column: Column,
    field: Field,
    _subscription: Subscription,
}

enum Field {
    Text(Entity<InputState>),
    Status(Entity<SelectState<Vec<StatusItem>>>),
}

impl Editing {
    pub(super) fn render(&self, label: &str, cx: &mut Context<OutlineView>) -> AnyElement {
        match &self.field {
            Field::Text(input) => div()
                .debug_selector({
                    let scene = self.scene.clone();
                    let column = self.column;
                    move || format!("outline-edit-{scene}-{column:?}")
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
                .accessibility_label("Status")
                .into_any_element(),
        }
    }
}

impl OutlineView {
    /// Name the selected scene.
    pub fn edit_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.column = Column::Title;
        self.edit_cell(window, cx);
    }

    /// Edit the selected cell.
    pub(super) fn edit_cell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish(cx);
        self.edit_error = None;
        let Some(scene) = self.selected.as_ref().and_then(|id| self.manuscript.scene(id)) else { return };
        let meta = scene.meta.clone();
        let (text, placeholder) = match self.column {
            Column::Title => (crate::scene_title::field_text(&meta.title).to_owned(), "Title"),
            Column::Synopsis => (meta.synopsis.clone(), "What happens"),
            Column::Goal => (meta.goal_words.map(|goal| goal.to_string()).unwrap_or_default(), "None"),
            Column::Time => {
                let text = meta.time.as_ref().map(|time| time_text::format(time, |id| self.is_scene(id)));
                (text.unwrap_or_default(), "Undated")
            }
            Column::Status => return self.pick_status(meta, window, cx),
            Column::Pov => return cx.emit(StoryEvent::PickForScene(ScenePicker::Pov)),
            Column::Threads => return cx.emit(StoryEvent::PickForScene(ScenePicker::Threads)),
            Column::Custom(ix) => {
                if let Some(field) = self.manuscript.fields.get(ix) {
                    cx.emit(StoryEvent::EditField {
                        target: crate::binder::BinderRef::Scene(meta.id), key: field.key.clone(),
                    });
                }
                return;
            }
            // Counted, not typed.
            Column::Words => return,
        };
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
        self.editing =
            Some(Editing { scene: meta.id, column: self.column, field: Field::Text(input), _subscription: subscription });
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
    pub(super) fn finish(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.editing.take() else { return };
        match self.draft(&edit, cx) {
            Ok(Some(meta)) => self.apply(meta, cx),
            Ok(None) => {}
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

    fn is_scene(&self, id: &str) -> bool {
        self.manuscript.scenes.iter().any(|scene| scene.id().as_str() == id)
    }

    /// The time typed: none when empty. Keys Longhand doesn't know are kept.
    fn read_time(&self, typed: &str, meta: &SceneMeta) -> Result<Option<TimeSpec>, String> {
        if typed.is_empty() {
            return Ok(None);
        }
        let extra = meta.time.as_ref().map(|time| time.extra.clone()).unwrap_or_default();
        time_text::parse(typed, &self.manuscript.calendars, |id| self.is_scene(id))
            .map(|time| Some(TimeSpec { extra, ..time }))
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        self.edit_error = self.editing.as_ref().and_then(|edit| self.draft(edit, cx).err()).map(SharedString::from);
        cx.notify();
    }

    fn draft(&self, edit: &Editing, cx: &App) -> Result<Option<SceneMeta>, String> {
        let Field::Text(input) = &edit.field else { return Ok(None) };
        let Some(scene) = self.manuscript.scene(&edit.scene) else { return Ok(None) };
        let mut meta = scene.meta.clone();
        let value = input.read(cx).value();
        let typed = value.trim();
        match edit.column {
            Column::Title => meta.title = crate::scene_title::stored(typed).to_owned(),
            Column::Synopsis => meta.synopsis = typed.to_owned(),
            Column::Goal => meta.goal_words = parse_goal(typed)?,
            Column::Time => meta.time = self.read_time(typed, &meta)?,
            Column::Status | Column::Pov | Column::Threads | Column::Words | Column::Custom(_) => return Ok(None),
        }
        Ok(Some(meta))
    }

    /// A scene's details as edited here: shown at once, and handed on.
    fn apply(&mut self, meta: SceneMeta, cx: &mut Context<Self>) {
        let Some(row) = self.manuscript.scenes.iter_mut().find(|scene| *scene.id() == meta.id) else { return };
        if let Some(event) = edited(&row.meta, |before| before.clone_from(&meta)) {
            row.meta = meta;
            cx.emit(event);
        }
    }

    fn pick_status(&mut self, meta: SceneMeta, window: &mut Window, cx: &mut Context<Self>) {
        let select = cx.new(|cx| SelectState::new(STATUSES.map(StatusItem).to_vec(), None, window, cx));
        select.update(cx, |state, cx| state.set_selected_value(&meta.status, window, cx));
        let subscription = cx.subscribe_in(&select, window, move |this, select, _: &DismissEvent, window, cx| {
            let Some(edit) = this.editing.take() else { return };
            let state = select.read(cx);
            let focus = state.focus_handle(cx).is_focused(window);
            if let Some(&status) = state.selected_value()
                && status != meta.status
                && let Some(scene) = this.manuscript.scene(&edit.scene)
            {
                this.apply(SceneMeta { status, ..scene.meta.clone() }, cx);
            }
            this.rebuild(this.selected_row(), false, cx);
            if focus {
                this.focus.focus(window, cx);
            }
        });
        self.editing = Some(Editing {
            scene: meta.id,
            column: Column::Status,
            field: Field::Status(select.clone()),
            _subscription: subscription,
        });
        select.update(cx, |state, cx| state.open(window, cx));
        cx.notify();
    }
}
