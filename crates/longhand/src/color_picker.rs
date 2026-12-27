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

mod gradient;
mod state;
mod swatches;
use crate::editor::draft::Screen;
use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::*;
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
    state: State,
    sample: Sample,
    input: Entity<InputState>,
    square: FocusHandle,
    hue: FocusHandle,
    drag: Option<(Axis, Bounds<Pixels>)>,
    swatches: Vec<swatches::Swatch>,
    hovered: Option<String>,
    _subscriptions: Vec<Subscription>,
}
impl EventEmitter<Choice> for Picker {}

impl Picker {
    pub fn new(original: Choice, seed: Color, sample: Sample, w: &mut Window, cx: &mut Context<Self>) -> Self {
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
        let swatches = swatches::build(cx, w, &mut subscriptions);
        Self {
            state,
            sample,
            input,
            square: cx.focus_handle().tab_stop(true),
            hue: cx.focus_handle().tab_stop(true),
            drag: None,
            swatches,
            hovered: None,
            _subscriptions: subscriptions,
        }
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
        if let Some(choice) = self.state.submit() {
            if self.state.touched && choice != self.state.original {
                cx.emit(choice);
            } else {
                w.close_dialog(cx);
            }
        } else {
            self.focus(w, cx);
            cx.notify();
        }
    }
    fn preview(&self, cx: &App) -> Div {
        let (ink, paper) = self.sample.colors(self.state.last);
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
            .children(
                (Screen::current(cx).theme && !matches!(self.sample.target, Target::Highlight))
                    .then_some("The editor is showing theme colors."),
            )
    }
}

impl Render for Picker {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .child(v_flex().gap_1().flex_1().child("Hex").child(Input::new(&self.input))),
            )
            .child(
                div()
                    .h_5()
                    .text_color(cx.theme().danger)
                    .children(self.state.error.then_some("Enter six hex digits, such as #244989.")),
            )
            .child(self.swatch_rows(w, cx))
            .child(self.preview(cx));
        let automatic = Button::new("automatic")
            .label("Automatic")
            .on_click(cx.listener(|p, _, w, cx| {
                let theme = longhand_theme::derive::Resolved::new(crate::theme::active(cx));
                let color = match p.sample.target {
                    Target::Text => theme.foreground,
                    Target::Background => theme.page,
                    Target::Highlight => Color::parse(crate::editor::draft::GOLD).expect("Gold is RGB"),
                };
                p.state.choose(Choice::Automatic, color);
                p.sync(w, cx);
            }));
        v_flex().gap_2().text_sm().child(body).child(
            h_flex()
                .gap_2()
                .justify_end()
                .child(automatic)
                .child(
                    Button::new("cancel-color")
                        .label("Cancel")
                        .on_click(|_, w, cx| w.close_dialog(cx)),
                )
                .child(
                    Button::new("apply-color")
                        .primary()
                        .label("Apply")
                        .on_click(cx.listener(|p, _, w, cx| p.apply(w, cx))),
                ),
        )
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
