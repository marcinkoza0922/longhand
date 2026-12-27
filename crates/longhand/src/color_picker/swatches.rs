//! Named choices and distinct recent colors, with retained keyboard focus.
use super::*;
use longhand_core::color_palette::ColorPalette;

pub(super) struct Swatch {
    id: String,
    label: String,
    color: Color,
    focus: FocusHandle,
    recent: bool,
}

pub(super) fn build(cx: &mut Context<Picker>, w: &mut Window, subs: &mut Vec<Subscription>) -> Vec<Swatch> {
    let mut rows = Vec::new();
    let recent = Screen::current(cx).colors;
    let mut add = |id: String, label: String, color: Color, recent: bool| {
        let focus = cx
            .focus_handle()
            .tab_stop(rows.is_empty() || recent && !rows.iter().any(|s: &Swatch| s.recent));
        subs.push(cx.on_focus(&focus, w, |_, _, cx| cx.notify()));
        subs.push(cx.on_blur(&focus, w, |_, _, cx| cx.notify()));
        rows.push(Swatch {
            id,
            label,
            color,
            focus,
            recent,
        });
    };
    for row in ColorPalette::defaults() {
        if let Some(color) = Color::parse(&row.hex) {
            add(row.id.to_string(), format!("{} · {}", row.name, row.hex), color, false);
        }
    }
    let mut seen = longhand_core::color_palette::SWATCHES
        .iter()
        .map(|(_, hex)| hex.to_string())
        .collect::<std::collections::HashSet<_>>();
    for value in recent {
        let hex = value.to_uppercase();
        if parse_hex(&hex).is_some()
            && seen.insert(hex.clone())
            && let Some(c) = Color::parse(&hex)
        {
            add(hex.clone(), hex, c, true);
        }
    }
    rows
}
impl Picker {
    pub(super) fn swatch_rows(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let selected = match self.state.candidate {
            Choice::Automatic => "Automatic".into(),
            Choice::Mixed => "Mixed".into(),
            Choice::Inherit => "Inherit".into(),
            Choice::Rgb(c) => self
                .swatches
                .iter()
                .find(|s| s.color.to_hex() == c.to_hex())
                .map_or_else(|| c.to_hex().to_uppercase(), |s| s.label.clone()),
        };
        let focused = self
            .swatches
            .iter()
            .find(|s| s.focus.is_focused(w))
            .map(|s| s.label.clone());
        let mut rows = v_flex()
            .gap_1()
            .child(div().h_5().child(self.hovered.clone().or(focused).unwrap_or(selected)));
        for (recent, title) in [(false, "Longhand colors"), (true, "Recent")] {
            let mut grid = h_flex().gap_1().flex_wrap();
            let mut any = false;
            for (index, s) in self.swatches.iter().enumerate().filter(|(_, s)| s.recent == recent) {
                any = true;
                let c = s.color;
                let label = s.label.clone();
                let checked = matches!(self.state.candidate,Choice::Rgb(rgb) if rgb.to_hex()==c.to_hex());
                let mark = if c.is_dark() { Color::WHITE } else { Color::BLACK };
                grid = grid.child(
                    div()
                        .id(SharedString::from(format!("swatch-{}", s.id)))
                        .on_hover(cx.listener(move |p, hover: &bool, _, cx| {
                            p.hovered = hover.then(|| label.clone());
                            cx.notify();
                        }))
                        .child(
                            Button::new(SharedString::from(s.id.clone()))
                                .track_focus(&s.focus)
                                .compact()
                                .w_10()
                                .h_10()
                                .accessibility_label(s.label.clone())
                                .tooltip(s.label.clone())
                                .child(
                                    div()
                                        .size_6()
                                        .rounded_sm()
                                        .border_1()
                                        .border_color(cx.theme().border)
                                        .bg(crate::theme::hsla(c))
                                        .text_color(crate::theme::hsla(mark))
                                        .text_center()
                                        .children(checked.then_some("✓")),
                                )
                                .on_click(cx.listener(move |p, _, w, cx| {
                                    p.state.choose(Choice::Rgb(c), c);
                                    p.sync(w, cx);
                                })),
                        ),
                );
                if s.focus.is_focused(w) {
                    grid = grid.on_key_down(cx.listener(move |p, e: &KeyDownEvent, w, cx| {
                        let next = match e.keystroke.key.as_str() {
                            "left" | "up" => index.checked_sub(1),
                            "right" | "down" => Some(index + 1),
                            _ => return,
                        };
                        if let Some(s) = next.and_then(|i| p.swatches.get(i)).filter(|s| s.recent == recent) {
                            s.focus.focus(w, cx);
                        }
                        cx.stop_propagation();
                    }));
                }
            }
            if any {
                rows = rows.child(div().text_xs().child(title)).child(grid);
            }
        }
        rows
    }
}
