//! Draw only the visible lines. Hit testing uses each shaped line's
//! layout so it follows the writer's type and margin choices.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;
use std::ops::Range;

use super::{Place, Reader, Workspace, book::Row, pages::Line};

fn choice(key: &'static str, label: impl Into<SharedString>, tip: &'static str, cx: &mut Context<Workspace>) -> Button {
    Button::new(key)
        .small()
        .ghost()
        .label(label)
        .tooltip(tip)
        .on_click(cx.listener(move |this, _, window, cx| {
            this.reader_action(key, window, cx);
        }))
}

fn highlights(
    row: &Row,
    line: &Line,
    selected: Range<usize>,
    marks: &[Range<usize>],
    selection_bg: Hsla,
    mark_bg: Hsla,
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
        for span in marks.iter().chain([&selected]) {
            cuts.extend([span.start.clamp(start, end), span.end.clamp(start, end)]);
        }
        cuts.sort_unstable();
        cuts.dedup();
        for (&s, &e) in cuts.iter().zip(cuts.iter().skip(1)) {
            let mut style = *style;
            if selected.contains(&s) {
                style.background_color = Some(selection_bg);
            } else if marks.iter().any(|r| r.contains(&s)) {
                style.background_color = Some(mark_bg);
            }
            if e > s {
                result.push((s - from..e - from, style));
            }
        }
    }
    result
}

impl Reader {
    fn line(&self, index: usize, cx: &mut Context<Workspace>) -> Option<AnyElement> {
        let line = self.pages.lines.get(index)?;
        let Place { row: i, byte } = line.point;
        let row = self.content.rows.get(i)?;
        let piece = row.text.get(byte..line.end)?;
        let selected = self.range().map_or(0..0, |range| self.content.displayed(&range, i));
        let saved = row
            .passage
            .as_ref()
            .and_then(|(scene, _)| self.content.highlights.get(scene))
            .into_iter()
            .flatten()
            .filter_map(|r| {
                let span = row.shown(r.start)?..row.shown(r.end)?;
                (!span.is_empty()).then_some(span)
            })
            .collect::<Vec<_>>();
        let theme = cx.theme();
        let marks = highlights(row, line, selected, &saved, theme.selection, theme.warning.opacity(0.45));
        let text = StyledText::new(piece.to_string()).with_highlights(marks);
        let layout = text.layout().clone();
        let drag = layout.clone();
        let height = self.pages.height;
        let label = div()
            .id(("reader-line", index))
            .debug_selector(move || format!("reader-line-{index}"))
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
                        cx.listener(move |ws, event: &MouseDownEvent, _, cx| {
                            let Some(reader) = &mut ws.reader.open else { return };
                            let Some(row) = reader.content.rows.get(i) else { return };
                            let at = byte + layout.index_for_position(event.position).unwrap_or_else(|p| p);
                            if let Some((_, n)) = row.references.iter().find(|(r, _)| r.contains(&at)) {
                                reader.follow(*n);
                            } else {
                                let point = Place { row: i, byte: at };
                                let start = if event.modifiers.shift {
                                    reader.selection.map_or(point, |(p, _)| p)
                                } else {
                                    point
                                };
                                reader.selection = Some((start, point));
                                reader.controls = !reader.controls || start != point;
                            }
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |ws, event: &MouseMoveEvent, _, cx| {
                        if event.pressed_button == Some(MouseButton::Left)
                            && let Some(reader) = &mut ws.reader.open
                            && let Some((_, end)) = &mut reader.selection
                        {
                            let at = byte + drag.index_for_position(event.position).unwrap_or_else(|p| p);
                            *end = Place { row: i, byte: at };
                            reader.controls = true;
                            cx.notify();
                        }
                    }))
            })
            .child(text);
        Some(label.into_any_element())
    }

    fn controls(&self, cx: &mut Context<Workspace>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (paper, ink, border) = (theme.background, theme.foreground, theme.border);
        let progress = if self.pages.lines.is_empty() {
            0.
        } else {
            f32::lossy_from((self.pages.first + self.pages.count).min(self.pages.lines.len())) * 100.
                / f32::lossy_from(self.pages.lines.len())
        };
        let status = self.status();
        let mode = if self.settings.continuous { "Pages" } else { "Scroll" };
        let top = h_flex()
            .px_3()
            .py_1()
            .gap_1()
            .flex_wrap()
            .bg(paper)
            .text_color(ink)
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .min_w_0()
                    .max_w(px(245.))
                    .truncate()
                    .child(self.sample.book.title.clone()),
            )
            .child(div().text_xs().child(format!("{progress:.0}%")))
            .child(choice("i", status, "I · Choose which scene statuses to include", cx))
            .child(choice("t", "Contents", "T · Contents / [ and ] change chapter", cx))
            .child(choice("m", "Marks", "M · Bookmarks and highlights", cx))
            .when(!self.content.notes.is_empty(), |s| {
                s.child(choice("n", "Notes", "N · Footnotes", cx))
            })
            .when(!self.returns.is_empty(), |s| {
                s.child(choice("backspace", "Return", "Backspace · Return from a note", cx))
            })
            .child(div().flex_1())
            .child(choice("s", mode, "S · Change reading mode", cx))
            .child(choice("-", "A−", "− · Smaller type", cx))
            .child(choice("=", "A+", "= · Larger type", cx))
            .child(choice("f", "Font", "F · Serif or sans serif", cx))
            .child(choice("w", "Margins", "W · Change the margins", cx))
            .child(choice("p", "Paper", "P · Theme, cream or dark paper", cx))
            .child(choice("escape", "Close", "Escape · Return to the workspace", cx));
        v_flex()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .child(top)
            .when_some(self.message.clone(), |s, text| {
                s.child(div().bg(paper).text_color(ink).text_sm().px_4().py_1().child(text))
            })
    }
}

impl Workspace {
    pub(in crate::workspace) fn render_reader(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let Some(reader) = &mut self.reader.open else {
            return div().id("reader-closed");
        };
        if window.focused(cx).is_none() {
            reader.focus.focus(window, cx);
        }
        reader.layout(window, cx);
        let theme = cx.theme();
        let (paper, ink) = match reader.settings.paper {
            1 => (rgb(0xf8f0de).into(), rgb(0x352f24).into()),
            2 => (rgb(0x1a1c21).into(), rgb(0xe2e0dc).into()),
            _ => (theme.background, theme.foreground),
        };
        let footer = h_flex()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .justify_center()
            .px_2()
            .py_1()
            .bg(theme.background)
            .text_color(theme.foreground)
            .border_t_1()
            .border_color(theme.border)
            .gap_1()
            .flex_wrap()
            .child(choice("pageup", "‹", "Page Up · Previous page", cx))
            .child(choice("pagedown", "›", "Space · Next page", cx))
            .child(choice("b", "Bookmark", "B · Toggle a bookmark", cx))
            .child(choice("h", "Highlight", "H · Toggle a private highlight", cx))
            .child(choice("c", "Comment", "C · Add a comment to the draft", cx))
            .child(choice(
                "e",
                "Edit passage",
                "E · Edit the selection, then use Back to resume",
                cx,
            ))
            .child(choice("r", "Refresh", "R · Recompile from the draft", cx))
            .child(choice(
                "o",
                "Open EPUB externally",
                "O · External marks stay in the other app",
                cx,
            ))
            .child(choice("tab", "Hide", "Tab · Toggle controls", cx));
        let pages = &reader.pages;
        let end = pages.first + pages.count + usize::from(pages.offset > px(0.));
        let lines = (pages.first..end)
            .filter_map(|i| reader.line(i, cx))
            .collect::<Vec<_>>();
        let content = v_flex()
            .w(pages.width)
            .h(pages.height * f32::lossy_from(pages.count))
            .overflow_hidden()
            .font_family(pages.font.clone())
            .text_size(px(f32::from(reader.settings.size)))
            .child(v_flex().mt(-pages.offset).flex_none().children(lines));
        v_flex()
            .id("reader")
            .debug_selector(|| "reader".into())
            .track_focus(&reader.focus)
            .relative()
            .size_full()
            .overflow_hidden()
            .items_center()
            .justify_center()
            .bg(paper)
            .text_color(ink)
            .capture_key_down(cx.listener(Self::reader_key))
            .on_mouse_move(cx.listener(|ws, event: &MouseMoveEvent, _, cx| {
                if event.position.y < px(40.)
                    && let Some(reader) = &mut ws.reader.open
                    && !reader.controls
                {
                    reader.controls = true;
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|ws, event: &ScrollEvent, window, cx| {
                if let Some(reader) = &mut ws.reader.open {
                    let delta = event.delta.pixel_delta(window.line_height()).y;
                    if delta != px(0.) {
                        reader.scroll(-delta);
                        cx.notify();
                    }
                }
            }))
            .child(content)
            .when(reader.controls, |s| s.child(reader.controls(cx)).child(footer))
    }
}
