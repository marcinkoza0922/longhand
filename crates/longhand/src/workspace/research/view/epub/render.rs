//! Compact reader controls and a virtualized, selectable column of prose.
use super::*;
use gpui_kit::base::SelectableText;
use gpui_kit::component::{Disableable as _, scroll::ScrollableElement as _};
use longhand_core::num::LossyFrom as _;

impl ResearchView {
    pub(in super::super) fn epub_body(&self, cx: &Context<Self>) -> Div {
        let body = v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap_2()
            .text_sm()
            .debug_selector(|| "epub-reader".into());
        let reader = match &self.epub {
            Some(Reader::Opening) => return body.child("Opening EPUB…"),
            Some(Reader::Failed(error)) => {
                return body.child(div().text_color(cx.theme().danger).child(error.clone()));
            }
            Some(Reader::Ready(reader)) => reader,
            None => return body,
        };
        let list = reader.list.clone();
        let surface = div()
            .id("epub-text")
            .debug_selector(|| "epub-text".into())
            .relative()
            .flex_1()
            .min_h_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .font_family(crate::editor::prose_font(cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, window, cx| window.focus(&view.focus, cx)),
            )
            .child(gpui_kit::list(list.clone(), cx.processor(Self::epub_row)).size_full())
            .vertical_scrollbar(&list);
        body.child(reader.toolbar(cx))
            .when(reader.searching, |el| el.child("Searching EPUB…"))
            .when(!reader.message.is_empty(), |el| {
                el.child(reader.message.clone())
            })
            .child(surface)
    }

    fn epub_row(&mut self, row: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(Reader::Ready(reader)) = &self.epub else {
            return div().into_any_element();
        };
        let Some(p) = reader
            .book
            .sections()
            .get(reader.section)
            .and_then(|s| s.paragraphs().get(row))
        else {
            return div().into_any_element();
        };
        let size = f32::from(reader.size) / 16.;
        let column = div()
            .w_full()
            .max_w(rems(size * 36.))
            .px_4()
            .pb_3()
            .when(row == 0, |d| d.pt_4());
        let outer = div().w_full().flex().justify_center();
        if let Some(picture) = p.image().and_then(|name| reader.pictures.get(name)) {
            // Size the frame with the column, so the caption stays beside
            // the picture even when a split pane makes it much smaller.
            let pixels = picture.size(0).map(|n| f32::lossy_from(n.0));
            let ratio = pixels.width / pixels.height;
            let frame = div()
                .w_full()
                .max_w(rems(28. * ratio))
                .aspect_ratio(ratio)
                .child(
                    img(picture.clone())
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                );
            return outer
                .child(column.flex().justify_center().child(frame))
                .into_any_element();
        }

        let emphasis = p.emphasis().map(|(range, bold, italic)| {
            (
                range,
                HighlightStyle {
                    font_weight: bold.then_some(FontWeight::BOLD),
                    font_style: italic.then_some(FontStyle::Italic),
                    ..Default::default()
                },
            )
        });
        let found = reader
            .found
            .as_ref()
            .filter(|(i, _)| *i == row)
            .map(|(_, range)| range.clone());
        let highlight = found.clone().map(|range| {
            (
                range,
                HighlightStyle {
                    background_color: Some(cx.theme().selection),
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
            )
        });
        let text: SharedString = p.text().to_owned().into();
        let mut selectable = SelectableText::new("prose", &text)
            .in_paint_order()
            .highlights(combine_highlights(emphasis, highlight));
        if let Some(range) = found {
            selectable = selectable.reveal_range(range);
        }
        let section = reader.section;
        outer
            .child(
                column
                    .id(SharedString::from(format!("epub-{section}-{row}")))
                    .debug_selector(move || format!("epub-{section}-{row}"))
                    .role(Role::Label)
                    .aria_value(text)
                    .cursor_text()
                    .text_size(rems(size))
                    .line_height(relative(1.6))
                    .when(p.is_heading(), |d| {
                        d.pt_2()
                            .font_semibold()
                            .text_size(rems(size * 1.35))
                            .line_height(relative(1.3))
                    })
                    .when(p.image().is_some(), |d| d.italic().text_center())
                    .child(selectable),
            )
            .into_any_element()
    }
}

impl Reading {
    fn toolbar(&self, cx: &Context<ResearchView>) -> Div {
        let count = self.book.sections().len();
        let number = format!("{} / {count}…", self.section + 1);
        let size = self.size.to_string();
        let button = |key: &'static str, label: &str, action: &'static str, disabled: bool| {
            Button::new(key)
                .debug_selector(move || format!("epub-{key}"))
                .small()
                .label(label.to_owned())
                .accessibility_label(action)
                .tooltip(action)
                .disabled(disabled)
                .on_click(cx.listener(move |view, _, window, cx| {
                    window.focus(&view.focus, cx);
                    view.epub_command(key, window, cx);
                }))
        };
        let section = self
            .book
            .sections()
            .get(self.section)
            .expect("open section");
        h_flex()
            .flex_wrap()
            .flex_shrink_0()
            .gap_2()
            .child(
                h_flex()
                    .gap_1()
                    .child(button(
                        "left",
                        "Previous",
                        "Previous section (←)",
                        self.section == 0,
                    ))
                    .child(button("g", &number, "Go to section (G)", self.searching))
                    .child(button(
                        "right",
                        "Next",
                        "Next section (→)",
                        self.section + 1 == count,
                    )),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(button("o", "Contents…", "Table of contents (O)", false))
                    .child(button("/", "Find…", "Find in EPUB (/)", self.searching)),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(button("-", "−", "Smaller text (−)", self.size == MIN_SIZE))
                    .child(button(
                        "0",
                        &size,
                        "Reset text size (0)",
                        self.size == DEFAULT_SIZE,
                    ))
                    .child(button("=", "+", "Larger text (=)", self.size == MAX_SIZE)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    .child(section.title().to_owned()),
            )
    }
}
