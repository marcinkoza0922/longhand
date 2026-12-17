//! Editing the outline's cells in place: text in a field, the status from a
//! list, the POV and the threads with the inspector's own pickers.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::SceneMeta;
use longhand_core::story::TimeSpec;

use super::super::edited;
use super::{Column, OutlineView};
use crate::inspector::{STATUSES, parse_goal};
use crate::picker::{Picker, PickerItem};
use crate::story::{ScenePicker, StoryEvent, time_text};

/// The cell being typed in.
pub(super) struct Editing {
    pub(super) scene: Slug,
    pub(super) column: Column,
    pub(super) input: Entity<InputState>,
    /// Why what is typed isn't applied.
    pub(super) error: Option<SharedString>,
    _subscription: Subscription,
}

impl OutlineView {
    /// Name the selected scene.
    pub fn edit_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.column = Column::Title;
        self.edit_cell(window, cx);
    }

    /// Edit the selected cell.
    pub(super) fn edit_cell(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
            InputEvent::PressEnter { .. } => this.stop_editing(window, cx),
            InputEvent::Blur => {
                this.finish(cx);
            }
            InputEvent::Focus => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.editing =
            Some(Editing { scene: meta.id, column: self.column, input, error: None, _subscription: subscription });
        cx.notify();
    }

    /// The field is left, with what was typed in it kept if it means
    /// something. The rows can be sorted by it now.
    fn finish(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            self.rebuild(self.selected_row(), false, cx);
        }
    }

    pub(super) fn stop_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish(cx);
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
        let Some(editing) = &self.editing else { return };
        let (scene, column) = (editing.scene.clone(), editing.column);
        let typed = editing.input.read(cx).value().trim().to_owned();
        let Some(mut meta) = self.manuscript.scene(&scene).map(|scene| scene.meta.clone()) else { return };
        let applied = match column {
            Column::Title => {
                meta.title = crate::scene_title::stored(&typed).to_owned();
                Ok(())
            }
            Column::Synopsis => {
                meta.synopsis = typed;
                Ok(())
            }
            Column::Goal => parse_goal(&typed).map_err(str::to_owned).map(|goal| meta.goal_words = goal),
            Column::Time => self.read_time(&typed, &meta).map(|time| meta.time = time),
            Column::Status | Column::Pov | Column::Threads | Column::Words | Column::Custom(_) => return,
        };
        let error = applied.as_ref().err().map(SharedString::from);
        if let Some(editing) = &mut self.editing {
            editing.error = error;
        }
        if applied.is_ok() {
            self.apply(meta, cx);
        }
        cx.notify();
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
        let items = STATUSES
            .map(|status| {
                let item = PickerItem::new(status.label());
                if status == meta.status { item.detail("Now") } else { item }
            })
            .to_vec();
        let this = cx.entity().downgrade();
        let pick = move |ix: usize, _: &mut Window, cx: &mut App| {
            let Some(status) = STATUSES.get(ix).copied() else { return };
            this.update(cx, |this, cx| this.apply(SceneMeta { status, ..meta }, cx)).ok(); // gone with its window
        };
        Picker::open("Status…", items, pick, window, cx);
    }
}
