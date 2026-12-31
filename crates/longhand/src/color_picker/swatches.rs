//! Named choices and distinct recent colors, with retained keyboard focus.
use super::*;
use longhand_core::color_palette::{ColorPalette, Slot};

const SIDE: Rems = rems(2.5);
const GAP: Rems = rems(0.25);

pub(super) struct Swatch {
    id: String,
    label: String,
    color: Color,
    pub(super) focus: FocusHandle,
    group: &'static str,
    choice: Choice,
}

pub(super) fn build(
    palette: &ColorPalette,
    target: &Target,
    cx: &mut Context<Picker>,
    w: &mut Window,
    subs: &mut Vec<Subscription>,
) -> Vec<Swatch> {
    let mut rows = Vec::new();
    let recent = Screen::current(cx).colors;
    let builtins = Slot::ALL.map(|slot| target.swatch(slot, cx));
    let mut add = |id: String, label: String, color: Color, group: &'static str, choice: Choice| {
        let focus = cx
            .focus_handle()
            .tab_stop(rows.last().is_none_or(|s: &Swatch| s.group != group));
        subs.push(cx.on_focus(&focus, w, |_, _, cx| cx.notify()));
        subs.push(cx.on_blur(&focus, w, |_, _, cx| cx.notify()));
        rows.push(Swatch {
            id,
            label,
            color,
            focus,
            group,
            choice,
        });
    };
    let mut seen = std::collections::HashSet::new();
    for (slot, color) in Slot::ALL.into_iter().zip(builtins) {
        add(
            slot.key().into(),
            format!("{} · {}", slot.name(), color.to_hex().to_uppercase()),
            color,
            "Longhand colors",
            Choice::Slot(slot),
        );
    }
    for row in &palette.colors {
        seen.insert(row.hex.to_uppercase());
        if let Some(color) = Color::parse(&row.hex) {
            add(
                format!("project-{}", row.id),
                format!("{} · {}", row.name, row.hex),
                color,
                "Project colors",
                Choice::Rgb(color),
            );
        }
    }
    for value in recent.into_iter().take(8) {
        let hex = value.to_uppercase();
        if parse_hex(&hex).is_some()
            && seen.insert(hex.clone())
            && let Some(c) = Color::parse(&hex)
        {
            add(
                hex.clone(),
                palette.label(&hex).to_owned(),
                c,
                "Recent",
                Choice::Rgb(c),
            );
        }
    }
    rows
}
pub(super) fn chip(color: Color, checked: bool, cx: &App) -> Div {
    let mark = if color.is_dark() {
        Color::WHITE
    } else {
        Color::BLACK
    };
    div()
        .rounded_sm()
        .border_1()
        .border_color(cx.theme().border)
        .bg(crate::theme::hsla(color))
        .text_color(crate::theme::hsla(mark))
        .text_center()
        .children(checked.then_some("✓"))
}

impl Target {
    fn swatch(&self, slot: Slot, cx: &App) -> Color {
        match self {
            Self::Highlight => crate::theme::document::marker(slot, cx),
            Self::Background | Self::Text => {
                crate::theme::document::swatch(slot, matches!(self, Self::Background), cx)
            }
        }
    }
}

impl Picker {
    // Retain focus handles and any partially typed hex value when the
    // operating system or a live theme preview changes the writing page.
    pub(super) fn page_changed(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let target = &self.sample.target;
        for swatch in &mut self.swatches {
            if let Choice::Slot(slot) = swatch.choice {
                swatch.color = target.swatch(slot, cx);
                swatch.label =
                    format!("{} · {}", slot.name(), swatch.color.to_hex().to_uppercase());
            }
        }
        self.hovered = None;
        let page = crate::theme::document::current(cx);
        if self.sample.automatic_ink {
            self.sample.ink = page.foreground;
        }
        if self.sample.automatic_paper {
            self.sample.paper = page.page;
        }
        let adaptive = |choice| match choice {
            Choice::Slot(slot) => Some(target.swatch(slot, cx)),
            Choice::Automatic | Choice::Inherit => Some(if matches!(target, Target::Text) {
                page.foreground
            } else {
                page.page
            }),
            Choice::Mixed | Choice::Rgb(_) => None,
        };
        if let Some(color) = adaptive(self.state.original) {
            self.state.current = color;
        }
        if let Some(color) = adaptive(self.state.candidate)
            && parse_hex(&self.state.raw).is_some()
        {
            let touched = self.state.touched;
            self.state.choose(self.state.candidate, color);
            self.state.touched = touched;
            self.sync(w, cx);
        }
        cx.notify();
    }

    pub(super) fn swatch_rows(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let label = self
            .hovered
            .clone()
            .or_else(|| (self.state.candidate == Choice::Mixed).then(|| "Mixed".to_owned()));
        let quick = self.quick && !self.row;
        let mut rows = v_flex().gap_1();
        if !quick {
            rows = rows.child(div().h_5().truncate().children(label.clone()));
        }
        for title in ["Longhand colors", "Project colors", "Recent"] {
            let mut grid = h_flex().gap(GAP).flex_wrap().when(quick, |grid| {
                let columns = u16::try_from(Slot::ALL.len()).expect("built-in palette fits in u16");
                grid.max_w((SIDE + GAP) * f32::from(columns) - GAP)
            });
            let mut any = false;
            for (index, s) in self
                .swatches
                .iter()
                .enumerate()
                .filter(|(_, s)| s.group == title)
            {
                any = true;
                let c = s.color;
                let label = s.label.clone();
                let name = s.label.split(" · ").next().unwrap_or_default();
                let selector = if title == "Project colors"
                    && Slot::ALL.iter().any(|slot| slot.name() == name)
                {
                    format!("swatch-{}", s.id)
                } else {
                    format!("swatch-{name}")
                };
                let choice = if self.row { Choice::Rgb(c) } else { s.choice };
                let checked = self.state.candidate == choice;
                grid = grid.child(
                    div()
                        .id(SharedString::from(format!("swatch-{}", s.id)))
                        .flex_none()
                        .debug_selector(move || selector.clone())
                        .on_hover(cx.listener(move |p, hover: &bool, _, cx| {
                            p.hovered = hover.then(|| label.clone());
                            cx.notify();
                        }))
                        .child(
                            Button::new(SharedString::from(s.id.clone()))
                                .track_focus(&s.focus)
                                .compact()
                                .size(SIDE)
                                .accessibility_label(s.label.clone())
                                .tooltip(s.label.clone())
                                .child(chip(c, checked, cx).size_6())
                                .on_click(cx.listener(move |p, _, w, cx| {
                                    p.state.choose(choice, c);
                                    p.sync(w, cx);
                                    if p.quick && !p.row {
                                        p.apply(w, cx);
                                    }
                                })),
                        ),
                );
                if s.focus.is_focused(w) {
                    grid = grid.on_key_down(cx.listener(move |p, e: &KeyDownEvent, w, cx| {
                        let next = match e.keystroke.key.as_str() {
                            "enter" | "space" => {
                                p.state.choose(choice, c);
                                p.sync(w, cx);
                                if p.quick && !p.row {
                                    p.apply(w, cx);
                                }
                                cx.stop_propagation();
                                return;
                            }
                            "left" | "up" => index.checked_sub(1),
                            "right" | "down" => Some(index + 1),
                            _ => return,
                        };
                        if let Some(s) = next
                            .and_then(|i| p.swatches.get(i))
                            .filter(|s| s.group == title)
                        {
                            s.focus.focus(w, cx);
                            cx.notify();
                        }
                        cx.stop_propagation();
                    }));
                }
            }
            if any {
                let heading = h_flex().gap_2().text_xs().child(title).when(
                    quick && title == "Longhand colors",
                    |heading| {
                        heading.child(div().flex_1().min_w_0().truncate().children(label.clone()))
                    },
                );
                rows = rows.child(heading).child(grid);
            }
        }
        rows
    }
}
