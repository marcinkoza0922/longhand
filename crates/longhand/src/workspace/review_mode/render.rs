//! Draw Review mode inside the center pane: fixed top toolbar, reading surface
//! with visible non-selectable scene delimiters and optional editorial marks,
//! subtle progress bar, and fixed bottom action bar.

use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;
use longhand_core::annotation::HighlightColor;
use crate::editor::highlight;

use super::book::{MarkKind, Row};
use super::pages::Line;
use super::{Place, ReviewColors, ReviewSession, Workspace};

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
            this.review_action(action, window, cx);
        }))
}

fn highlights(
    row: &Row,
    line: &Line,
    selected: Range<usize>,
    saved: &[(Range<usize>, HighlightColor)],
    marks: &[(Range<usize>, MarkKind)],
    colors: &ReviewColors,
    theme: &Theme,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let from = line.point.byte;
    let mut result = Vec::new();
    for (range, style) in &row.styles {
        let start = range.start.max(from);
        let end = range.end.min(line.end);
        if start >= end {
            continue;
        }
        let mut cuts = vec![start, end];
        for span in saved.iter().map(|(r, _)| r).chain(marks.iter().map(|(r, _)| r)).chain([&selected]) {
            cuts.extend([span.start.clamp(start, end), span.end.clamp(start, end)]);
        }
        cuts.sort_unstable();
        cuts.dedup();
        for (&s, &e) in cuts.iter().zip(cuts.iter().skip(1)) {
            if e <= s {
                continue;
            }
            let mut style = *style;
            if let Some((_, color)) = saved.iter().rev().find(|(r, _)| r.contains(&s)) {
                let ink = highlight::ink(*color, theme);
                style.background_color = Some(if selected.contains(&s) {
                    colors.selection.blend(ink.opacity(0.55))
                } else {
                    ink.opacity(0.32)
                });
            } else if selected.contains(&s) {
                style.background_color = Some(colors.selection);
            } else if let Some((_, kind)) = marks.iter().find(|(r, _)| r.contains(&s)) {
                let (bg, underline) = match kind {
                    MarkKind::Comment => (theme.info.opacity(0.18), None),
                    MarkKind::Suggestion => (theme.success.opacity(0.18), Some(theme.success)),
                    MarkKind::Finding => (theme.danger.opacity(0.16), Some(theme.danger)),
                    MarkKind::Todo => (theme.warning.opacity(0.28), None),
                    MarkKind::Provisional => (theme.cyan.opacity(0.24), None),
                    MarkKind::Revision => (theme.accent.opacity(0.22), Some(theme.accent)),
                };
                style.background_color = Some(bg);
                if let Some(color) = underline {
                    style.underline = Some(UnderlineStyle {
                        thickness: px(1.5),
                        color: Some(color),
                        wavy: false,
                    });
                }
            }
            result.push((s - from..e - from, style));
        }
    }
    result
}

impl ReviewSession {
    fn line(
        &self,
        index: usize,
        mut colors: ReviewColors,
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
        if let Some((scene_id, title)) = &row.delimiter {
            let scene_for_click = scene_id.clone();
            let label = if title.is_empty() {
                "Untitled scene".to_owned()
            } else {
                title.clone()
            };
            return Some(
                h_flex()
                    .id(("review-delimiter", index))
                    .debug_selector(move || format!("review-delimiter-{index}"))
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
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |ws, _, _, cx| {
                            ws.inspector_dirty = true;
                            ws.inspector.update(cx, |ins, cx| ins.show_review_tab(cx));
                            if let Some(s) = &mut ws.review_mode.open {
                                s.pending = s.content.scene_start_row(&scene_for_click).map(|r| Place { row: r, byte: 0 });
                            }
                            cx.notify();
                        }),
                    )
                    .into_any_element(),
            );
        }

        let piece = row.text.get(byte..line.end)?;
        let selected = self.range().map_or(0..0, |range| self.content.displayed(&range, i));
        let saved = row
            .passage
            .as_ref()
            .filter(|_| !cx.global::<crate::editor::MarkSettings>().hide_highlights)
            .and_then(|(scene, _)| self.content.highlights.get(scene))
            .into_iter()
            .flatten()
            .filter_map(|(r, color)| {
                let span = row.shown(r.start)?..row.shown(r.end)?;
                (!span.is_empty()).then_some((span, *color))
            })
            .collect::<Vec<_>>();
        let mark_spans = if self.settings.show_marks {
            row.passage
                .as_ref()
                .and_then(|(scene, _)| self.content.marks.get(scene))
                .into_iter()
                .flatten()
                .filter_map(|m| {
                    let span = row.shown(m.range.start)?..row.shown(m.range.end)?;
                    (!span.is_empty()).then_some((span, m.kind))
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let theme = cx.theme();
        if self.painting { colors.selection = highlight::ink(highlight::pen(cx), theme).opacity(0.42); }
        let style_runs = highlights(row, line, selected, &saved, &mark_spans, &colors, theme);
        let text = StyledText::new(piece.to_string()).with_highlights(style_runs);
        let layout = text.layout().clone();
        let drag = layout.clone();
        let right_layout = layout.clone();
        let has_marks_on_row = !mark_spans.is_empty();
        let row_scene = row.passage.as_ref().map(|(id, _)| id.clone());
        let label = div()
            .id(("review-line", index))
            .debug_selector(move || format!("review-line-{index}"))
            .h(height)
            .w_full()
            .flex_none()
            .line_height(height)
            .whitespace_nowrap()
            .when(row.center, |s| s.text_center())
            .when_some(row.section.clone(), |s, section| {
                s.cursor_pointer()
                    .hover(|s| s.underline())
                    .tooltip(crate::keys::tip("Open this section in Continuous draft"))
                    .on_click(cx.listener(move |ws, _, window, cx| ws.edit_passage(Some(section.clone()), window, cx)))
            })
            .when(row.passage.is_some() || !row.references.is_empty(), |s| {
                s.cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |ws, event: &MouseDownEvent, window, cx| {
                            let Some(session) = &mut ws.review_mode.open else { return };
                            session.focus.focus(window, cx);
                            let Some(row) = session.content.rows.get(i) else { return };
                            let at = byte + layout.index_for_position(event.position).unwrap_or_else(|p| p);
                            session.painting = session.highlighter && row.passage.is_some() && !event.modifiers.modified();
                            if !session.painting && let Some((_, n)) = row.references.iter().find(|(r, _)| r.contains(&at)) {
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
                                ws.inspector_dirty = true;
                                if !session.painting && start == end && has_marks_on_row && session.settings.show_marks {
                                    let on_mark = row_scene.as_ref().and_then(|s| session.content.marks.get(s)).is_some_and(|list| {
                                        list.iter().any(|m| {
                                            row.shown(m.range.start)
                                                .zip(row.shown(m.range.end))
                                                .is_some_and(|(a, b)| (a..b).contains(&at))
                                        })
                                    });
                                    if on_mark {
                                        ws.inspector.update(cx, |ins, cx| ins.show_review_tab(cx));
                                    }
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |ws, event: &MouseDownEvent, window, cx| {
                            let Some(session) = &mut ws.review_mode.open else { return };
                            session.focus.focus(window, cx);
                            let at = byte + right_layout.index_for_position(event.position).unwrap_or_else(|p| p);
                            let click = Place { row: i, byte: at };
                            let inside_selection = session.range().is_some_and(|r| r.contains(&click));
                            if !inside_selection {
                                session.selection = Some((click, click));
                                ws.inspector_dirty = true;
                            }
                            ws.show_review_context_menu(event.position, window, cx);
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |ws, event: &MouseMoveEvent, _, cx| {
                        if event.pressed_button == Some(MouseButton::Left)
                            && let Some(session) = &mut ws.review_mode.open
                            && let Some((anchor, end)) = &mut session.selection
                        {
                            let at = byte + drag.index_for_position(event.position).unwrap_or_else(|p| p);
                            *end = session.content.clamp_to_scene(*anchor, Place { row: i, byte: at });
                            ws.inspector_dirty = true;
                            cx.notify();
                        }
                    }))
            })
            .child(text)
            .when(self.highlighter && row.passage.is_some(), |s| s.relative().child(highlight::marker(None)));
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
            .child(bar_button("review-jump", "Jump to…", "T · Jump to a division, chapter or scene", cx, "t"))
            .child(bar_button("review-highlights", "Highlights", "M · Private highlights", cx, "m"))
            .when(!self.content.notes.is_empty(), |s| {
                s.child(bar_button("review-notes", "Notes", "N · Footnotes", cx, "n"))
            })
            .when(!self.returns.is_empty(), |s| {
                s.child(bar_button("review-return", "Return", "Backspace · Return from footnote", cx, "backspace"))
            })
            .child(
                Button::new("review-marks")
                    .small()
                    .ghost()
                    .selected(self.settings.show_marks)
                    .label("Marks")
                    .tooltip("Show or hide open comments, suggestions, findings, TODO, provisional and revision marks")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.review_action("marks", window, cx);
                    })),
            )
            .child(div().flex_1())
            .child(bar_button("review-mode-scroll", mode, "S · Switch between pages and scroll", cx, "s"))
            .child(bar_button("review-font", font_label, "F · Choose reading font", cx, "f"))
            .child(bar_button("review-size", size_label, "Z · Choose font size (− and = adjust)", cx, "z"))
            .child(bar_button("review-margins", margins_label, "W · Choose column width", cx, "w"))
            .child(bar_button("review-theme", theme_label, "P · Choose reading theme", cx, "p"))
            .child(bar_button("review-close", "Close", "Escape · Return to the editor", cx, "close"))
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
            .id("review-progress")
            .debug_selector(|| "review-progress".into())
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

    fn bottom_bar(&self, cx: &mut Context<Workspace>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let has_selection = self.range().is_some();
        let at_start = self.pages.first == 0;
        let at_end = self.pages.first + self.pages.count >= self.pages.lines.len();
        let select_tip = "Select a passage first";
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
                Button::new("review-prev")
                    .small()
                    .ghost()
                    .disabled(at_start)
                    .label("‹")
                    .tooltip("Page Up · Previous page")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.review_action("pageup", window, cx);
                    })),
            )
            .child(
                Button::new("review-next")
                    .small()
                    .ghost()
                    .disabled(at_end)
                    .label("›")
                    .tooltip("Space · Next page")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.review_action("pagedown", window, cx);
                    })),
            )
            .child(div().flex_1())
            .child(highlight::controls(self.focus.clone(), true, self.highlighter, None, self.selected_highlight(), cx))
            .child(
                Button::new("review-comment")
                    .small()
                    .ghost()
                    .disabled(!has_selection)
                    .label("Comment")
                    .tooltip(if has_selection { "C · Add a comment to the draft" } else { select_tip })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.review_action("c", window, cx);
                    })),
            )
            .child(
                Button::new("review-suggest")
                    .small()
                    .ghost()
                    .disabled(!has_selection)
                    .label("Suggest")
                    .tooltip(if has_selection { "G · Suggest a replacement" } else { select_tip })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.review_action("g", window, cx);
                    })),
            )
            .child(
                Button::new("review-finding")
                    .small()
                    .ghost()
                    .disabled(!has_selection)
                    .label("Finding")
                    .tooltip(if has_selection { "D · New finding from selection" } else { select_tip })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.review_action("d", window, cx);
                    })),
            )
            .child(bar_button(
                "review-edit",
                "Edit passage",
                "E · Edit this passage in the scene editor",
                cx,
                "e",
            ))
    }
}

impl Workspace {
    pub(in crate::workspace) fn render_review_mode(
        &mut self,
        pane_width: Pixels,
        pane_height: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(session) = &mut self.review_mode.open else {
            return div().id("review-closed");
        };
        session.layout(pane_width, pane_height, window);
        let colors = ReviewColors::resolve(session.settings.theme.as_deref(), cx);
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
        let bottom = session.bottom_bar(cx);
        let focus = session.focus.clone();
        let root = v_flex()
            .id("review-mode")
            .debug_selector(|| "review-mode".into())
            .track_focus(&focus)
            .size_full()
            .overflow_hidden()
            .bg(colors.surface)
            .text_color(colors.ink)
            .on_key_down(cx.listener(Self::review_key))
            .when(session.highlighter, |root| root.capture_any_mouse_down(cx.listener(Self::cancel_review_stroke)))
            .on_scroll(cx.listener(|ws, event: &ScrollEvent, window, cx| {
                if let Some(session) = &mut ws.review_mode.open {
                    let delta = event.delta.pixel_delta(window.line_height()).y;
                    if delta != px(0.) {
                        session.scroll(-delta);
                        ws.inspector_dirty = true;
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
            .child(bottom);
        Self::review_context_menu_actions(root, cx)
    }
}
