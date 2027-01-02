//! Inline editing on corkboard cards and headings: title (`InputState`) with
//! Tab-to-synopsis, live synopsis (`TextareaState`) with Ctrl+Enter / Escape
//! to finish, and direct single/batch updates for Status, POV and Threads.

use gpui_kit::component::input::{IndentInline, Input, InputEvent, InputState, OutdentInline, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::{DocumentMeta, DocumentStatus};

use super::Corkboard;
use crate::manuscript::{FIELD_CONTEXT, ItemRef, edited};
use crate::story::StoryEvent;

/// Which part of a card or heading is being edited inline.
pub(super) enum EditField {
    Title(Entity<InputState>),
    Synopsis(Entity<TextareaState>),
}

/// Active inline edit on a document or folder card/heading.
pub(super) struct Editing {
    pub(super) target: ItemRef,
    pub(super) field: EditField,
    pub(super) first_pointer_down: bool,
    _subscription: Subscription,
}

impl Editing {
    pub(super) fn is_title(&self) -> bool {
        matches!(self.field, EditField::Title(_))
    }

    pub(super) fn is_synopsis(&self) -> bool {
        matches!(self.field, EditField::Synopsis(_))
    }

    pub(super) fn render_title(&self, cx: &mut Context<Corkboard>) -> Option<AnyElement> {
        let EditField::Title(input) = &self.field else {
            return None;
        };
        let selector = match &self.target {
            ItemRef::Document(id) => format!("card-edit-title-{id}"),
            ItemRef::Section(id) => format!("card-edit-section-title-{id}"),
        };
        Some(
            div()
                .debug_selector(move || selector.clone())
                .flex_1()
                .min_w_0()
                .key_context(FIELD_CONTEXT)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                    cx.stop_propagation();
                    this.commit_title(cx);
                    this.edit_synopsis(window, cx);
                }))
                .child(Input::new(input).xsmall().aria_label("Title"))
                .into_any_element(),
        )
    }

    pub(super) fn render_synopsis(&self, height: Option<Pixels>, cx: &mut Context<Corkboard>) -> Option<AnyElement> {
        let EditField::Synopsis(input) = &self.field else {
            return None;
        };
        Some(
            div()
                .flex_none()
                .w_full()
                .key_context(FIELD_CONTEXT)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .capture_action(cx.listener(|this, _: &OutdentInline, window, cx| {
                    cx.stop_propagation();
                    this.finish(cx);
                    this.edit_title(window, cx);
                }))
                .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" && event.keystroke.modifiers.control {
                        cx.stop_propagation();
                        window.prevent_default();
                        this.finish(cx);
                        this.focus.focus(window, cx);
                    }
                }))
                .child(match height {
                    Some(h) => Textarea::new(input).h(h).aria_label("Synopsis"),
                    None => Textarea::new(input).h_32().aria_label("Synopsis"),
                })
                .into_any_element(),
        )
    }
}

impl Corkboard {
    /// Edit the selected card or folder's title inline.
    pub fn edit_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.arrival.clear();
        self.finish(cx);
        let (target, current) = match &self.selected {
            Some(ItemRef::Document(id)) => {
                let Some(scene) = self.manuscript.document(id) else {
                    return;
                };
                (ItemRef::Document(id.clone()), crate::scene_title::field_text(&scene.meta.title).to_owned())
            }
            Some(ItemRef::Section(id)) => {
                let Some(sec) = self.manuscript.section(id) else {
                    return;
                };
                (ItemRef::Section(id.clone()), sec.title.clone())
            }
            None => return,
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Title").default_value(current));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => {
                this.commit_title(cx);
                this.focus.focus(window, cx);
            }
            InputEvent::Blur => this.commit_title(cx),
            InputEvent::Change | InputEvent::Focus => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.editing = Some(Editing { target, first_pointer_down: true, field: EditField::Title(input), _subscription: subscription });
        cx.notify();
    }

    /// Edit the selected card's (document or folder) synopsis in place.
    pub fn edit_synopsis(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.arrival.clear();
        self.finish(cx);
        let (target, synopsis) = match &self.selected {
            Some(ItemRef::Document(id)) => {
                let Some(scene) = self.manuscript.document(id) else {
                    return;
                };
                (ItemRef::Document(id.clone()), scene.meta.synopsis.clone())
            }
            Some(ItemRef::Section(id)) => {
                let Some(sec) = self.manuscript.section(id) else {
                    return;
                };
                (ItemRef::Section(id.clone()), sec.synopsis.clone())
            }
            None => return,
        };
        let input = cx.new(|cx| TextareaState::new(window, cx).placeholder("What happens").default_value(synopsis));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| match event {
            InputEvent::Change => this.synopsis_typed(cx),
            InputEvent::Blur => this.finish(cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            let end = input.value().len();
            input.set_selected_range(end..end, cx);
        });
        self.editing = Some(Editing { target, first_pointer_down: true, field: EditField::Synopsis(input), _subscription: subscription });
        cx.notify();
    }

    pub(super) fn commit_title(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        let EditField::Title(input) = editing.field else {
            self.editing = Some(editing);
            return;
        };
        let typed = input.read(cx).value().trim().to_owned();
        match editing.target {
            ItemRef::Document(id) => {
                let stored = crate::scene_title::stored(&typed).to_owned();
                if let Some(scene) = self.manuscript.scenes.iter_mut().find(|s| s.id() == &id)
                    && let Some(event) = edited(&scene.meta, |meta| meta.title.clone_from(&stored))
                {
                    scene.meta.title = stored;
                    cx.emit(event);
                }
            }
            ItemRef::Section(id) => {
                if !typed.is_empty()
                    && let Some(sec) = self.manuscript.sections.iter_mut().find(|s| s.id == id)
                    && sec.title != typed
                {
                    sec.title.clone_from(&typed);
                    cx.emit(StoryEvent::RenameSection { section: id, title: typed });
                }
            }
        }
        self.rebuild(self.selected_visible_index(), false, cx);
    }

    pub(super) fn cancel_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            self.rebuild(self.selected_visible_index(), false, cx);
        }
        self.focus.focus(window, cx);
    }

    pub fn finish(&mut self, cx: &mut Context<Self>) {
        if let Some(editing) = &self.editing
            && editing.is_title()
        {
            return self.commit_title(cx);
        }
        if self.editing.take().is_some() {
            self.rebuild(self.selected_visible_index(), false, cx);
        }
    }

    fn synopsis_typed(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else { return };
        let EditField::Synopsis(input) = &editing.field else {
            return;
        };
        let synopsis = input.read(cx).value().trim().to_owned();
        match &editing.target {
            ItemRef::Document(id) => {
                let Some(scene) = self.manuscript.scenes.iter_mut().find(|scene| scene.id() == id) else {
                    return;
                };
                if let Some(event) = edited(&scene.meta, |meta| meta.synopsis.clone_from(&synopsis)) {
                    scene.meta.synopsis = synopsis;
                    cx.emit(event);
                }
            }
            ItemRef::Section(id) => {
                let id = id.clone();
                let Some(sec) = self.manuscript.sections.iter_mut().find(|sec| sec.id == id) else {
                    return;
                };
                if sec.synopsis != synopsis {
                    sec.synopsis.clone_from(&synopsis);
                    cx.emit(StoryEvent::SectionSynopsis { section: id, synopsis });
                }
            }
        }
    }

    /// Which documents an inline chip / context-menu / batch edit should affect:
    /// all multi-selected documents if `anchor` is in the multi-selection, else just `anchor`.
    pub(super) fn target_scenes(&self, anchor: &Slug) -> Vec<Slug> {
        if self.selected_documents.len() > 1 && self.selected_documents.contains(anchor) {
            self.manuscript
                .scenes
                .iter()
                .map(|s| s.id().clone())
                .filter(|id| self.selected_documents.contains(id))
                .collect()
        } else {
            vec![anchor.clone()]
        }
    }

    pub(super) fn apply_status(&mut self, scenes: &[Slug], status: DocumentStatus, cx: &mut Context<Self>) {
        self.apply_meta_batch(scenes, |meta| meta.status = status, cx);
    }

    pub(super) fn apply_pov(&mut self, scenes: &[Slug], pov: Option<Slug>, cx: &mut Context<Self>) {
        self.apply_meta_batch(scenes, |meta| meta.pov.clone_from(&pov), cx);
    }

    pub(super) fn toggle_thread(&mut self, scenes: &[Slug], thread: &Slug, cx: &mut Context<Self>) {
        let all_have = scenes.iter().all(|id| self.manuscript.document(id).is_some_and(|s| s.meta.threads.contains(thread)));
        self.apply_meta_batch(
            scenes,
            |meta| {
                if all_have {
                    meta.threads.retain(|t| t != thread);
                } else if !meta.threads.contains(thread) {
                    meta.threads.push(thread.clone());
                }
            },
            cx,
        );
    }

    fn apply_meta_batch(
        &mut self,
        scenes: &[Slug],
        mut edit: impl FnMut(&mut DocumentMeta),
        cx: &mut Context<Self>,
    ) {
        let mut updates = Vec::new();
        for id in scenes {
            let Some(row) = self.manuscript.scenes.iter_mut().find(|s| s.id() == id) else {
                continue;
            };
            let mut next = row.meta.clone();
            edit(&mut next);
            if next != row.meta {
                row.meta = next.clone();
                updates.push(next);
            }
        }
        match updates.len() {
            0 => {}
            1 => {
                if let Some(meta) = updates.pop() {
                    cx.emit(StoryEvent::DocumentMeta(Box::new(meta)));
                }
            }
            _ => cx.emit(StoryEvent::BatchDocumentMeta(updates)),
        }
        cx.notify();
    }
}

/// Resting text is measured in full. Only the active editor has a viewport.
pub(super) struct SynopsisBox {
    pub(super) selector: String,
    pub(super) text: String,
    pub(super) empty: bool,
}

pub(super) fn render_synopsis_box(
    spec: SynopsisBox,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    div()
        .id(SharedString::from(spec.selector.clone()))
        .debug_selector(move || spec.selector.clone())
        .w_full()
        .flex_none()
        .text_sm()
        .text_color(cx.theme().foreground.opacity(0.85))
        .line_height(relative(1.4))
        .when(spec.empty, |d| d.text_color(cx.theme().muted_foreground).italic())
        .cursor_text()
        .child(spec.text)
        .on_click(on_click)
        .into_any_element()
}
