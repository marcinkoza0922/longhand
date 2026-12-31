//! Shared color picker parsing and controls.

/// Parse an opaque six-digit RGB value, allowing a leading `#` and whitespace.
pub(crate) fn parse_hex(value: &str) -> Option<u32> {
    let value = value.trim();
    let digits = value.strip_prefix('#').unwrap_or(value);
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::parse_hex;

    #[test]
    fn accepts_only_six_rgb_digits() {
        assert_eq!(parse_hex(" #244989 "), Some(0x244989));
        assert_eq!(parse_hex("aBcDeF"), Some(0xabcdef));
        for invalid in ["#2449", "#fff", "#12345678", "##244989", "#gg4989", ""] {
            assert_eq!(parse_hex(invalid), None, "{invalid}");
        }
    }
}

mod draft;
mod gradient;
mod manage;
mod state;
mod swatches;
use crate::editor::draft::Screen;
use gpui_kit::component::{
    ActiveTheme as _, Selectable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::color_palette::ColorPalette;
use longhand_theme::Color;
pub use state::Choice;
use state::{Axis, Hsv, State};

pub enum Target {
    Text,
    Background,
    Highlight,
}
pub struct Sample {
    pub words: String,
    pub ink: Color,
    pub automatic_ink: bool,
    pub automatic_paper: bool,
    pub paper: Color,
    pub target: Target,
}
impl Sample {
    fn colors(&self, c: Color) -> (Color, Color) {
        match self.target {
            Target::Text => (c, self.paper),
            Target::Background => (self.ink, c),
            Target::Highlight => (
                self.ink,
                c.with_alpha(crate::editor::highlight::OPACITY).over(self.paper),
            ),
        }
    }
}

pub struct Picker {
    palette: Entity<Palette>,
    manager: Option<manage::Manager>,
    row: bool,
    quick: bool,
    apply_seed: bool,
    form: bool,
    inherit: bool,
    upgrade: bool,
    state: State,
    sample: Sample,
    input: Entity<InputState>,
    square: FocusHandle,
    hue: FocusHandle,
    drag: Option<(Axis, Bounds<Pixels>)>,
    swatches: Vec<swatches::Swatch>,
    swatch_subscriptions: Vec<Subscription>,
    hovered: Option<String>,
    _subscriptions: Vec<Subscription>,
}
impl EventEmitter<Choice> for Picker {}
pub enum Custom {
    Pick,
    Manage,
}
impl EventEmitter<Custom> for Picker {}

impl Picker {
    pub fn new(
        original: Choice,
        seed: Color,
        sample: Sample,
        palette: &Entity<Palette>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = State::new(original, seed);
        let input = cx.new(|cx| InputState::new(w, cx).default_value(state.raw.clone()));
        let mut subscriptions = vec![
            cx.subscribe_in(&input, w, |p, field, event: &InputEvent, w, cx| match event {
                InputEvent::Change => {
                    let raw = field.read(cx).value().to_string();
                    if raw != p.state.raw {
                        p.state.input(raw);
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } => p.apply(w, cx),
                InputEvent::Focus | InputEvent::Blur => {}
            }),
        ];
        subscriptions.push(cx.observe_global_in::<crate::theme::document::Page>(w, Self::page_changed));
        subscriptions.push(cx.observe_in(palette, w, |p, palette, w, cx| {
            let palette = palette.read(cx).colors.clone();
            p.hovered = None;
            p.swatch_subscriptions.clear();
            p.swatches = swatches::build(&palette, &p.sample.target, cx, w, &mut p.swatch_subscriptions);
            cx.notify();
        }));
        let shared = palette.clone();
        let palette = palette.read(cx).colors.clone();
        let mut swatch_subscriptions = Vec::new();
        let swatches = swatches::build(&palette, &sample.target, cx, w, &mut swatch_subscriptions);
        Self {
            palette: shared,
            manager: None,
            row: false,
            quick: false,
            apply_seed: false,
            form: false,
            inherit: false,
            upgrade: false,
            state,
            sample,
            input,
            square: cx.focus_handle().tab_stop(true),
            hue: cx.focus_handle().tab_stop(true),
            drag: None,
            swatches,
            swatch_subscriptions,
            hovered: None,
            _subscriptions: subscriptions,
        }
    }
    pub fn quick(mut self) -> Self {
        self.quick = true;
        self
    }
    pub fn apply_seed(mut self, enabled: bool) -> Self {
        self.apply_seed = enabled;
        self
    }
    pub fn in_form(mut self, inherit: bool) -> Self {
        self.form = true;
        self.inherit = inherit;
        self
    }
    pub fn upgrade(mut self, upgrade: bool) -> Self {
        self.upgrade = upgrade;
        self
    }
    pub fn first_focus(&self) -> Option<FocusHandle> {
        self.swatches.first().map(|row| row.focus.clone())
    }
    pub fn focus(&self, w: &mut Window, cx: &mut App) {
        self.input.update(cx, |i, cx| {
            i.focus(w, cx);
            i.select_all(w, cx);
        });
    }
    fn sync(&self, w: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).value().as_str() != self.state.raw {
            self.input
                .update(cx, |i, cx| i.set_value(self.state.raw.clone(), w, cx));
        }
        cx.notify();
    }
    fn changed(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let color = self.state.hsv.color();
        self.state.update(Choice::Rgb(color), color);
        self.sync(w, cx);
    }
    pub fn apply(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.drag = None;
        if self.manager.is_some() {
            self.save_palette(w, cx);
            return;
        }
        if let Some(choice) = self.state.submit() {
            if self.apply_seed || self.state.touched && !self.unchanged() {
                cx.emit(choice);
            } else if self.quick || self.form {
                cx.emit(self.state.original);
            } else {
                w.close_dialog(cx);
            }
        } else {
            self.focus(w, cx);
            cx.notify();
        }
    }
    fn preview(&self, cx: &App) -> Div {
        let (mut ink, paper) = self.sample.colors(self.state.last);
        if matches!(self.sample.target, Target::Background)
            && matches!(self.state.candidate, Choice::Slot(_))
            && self.sample.automatic_ink
        {
            ink = crate::theme::document::automatic(ink, paper);
        }
        let (size, line) = crate::editor::prose_size(cx);
        let words = if self.sample.words.trim().is_empty() {
            "Dear Mara, the ship came in on the evening tide."
        } else {
            &self.sample.words
        };
        v_flex()
            .gap_1()
            .child(
                div()
                    .p_2()
                    .bg(crate::theme::hsla(paper))
                    .text_color(crate::theme::hsla(ink))
                    .font_family(crate::editor::prose_font(cx))
                    .text_size(size)
                    .line_height(size * line)
                    .h(size * line * 2. + px(16.))
                    .overflow_hidden()
                    .child(words.to_owned()),
            )
            .child(
                div()
                    .h_5()
                    .text_xs()
                    .text_color(cx.theme().warning)
                    .children((ink.contrast(paper) < 4.5).then_some("Low contrast on this page.")),
            )
    }
}

impl Render for Picker {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.manager.is_some() && !self.row {
            return self.management(w, cx).into_any_element();
        }
        let highlight = matches!(self.sample.target, Target::Highlight);
        let theme = crate::theme::document::current(cx);
        let color = match self.sample.target {
            Target::Text => theme.foreground,
            Target::Background => theme.page,
            Target::Highlight => crate::theme::document::marker(longhand_core::color_palette::Slot::GOLD, cx),
        };
        let hex = color.to_hex().to_uppercase();
        let selected = self.state.candidate == Choice::Automatic;
        let automatic = Button::new("automatic")
            .when(highlight, |button| button.label("Gold"))
            .when(!highlight, |button| {
                button
                    .selected(selected)
                    .toggled(selected)
                    .accessibility_label(format!("Automatic, {hex}, follows page"))
                    .tooltip("Use the default color for this page.")
                    .child("Automatic")
                    .child(
                        swatches::chip(color, selected, cx)
                            .size_4()
                            .line_height(px(14.)),
                    )
                    .child(hex)
            })
            .on_click(cx.listener(move |p, _, w, cx| {
                let choice = if matches!(p.sample.target, Target::Highlight) {
                    Choice::Slot(longhand_core::color_palette::Slot::GOLD)
                } else {
                    Choice::Automatic
                };
                p.state.choose(choice, color);
                p.sync(w, cx);
                if p.quick && !p.row {
                    p.apply(w, cx);
                }
            }));
        let inherit = Button::new("inherit")
            .label("Inherit")
            .on_click(cx.listener(|p, _, w, cx| {
                let theme = crate::theme::document::current(cx);
                let seed = if matches!(p.sample.target, Target::Text) {
                    theme.foreground
                } else {
                    theme.page
                };
                p.state.choose(Choice::Inherit, seed);
                p.sync(w, cx);
                if p.quick && !p.row {
                    p.apply(w, cx);
                }
            }));
        if self.quick && !self.row {
            return v_flex()
                .id("quick-colors")
                .max_h(px(340.))
                .overflow_y_scrollbar()
                .gap_2()
                .p_2()
                .text_sm()
                .children((!highlight || self.inherit).then(|| {
                    h_flex()
                        .gap_2()
                        .children((!highlight).then_some(automatic))
                        .children((!highlight).then(|| {
                            div().text_color(cx.theme().muted_foreground).child("Follows page")
                        }))
                        .children(self.inherit.then_some(inherit))
                }))
                .child(self.swatch_rows(w, cx))
                .child(self.manage_button(cx))
                .child(
                    div().debug_selector(|| "custom-color".into()).child(
                        Button::new("custom-color")
                            .w_full()
                            .label("Custom color…")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(Custom::Pick))),
                    ),
                )
                .into_any_element();
        }
        let border = cx.theme().border;
        let chip = |name, color: Color| {
            v_flex().gap_1().child(name).child(
                div()
                    .h_8()
                    .w_12()
                    .border_1()
                    .border_color(border)
                    .bg(crate::theme::hsla(color)),
            )
        };
        let body = v_flex()
            .id("color-body")
            .gap_2()
            .p_2()
            .pr_4()
            .children(self.name_field(cx))
            .max_h((w.viewport_size().height - px(200.)).max(px(140.)))
            .overflow_y_scrollbar()
            .child(
                h_flex()
                    .h((w.viewport_size().height - px(520.)).clamp(px(112.), px(224.)))
                    .gap_3()
                    .flex_none()
                    .child(self.gradient(Axis::Square, w, cx))
                    .child(self.gradient(Axis::Hue, w, cx)),
            )
            .child(
                h_flex()
                    .gap_3()
                    .items_end()
                    .child(chip("Current", self.state.current))
                    .child(chip("New", self.state.last))
                    .child(
                        v_flex().gap_1().flex_1().child("Hex").child(
                            div()
                                .debug_selector(|| "color-hex".into())
                                .child(Input::new(&self.input)),
                        ),
                    )
                    .when(!self.row, |body| body.child(self.add_button(cx))),
            )
            .child(
                div()
                    .h_5()
                    .text_color(cx.theme().danger)
                    .children(self.state.error.then_some("Enter six hex digits, such as #244989.")),
            )
            .when(!self.row && self.swatches.len() > 16, |body| body.child(self.manage_button(cx)))
            .child(self.swatch_rows(w, cx))
            .when(!self.row && self.swatches.len() <= 16, |body| body.child(self.manage_button(cx)))
            .child(self.preview(cx))
            .children(
                (self.upgrade
                    && self.state.touched
                    && !self.state.error
                    && self.state.candidate != self.state.original)
                    .then_some("Saving draft formatting upgrades this project to format 6."),
            );
        v_flex()
            .gap_2()
            .text_sm()
            .child(body)
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .justify_end()
                    .children((!self.row).then_some(automatic))
                    .children((!self.row && self.inherit).then_some(inherit))
                    .child(
                        Button::new("cancel-color")
                            .label("Cancel")
                            .on_click(cx.listener(|p, _, w, cx| {
                                if p.row {
                                    p.back(w, cx);
                                } else if p.form {
                                    cx.emit(p.state.original);
                                } else {
                                    w.close_dialog(cx);
                                }
                            })),
                    )
                    .child(
                        div().debug_selector(|| "apply-color".into()).child(
                            Button::new("apply-color")
                                .primary()
                                .label(if self.row {
                                    "Done"
                                } else if self.form {
                                    "Use color"
                                } else {
                                    "Apply"
                                })
                                .on_click(cx.listener(|p, _, w, cx| p.apply(w, cx))),
                        ),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod preview_tests {
    use super::{Color, Sample, Target};

    #[test]
    fn warning_tracks_the_composited_page() {
        let mut sample = Sample {
            words: String::new(),
            ink: Color::BLACK,
            automatic_ink: true,
            automatic_paper: true,
            paper: Color::WHITE,
            target: Target::Text,
        };
        let low = |sample: &Sample, c| {
            let (ink, paper) = sample.colors(c);
            ink.contrast(paper) < 4.5
        };
        assert!(low(&sample, Color::WHITE));
        assert!(!low(&sample, Color::BLACK));
        sample.target = Target::Background;
        assert!(low(&sample, Color::BLACK));
        sample.target = Target::Highlight;
        assert!(!low(&sample, Color::BLACK));
    }
}

/// Read-only palette shared by the workspace's editors and Highlights.
pub struct Palette {
    pub(crate) colors: ColorPalette,
    pub(crate) workspace: WeakEntity<crate::workspace::Workspace>,
}

impl std::ops::Deref for Palette {
    type Target = ColorPalette;
    fn deref(&self) -> &Self::Target {
        &self.colors
    }
}
