//! Shared highlight controls. Each surface owns its selection and undo history.

mod cursor;
mod palette;

use crate::color_picker::Picker;
pub(crate) use palette::{chosen, dialog, label, picker, recent};

pub(crate) use cursor::marker;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::{HighlightChange, HighlightColor};

use super::SceneEditor;

actions!(scene_editor, [ToggleHighlighter, ToggleHighlight, ChooseHighlightColor]);

/// Opacity of private highlights on the writing page and in color previews.
pub(crate) const OPACITY: f32 = 0.32;

struct Pen(HighlightColor);
impl Global for Pen {}

pub(crate) fn pen(cx: &App) -> HighlightColor {
    cx.try_global::<Pen>().map(|p| p.0).unwrap_or_default()
}

pub(crate) fn ink(color: HighlightColor, cx: &App) -> Hsla {
    let theme = crate::theme::document::theme(cx);
    match color {
        HighlightColor::Gold => ink(HighlightColor::Palette(longhand_core::color_palette::Slot::GOLD), cx),
        HighlightColor::Palette(slot) => crate::theme::hsla(crate::theme::document::marker(slot, cx)),
        HighlightColor::Green => theme.green,
        HighlightColor::Blue => theme.blue,
        HighlightColor::Pink => theme.magenta,
        HighlightColor::Red => theme.red,
        HighlightColor::Rgb(value) => rgb(value).into(),
    }
}

impl SceneEditor {
    pub(super) fn highlight_controls(
        &self,
        focus: FocusHandle,
        enabled: bool,
        compact: bool,
        cx: &Context<Self>,
    ) -> Div {
        let active = self.highlighting(cx);
        let current = self.highlight_target(cx).1;
        let color = current.filter(|_| !active).unwrap_or_else(|| pen(cx));
        let editor = cx.weak_entity();
        let name = self
            .palette
            .as_ref()
            .map_or_else(|| color.name(), |p| label(color, p.read(cx)));
        let title = if active { "Stop highlighting" } else { "Highlighter" };
        let tip = if active {
            "Stop highlighting · Esc"
        } else {
            "Highlighter · Drag over text to highlight"
        };
        let target = focus.clone();
        h_flex()
            .flex_none()
            .child(
                div().debug_selector(|| "highlight".into()).child(
                    Button::new("highlight")
                        .small()
                        .ghost()
                        .tab_stop(false)
                        .disabled(!enabled)
                        .selected(active)
                        .toggled(active)
                        .accessibility_label(title)
                        .icon(IconName::Highlighter)
                        .when(!compact, |b| b.label("Highlighter"))
                        .tooltip(tip)
                        .on_click(move |_, w, cx| {
                            target.focus(w, cx);
                            target.dispatch_action(&ToggleHighlighter, w, cx);
                        }),
                ),
            )
            .child(
                div().debug_selector(|| "highlight-color".into()).child(
                    Picker::popover(
                        "private-highlight",
                        Button::new("highlight-color")
                            .small()
                            .ghost()
                            .tab_stop(false)
                            .disabled(!enabled)
                            .accessibility_label(format!("Highlight color · {name}"))
                            .tooltip(format!("Highlight color · {name}"))
                            .child(div().size_3().rounded_sm().bg(ink(color, cx)))
                            .dropdown_caret(true),
                        self.highlighter.quick.clone(),
                        move |open, w, cx| {
                            if let Some(editor) = editor.upgrade() {
                                editor.update(cx, |e, cx| {
                                    if *open {
                                        e.open_highlight_picker(true, w, cx);
                                    } else {
                                        e.close_highlight_picker(w, cx);
                                    }
                                });
                            }
                        },
                    )
                    .anchor(Anchor::TopLeft),
                ),
            )
    }
}

/// The mounted scenes of one Continuous draft share the switch. Each
/// stroke belongs to the editor where the press landed.
pub(super) struct Tool {
    quick: Option<Entity<Picker>>,
    active: Entity<bool>,
    start: Option<Point<Pixels>>,
}

impl Tool {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            quick: None,
            active: cx.new(|_| false),
            start: None,
        }
    }
}

impl SceneEditor {
    pub(crate) fn share_highlighter(&mut self, active: Entity<bool>, cx: &mut Context<Self>) {
        cx.observe(&active, |_, _, cx| cx.notify()).detach();
        self.highlighter.active = active;
    }

    pub(super) fn can_highlight(&self) -> bool {
        self.annotations.enabled() && !self.read_only
    }

    pub(super) fn highlighting(&self, cx: &App) -> bool {
        self.can_highlight() && *self.highlighter.active.read(cx)
    }

    fn set_highlighter(&mut self, active: bool, cx: &mut Context<Self>) {
        self.highlighter.start = None;
        self.hide_card(cx);
        self.highlighter.active.update(cx, |on, cx| {
            *on = active;
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn highlighter_actions(&self, div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(|e, _: &ToggleHighlighter, _, cx| {
            if e.can_highlight() {
                e.set_highlighter(!e.highlighting(cx), cx);
            }
        }))
        .when(self.highlighting(cx), |div| {
            div.on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
                .capture_action(cx.listener(|e, _: &gpui_base::input::Escape, _, cx| e.stop_highlighting(cx)))
                .capture_action(cx.listener(|e, _: &super::modal::NormalMode, _, cx| e.stop_highlighting(cx)))
                .capture_key_down(cx.listener(|e, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" {
                        e.stop_highlighting(cx);
                    }
                }))
                .capture_any_mouse_down(cx.listener(|e, event: &MouseDownEvent, _, cx| {
                    if event.button == MouseButton::Right {
                        return e.stop_highlighting(cx);
                    }
                    let plain =
                        event.button == MouseButton::Left && event.click_count == 1 && !event.modifiers.modified();
                    let over_text = e
                        .state
                        .read(cx)
                        .text_bounds()
                        .is_some_and(|b| b.contains(&event.position));
                    if over_text && event.button == MouseButton::Left && event.modifiers == Modifiers::shift() {
                        let at = e.state.read(cx).index_for_mouse_position(event.position).0;
                        if let Some(change) = e.annotations.annotations.erase_highlight(at) {
                            e.record_highlight(change, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }
                    e.highlighter.start = (plain && over_text).then_some(event.position);
                    cx.notify();
                }))
                .capture_any_mouse_up(cx.listener(Self::finish_stroke))
                .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_stroke))
        })
    }

    fn stop_highlighting(&mut self, cx: &mut Context<Self>) {
        self.set_highlighter(false, cx);
        cx.stop_propagation();
    }

    fn finish_stroke(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left {
            return;
        }
        let Some(start) = self.highlighter.start.take() else {
            return;
        };
        cx.notify();
        let range = self.selection(cx);
        if !self.highlighting(cx) || start == event.position || range.is_empty() {
            return;
        }
        self.change_highlight(range, Some(pen(cx)), cx);
        let at = self.cursor(cx);
        self.state.update(cx, |s, cx| s.set_selected_range(at..at, cx));
    }

    pub(super) fn stroke_color(&self, cx: &App) -> Option<Hsla> {
        self.highlighter.start.map(|_| ink(pen(cx), cx).opacity(0.42))
    }

    pub(super) fn highlight_target(&self, cx: &App) -> (bool, Option<HighlightColor>) {
        if !self.can_highlight() {
            return (false, None);
        }
        let range = self.passage_range(cx);
        let current = self
            .annotations()
            .highlight_at(&range)
            .map(|(a, _)| a.highlight_color());
        let enabled = current.is_some() || self.text.get(range).is_some_and(|s| !s.trim().is_empty());
        (enabled, current)
    }

    pub(super) fn on_toggle_highlight(&mut self, _: &ToggleHighlight, _: &mut Window, cx: &mut Context<Self>) {
        if self.highlight_target(cx).0 {
            self.change_highlight(self.passage_range(cx), None, cx);
        } else if self.can_highlight() && self.selection(cx).is_empty() {
            self.set_highlighter(!self.highlighting(cx), cx);
        }
    }

    pub(super) fn on_highlight_color(&mut self, _: &ChooseHighlightColor, w: &mut Window, cx: &mut Context<Self>) {
        self.open_highlight_picker(false, w, cx);
    }

    fn apply_highlight_color(&mut self, color: HighlightColor, paint: bool, cx: &mut Context<Self>) {
        if paint {
            self.set_highlighter(true, cx);
        } else if !self.change_highlight(self.passage_range(cx), Some(color), cx) {
            return;
        }
        cx.set_global(Pen(color));
        recent(color, cx);
    }

    fn change_highlight(
        &mut self,
        range: std::ops::Range<usize>,
        choice: Option<HighlightColor>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(change) = self
            .annotations
            .annotations
            .highlight(range, &self.text, pen(cx), choice)
        else {
            return false;
        };
        self.record_highlight(change, cx);
        true
    }

    pub(crate) fn edit_highlight(&mut self, id: &str, color: Option<HighlightColor>, cx: &mut Context<Self>) {
        if self.can_highlight()
            && let Some(change) = self.annotations.annotations.edit_highlight(id, color)
        {
            self.record_highlight(change, cx);
            if let Some(color) = color {
                recent(color, cx);
            }
        }
    }

    fn record_highlight(&mut self, change: HighlightChange, cx: &mut Context<Self>) {
        let step = self.state.update(cx, |s, _| s.push_undo_marker());
        self.annotations.highlights.insert(step, change);
        self.annotations_changed(cx);
    }
}
