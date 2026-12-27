//! Shared highlight controls. Each surface owns its selection and undo history.

mod cursor;
mod palette;

pub(crate) use palette::{SetHighlightColor, choose, label, remember};

pub(crate) use cursor::marker;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, Theme, h_flex};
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

pub(crate) fn ink(color: HighlightColor, theme: &Theme) -> Hsla {
    match color {
        HighlightColor::Gold => ink(
            HighlightColor::from_hex(super::draft::GOLD).expect("Gold is a six-digit hex swatch"),
            theme,
        ),
        HighlightColor::Green => theme.green,
        HighlightColor::Blue => theme.blue,
        HighlightColor::Pink => theme.magenta,
        HighlightColor::Red => theme.red,
        HighlightColor::Rgb(value) => rgb(value).into(),
    }
}

pub(crate) fn controls(
    focus: FocusHandle,
    enabled: bool,
    active: bool,
    editor: Option<WeakEntity<SceneEditor>>,
    current: Option<HighlightColor>,
    compact: bool,
    cx: &App,
) -> Div {
    let color = current.filter(|_| !active).unwrap_or_else(|| pen(cx));
    let review = editor.is_none();
    let name = label(color);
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
                Button::new("highlight-color")
                    .small()
                    .ghost()
                    .tab_stop(false)
                    .disabled(!enabled)
                    .accessibility_label(format!("Highlight color · {name}"))
                    .tooltip(format!("Highlight color · {name}"))
                    .child(div().size_3().rounded_sm().bg(ink(color, cx.theme())))
                    .dropdown_caret(true)
                    .dropdown_menu_with_anchor(
                        if review { Anchor::BottomLeft } else { Anchor::TopLeft },
                        move |menu, _, cx| {
                            if let Some(editor) = editor.as_ref().and_then(WeakEntity::upgrade) {
                                let handle = menu.focus_handle(cx);
                                editor.update(cx, |e, cx| e.keep_selection_with(Some(handle), cx));
                            }
                            palette::menu(menu.action_context(focus.clone()), color, cx)
                        },
                    ),
            ),
        )
}

/// The mounted scenes of one Continuous draft share the switch. Each
/// stroke belongs to the editor where the press landed.
pub(super) struct Tool {
    active: Entity<bool>,
    start: Option<Point<Pixels>>,
}

impl Tool {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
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
        .on_action(cx.listener(|e, action: &SetHighlightColor, _, cx| {
            if e.can_highlight() {
                let paint = e.highlighting(cx) || !e.highlight_target(cx).0;
                e.apply_highlight_color(action.0, paint, cx);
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
        self.highlighter.start.map(|_| ink(pen(cx), cx.theme()).opacity(0.42))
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
        let (enabled, current) = self.highlight_target(cx);
        if !self.can_highlight() {
            return;
        }
        let range = self.passage_range(cx);
        let text = self.text.clone();
        let editor = cx.weak_entity();
        let paint = self.highlighting(cx) || !enabled;
        let current = if paint { Some(pen(cx)) } else { current };
        choose(current, w, cx, move |color, cx| {
            if let Some(editor) = editor.upgrade() {
                editor.update(cx, |e, cx| {
                    if e.can_highlight() && (paint || (e.text == text && e.passage_range(cx) == range)) {
                        e.apply_highlight_color(color, paint, cx);
                    }
                });
            }
        });
    }

    fn apply_highlight_color(&mut self, color: HighlightColor, paint: bool, cx: &mut Context<Self>) {
        remember(color, cx);
        if paint {
            self.set_highlighter(true, cx);
        } else {
            self.change_highlight(self.passage_range(cx), Some(color), cx);
            cx.notify();
        }
    }

    fn change_highlight(
        &mut self,
        range: std::ops::Range<usize>,
        choice: Option<HighlightColor>,
        cx: &mut Context<Self>,
    ) {
        let Some(change) = self
            .annotations
            .annotations
            .highlight(range, &self.text, pen(cx), choice)
        else {
            return;
        };
        self.record_highlight(change, cx);
    }

    pub(crate) fn edit_highlight(&mut self, id: &str, color: Option<HighlightColor>, cx: &mut Context<Self>) {
        if self.can_highlight()
            && let Some(change) = self.annotations.annotations.edit_highlight(id, color)
        {
            self.record_highlight(change, cx);
        }
    }

    fn record_highlight(&mut self, change: HighlightChange, cx: &mut Context<Self>) {
        let step = self.state.update(cx, |s, _| s.push_undo_marker());
        self.annotations.highlights.insert(step, change);
        self.annotations_changed(cx);
    }
}
