//! Draw the book, reading controls and progress inside the workspace.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;

use super::{Place, ReadingColors, ReadingSession, Workspace};

fn bar_button(
    id: &'static str,
    label: impl Into<SharedString>,
    tip: impl Into<SharedString>,
    cx: &mut Context<Workspace>,
    action: &'static str,
) -> Button {
    Button::new(id)
        .small()
        .ghost()
        .label(label)
        .tooltip(tip)
        .on_click(cx.listener(move |this, _, window, cx| {
            this.reading_action(action, window, cx);
        }))
}

impl ReadingSession {
    fn line(
        &self,
        index: usize,
        colors: ReadingColors,
        cx: &mut Context<Workspace>,
    ) -> Option<AnyElement> {
        let line = self.pages.lines.get(index)?;
        let Place { row: i, byte } = line.point;
        let row = self.content.rows.get(i)?;
        let height = self.pages.height;

        if let Some(figure) = &row.figure {
            return Some(super::images::render_figure(
                figure,
                &self.content.assets,
                self.pages.width,
                colors,
            ));
        }
        if let Some((_, title)) = &row.delimiter {
            let label = if title.is_empty() {
                "Untitled scene".to_owned()
            } else {
                title.clone()
            };
            return Some(
                h_flex()
                    .id(("reading-delimiter", index))
                    .debug_selector(move || format!("reading-delimiter-{index}"))
                    .h(height)
                    .w_full()
                    .flex_none()
                    .items_center()
                    .gap_3()
                    .text_xs()
                    .text_color(colors.muted)
                    .child(div().flex_1().h(px(1.)).bg(colors.border))
                    .child(
                        div()
                            .flex_none()
                            .truncate()
                            .max_w(px(280.))
                            .child(label),
                    )
                    .child(div().flex_1().h(px(1.)).bg(colors.border))
                    .into_any_element(),
            );
        }

        let piece = row.text.get(byte..line.end)?;
        let selected = self.range().map_or(0..0, |range| self.content.displayed(&range, i));
        let mut style_runs = Vec::new();
        for (span, style) in &row.styles {
            let start = span.start.max(byte);
            let end = span.end.min(line.end);
            if start >= end {
                continue;
            }
            let a = selected.start.clamp(start, end);
            let b = selected.end.clamp(start, end);
            for part in [start..a, a..b, b..end] {
                if !part.is_empty() {
                    let mut style = *style;
                    if selected.contains(&part.start) {
                        style.background_color = Some(colors.selection);
                    }
                    style_runs.push((part.start - byte..part.end - byte, style));
                }
            }
        }
        let text = StyledText::new(piece.to_string()).with_highlights(style_runs);
        let layout = text.layout().clone();
        let drag = layout.clone();
        let right_layout = layout.clone();
        let label = div()
            .id(("reading-line", index))
            .debug_selector(move || format!("reading-line-{index}"))
            .h(height)
            .w_full()
            .flex_none()
            .line_height(height)
            .whitespace_nowrap()
            .when(row.center, |s| s.text_center())
            .when(row.passage.is_some() || !row.references.is_empty(), |s| {
                s.cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |ws, event: &MouseDownEvent, window, cx| {
                            let Some(session) = &mut ws.reading_mode else { return };
                            session.focus.focus(window, cx);
                            let Some(row) = session.content.rows.get(i) else { return };
                            let at = byte + layout.index_for_position(event.position).unwrap_or_else(|p| p);
                            if let Some((_, n)) = row.references.iter().find(|(r, _)| r.contains(&at)) {
                                session.follow(*n);
                            } else {
                                let point = Place { row: i, byte: at };
                                let (start, end) = if event.modifiers.shift
                                    && let Some((anchor, _)) = session.selection
                                {
                                    (anchor, session.content.clamp_to_scene(anchor, point))
                                } else {
                                    (point, point)
                                };
                                session.selection = Some((start, end));
                            }
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |ws, event: &MouseDownEvent, window, cx| {
                            let Some(session) = &mut ws.reading_mode else { return };
                            session.focus.focus(window, cx);
                            let at = byte + right_layout.index_for_position(event.position).unwrap_or_else(|p| p);
                            let click = Place { row: i, byte: at };
                            let inside_selection = session.range().is_some_and(|r| r.contains(&click));
                            if !inside_selection {
                                session.selection = Some((click, click));
                            }
                            ws.show_reading_context_menu(event.position, window, cx);
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |ws, event: &MouseMoveEvent, _, cx| {
                        if event.pressed_button == Some(MouseButton::Left)
                            && let Some(session) = &mut ws.reading_mode
                            && let Some((anchor, end)) = &mut session.selection
                        {
                            let at = byte + drag.index_for_position(event.position).unwrap_or_else(|p| p);
                            *end = session.content.clamp_to_scene(*anchor, Place { row: i, byte: at });
                            cx.notify();
                        }
                    }))
            })
            .child(text);
        Some(label.into_any_element())
    }

    fn top_bar(&self, cx: &mut Context<Workspace>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let mode = if self.settings.continuous { "Pages" } else { "Scroll" };
        let font_label = self.font_label();
        let size_label = format!("{} px", self.settings.size);
        let margins_label = self.margins_label();
        let theme_label = self.theme_label();
        h_flex()
            .flex_none()
            .h(px(36.))
            .w_full()
            .px_3()
            .gap_1()
            .bg(theme.background)
            .text_color(theme.foreground)
            .border_b_1()
            .border_color(theme.border)
            .child(bar_button("reading-jump", "Jump to…", "T · Jump to a division, chapter or scene", cx, "t"))
            .when(!self.content.notes.is_empty(), |s| {
                s.child(bar_button("reading-notes", "Notes", "N · Footnotes", cx, "n"))
            })
            .when(!self.returns.is_empty(), |s| {
                s.child(bar_button("reading-return", "Return", "Backspace · Return from footnote", cx, "backspace"))
            })
            .child(div().flex_1())
            .child(bar_button("reading-mode-scroll", mode, "S · Switch between pages and scroll", cx, "s"))
            .child(bar_button("reading-font", font_label, "F · Choose reading font", cx, "f"))
            .child(bar_button("reading-size", size_label, "Z · Choose font size (− and = adjust)", cx, "z"))
            .child(bar_button("reading-margins", margins_label, "W · Choose column width", cx, "w"))
            .child(bar_button("reading-theme", theme_label, "P · Choose reading theme", cx, "p"))
            .child(bar_button("reading-close", "Close", "Escape · Return to the editor", cx, "close"))
    }

    fn progress_bar(&self, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let progress = self.progress();
        let pct = (progress * 100.).round();
        let tip = match self.content.context_at_row(self.pages.top().row) {
            Some(ctx) => format!("{pct:.0}% · {ctx}"),
            None => format!("{pct:.0}%"),
        };
        div()
            .id("reading-progress")
            .debug_selector(|| "reading-progress".into())
            .flex_none()
            .w_full()
            .h(px(3.))
            .bg(theme.border.opacity(0.6))
            .tooltip(crate::keys::tip(tip))
            .child(
                div()
                    .h_full()
                    .w(relative(progress))
                    .bg(theme.primary.opacity(0.75)),
            )
    }

    fn bottom_bar(&self, message: Option<SharedString>, cx: &mut Context<Workspace>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let at_start = self.pages.first == 0;
        let at_end = self.pages.first + self.pages.count >= self.pages.lines.len();
        h_flex()
            .flex_none()
            .h(px(36.))
            .w_full()
            .px_3()
            .gap_1()
            .bg(theme.background)
            .text_color(theme.foreground)
            .border_t_1()
            .border_color(theme.border)
            .child(
                Button::new("reading-prev")
                    .small()
                    .ghost()
                    .disabled(at_start)
                    .label("‹")
                    .tooltip("Page Up · Previous page")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.reading_action("pageup", window, cx);
                    })),
            )
            .child(
                Button::new("reading-next")
                    .small()
                    .ghost()
                    .disabled(at_end)
                    .label("›")
                    .tooltip("Space · Next page")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.reading_action("pagedown", window, cx);
                    })),
            )
            .when_some(message, |bar, text| {
                bar.child(div().text_sm().min_w_0().truncate().child(text))
            })
    }
}

impl Workspace {
    pub(in crate::workspace) fn render_reading_mode(
        &mut self,
        pane_width: Pixels,
        pane_height: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(session) = &mut self.reading_mode else {
            return div().id("reading-closed");
        };
        session.layout(pane_width, pane_height, window);
        let colors = ReadingColors::resolve(session.settings.theme.as_deref(), cx);
        let pages = &session.pages;
        let end = pages.first + pages.count + usize::from(pages.offset > px(0.));
        let lines = (pages.first..end)
            .filter_map(|i| session.line(i, colors, cx))
            .collect::<Vec<_>>();
        let content = v_flex()
            .w(pages.width)
            .h(pages.height * f32::lossy_from(pages.count))
            .overflow_hidden()
            .font_family(pages.font.clone())
            .text_size(px(f32::from(session.settings.size)))
            .child(v_flex().mt(-pages.offset).flex_none().children(lines));
        let top = session.top_bar(cx);
        let progress = session.progress_bar(cx);
        let bottom = session.bottom_bar(self.notice.clone().or_else(|| self.info.as_ref().map(|(text, _)| text.clone())), cx);
        let focus = session.focus.clone();
        v_flex()
            .id("reading-mode")
            .debug_selector(|| "reading-mode".into())
            .track_focus(&focus)
            .size_full()
            .overflow_hidden()
            .bg(colors.surface)
            .text_color(colors.ink)
            .on_key_down(cx.listener(Self::reading_key))
            .on_action(cx.listener(|ws, _: &component::input::Copy, _, cx| ws.copy_reading_selection(cx)))
            .on_scroll(cx.listener(|ws, event: &ScrollEvent, window, cx| {
                if let Some(session) = &mut ws.reading_mode {
                    let delta = event.delta.pixel_delta(window.line_height()).y;
                    if delta != px(0.) {
                        session.scroll(-delta);
                        cx.notify();
                    }
                }
            }))
            .child(top)
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .py_3()
                    .child(content),
            )
            .child(progress)
            .child(bottom)
    }
}
