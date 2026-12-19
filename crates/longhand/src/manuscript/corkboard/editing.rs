//! Inline editing on corkboard cards and headings: title (`InputState`) with
//! Tab-to-synopsis, live synopsis (`TextareaState`) with Ctrl+Enter / Escape
//! to finish, and direct single/batch updates for Status, POV and Threads.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{IndentInline, Input, InputEvent, InputState, OutdentInline, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::{SceneMeta, SceneStatus};

use super::Corkboard;
use crate::manuscript::{FIELD_CONTEXT, ItemRef, edited};
use crate::story::StoryEvent;

/// Which part of a card or heading is being edited inline.
pub(super) enum EditField {
    Title(Entity<InputState>),
    Synopsis(Entity<TextareaState>),
}

/// Active inline edit on a scene or section card/heading.
pub(super) struct Editing {
    pub(super) target: ItemRef,
    pub(super) field: EditField,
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
        let EditField::Title(input) = &self.field else { return None };
        let selector = match &self.target {
            ItemRef::Scene(id) => format!("card-edit-title-{id}"),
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
        let EditField::Synopsis(input) = &self.field else { return None };
        Some(
            div()
                .flex_1()
                .min_h_0()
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
                    None => Textarea::new(input).h_full().aria_label("Synopsis"),
                })
                .into_any_element(),
        )
    }
}

impl Corkboard {
    /// Edit the selected card or section's title inline.
    pub fn edit_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish(cx);
        let (target, current) = match &self.selected {
            Some(ItemRef::Scene(id)) => {
                let Some(scene) = self.manuscript.scene(id) else { return };
                (ItemRef::Scene(id.clone()), crate::scene_title::field_text(&scene.meta.title).to_owned())
            }
            Some(ItemRef::Section(id)) => {
                let Some(sec) = self.manuscript.section(id) else { return };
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
        self.editing = Some(Editing { target, field: EditField::Title(input), _subscription: subscription });
        cx.notify();
    }

    /// Edit the selected card's (scene or section) synopsis in place.
    pub fn edit_synopsis(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish(cx);
        let (target, synopsis) = match &self.selected {
            Some(ItemRef::Scene(id)) => {
                let Some(scene) = self.manuscript.scene(id) else { return };
                (ItemRef::Scene(id.clone()), scene.meta.synopsis.clone())
            }
            Some(ItemRef::Section(id)) => {
                let Some(sec) = self.manuscript.section(id) else { return };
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
        self.editing = Some(Editing { target, field: EditField::Synopsis(input), _subscription: subscription });
        cx.notify();
    }

    pub(super) fn commit_title(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.take() else { return };
        let EditField::Title(input) = editing.field else {
            self.editing = Some(editing);
            return;
        };
        let typed = input.read(cx).value().trim().to_owned();
        match editing.target {
            ItemRef::Scene(id) => {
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

    pub(super) fn finish(&mut self, cx: &mut Context<Self>) {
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
        let EditField::Synopsis(input) = &editing.field else { return };
        let synopsis = input.read(cx).value().trim().to_owned();
        match &editing.target {
            ItemRef::Scene(id) => {
                let Some(scene) = self.manuscript.scenes.iter_mut().find(|scene| scene.id() == id) else { return };
                if let Some(event) = edited(&scene.meta, |meta| meta.synopsis.clone_from(&synopsis)) {
                    scene.meta.synopsis = synopsis;
                    cx.emit(event);
                }
            }
            ItemRef::Section(id) => {
                let id = id.clone();
                let Some(sec) = self.manuscript.sections.iter_mut().find(|sec| sec.id == id) else { return };
                if sec.synopsis != synopsis {
                    sec.synopsis.clone_from(&synopsis);
                    cx.emit(StoryEvent::SectionSynopsis { section: id, synopsis });
                }
            }
        }
    }

    /// Which scenes an inline chip / context-menu / batch edit should affect:
    /// all multi-selected scenes if `anchor` is in the multi-selection, else just `anchor`.
    pub(super) fn target_scenes(&self, anchor: &Slug) -> Vec<Slug> {
        if self.selected_scenes.len() > 1 && self.selected_scenes.contains(anchor) {
            self.manuscript
                .scenes
                .iter()
                .map(|s| s.id().clone())
                .filter(|id| self.selected_scenes.contains(id))
                .collect()
        } else {
            vec![anchor.clone()]
        }
    }

    pub(super) fn apply_status(&mut self, scenes: &[Slug], status: SceneStatus, cx: &mut Context<Self>) {
        self.apply_meta_batch(scenes, |meta| meta.status = status, cx);
    }

    pub(super) fn apply_pov(&mut self, scenes: &[Slug], pov: Option<Slug>, cx: &mut Context<Self>) {
        self.apply_meta_batch(scenes, |meta| meta.pov.clone_from(&pov), cx);
    }

    pub(super) fn toggle_thread(&mut self, scenes: &[Slug], thread: &Slug, cx: &mut Context<Self>) {
        let all_have = scenes.iter().all(|id| {
            self.manuscript.scene(id).is_some_and(|s| s.meta.threads.contains(thread))
        });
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
        mut edit: impl FnMut(&mut SceneMeta),
        cx: &mut Context<Self>,
    ) {
        let mut updates = Vec::new();
        for id in scenes {
            let Some(row) = self.manuscript.scenes.iter_mut().find(|s| s.id() == id) else { continue };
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
                    cx.emit(StoryEvent::SceneMeta(Box::new(meta)));
                }
            }
            _ => cx.emit(StoryEvent::BatchSceneMeta(updates)),
        }
        cx.notify();
    }
}

/// Visual inputs for a click-to-edit synopsis field on a scene or section card.
pub(super) struct SynopsisBox {
    pub(super) id: SharedString,
    pub(super) selector: String,
    pub(super) text: String,
    pub(super) empty: bool,
    pub(super) showing_opening: bool,
    pub(super) selected: bool,
    pub(super) compact: bool,
    pub(super) lines: usize,
}

fn edit_pencil(size: Pixels, rest: Hsla, hover: Hsla, group: SharedString) -> Div {
    div()
        .relative()
        .flex_none()
        .size(size)
        .child(
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .group_hover(group.clone(), |s| s.invisible())
                .child(Icon::new(IconName::Pencil).size(size).text_color(rest)),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .invisible()
                .group_hover(group, |s| s.visible())
                .child(Icon::new(IconName::Pencil).size(size).text_color(hover)),
        )
}

/// Resting synopsis box for scene and section cards, framed like a lightweight
/// text field with a subtle edit icon and hover affordance so it reads as
/// directly editable before clicking.
pub(super) fn render_synopsis_box(
    spec: SynopsisBox,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let (muted, fg, primary, input_border, bg, muted_bg, radius) = (
        theme.muted_foreground,
        theme.foreground,
        theme.primary,
        theme.input,
        theme.background,
        theme.muted,
        theme.radius,
    );
    let syn_group = SharedString::from(format!("syn-grp-{}", spec.id));
    let rest_bg = if spec.selected { bg } else { muted_bg.opacity(0.32) };
    let rest_border = if spec.selected { input_border } else { input_border.opacity(0.65) };
    let icon_rest = if spec.selected || spec.empty { muted.opacity(0.75) } else { muted.opacity(0.48) };
    let tip = if spec.showing_opening {
        "Opening prose · Click to write a synopsis"
    } else if spec.empty {
        "Click to write a synopsis"
    } else if spec.selected {
        "Click to edit synopsis"
    } else {
        "Click to select, then click to edit synopsis"
    };
    let text_el = if spec.compact {
        div().w_full().truncate().child(spec.text.replace('\n', " "))
    } else {
        div().line_clamp(spec.lines).text_ellipsis().child(spec.text)
    };
    let icon_el = edit_pencil(px(11.), icon_rest, primary, syn_group.clone())
        .when(!spec.compact, |d| d.mt(px(3.)));
    let selector = spec.selector;

    h_flex()
        .id(spec.id)
        .debug_selector(move || selector.clone())
        .group(syn_group)
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_hidden()
        .map(|box_el| {
            if spec.compact {
                box_el.items_center().px_1p5().py_0p5().gap_1()
            } else {
                box_el.items_start().px_2().py_1().gap_1p5()
            }
        })
        .rounded(radius)
        .border_1()
        .when(spec.empty, |box_el| box_el.border_dashed())
        .border_color(rest_border)
        .bg(rest_bg)
        .cursor_text()
        .hover(move |s| s.border_color(primary.opacity(0.75)).bg(bg))
        .tooltip(crate::keys::tip(tip))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_sm()
                .line_height(relative(1.38))
                .when(spec.empty, |t| t.text_color(muted))
                .when(spec.showing_opening, |t| t.italic())
                .when(!spec.empty, |t| t.text_color(fg.opacity(0.88)))
                .child(text_el),
        )
        .child(icon_el)
        .on_click(on_click)
        .into_any_element()
}

/// Compact click-to-edit synopsis strip beneath an expanded or folded section heading.
pub(super) fn render_heading_synopsis(
    section_id: &Slug,
    synopsis: &str,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let (muted, fg, primary, input_border, bg, radius) = (
        theme.muted_foreground,
        theme.foreground,
        theme.primary,
        theme.input,
        theme.background,
        theme.radius,
    );
    let id = SharedString::from(format!("board-sec-syn-{section_id}"));
    let selector = format!("board-sec-syn-{section_id}");
    let syn_group = SharedString::from(format!("sec-syn-grp-{section_id}"));
    let rest_bg = if selected { bg } else { bg.opacity(0.6) };
    let rest_border = if selected { input_border } else { input_border.opacity(0.6) };
    let icon_rest = if selected { muted.opacity(0.75) } else { muted.opacity(0.5) };

    h_flex()
        .id(id)
        .debug_selector(move || selector.clone())
        .group(syn_group.clone())
        .w_full()
        .items_center()
        .gap_1p5()
        .px_2()
        .py_0p5()
        .rounded(radius)
        .border_1()
        .border_color(rest_border)
        .bg(rest_bg)
        .cursor_text()
        .hover(move |s| s.border_color(primary.opacity(0.75)).bg(bg))
        .tooltip(crate::keys::tip("Click to edit synopsis"))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_xs()
                .text_color(muted)
                .group_hover(syn_group.clone(), move |s| s.text_color(fg))
                .child(synopsis.replace('\n', " ")),
        )
        .child(edit_pencil(px(10.), icon_rest, primary, syn_group))
        .on_click(on_click)
        .into_any_element()
}
