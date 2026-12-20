//! Inspect the compiled pages of a PDF. The old images can outlive
//! their proof for comparison, but can never supply bytes to Export.
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;
use longhand_pdf::{PageInfo, Preview};
use std::sync::Arc;

use super::ExportDialog;

#[derive(Default)]
pub(super) struct PageView {
    pub(super) index: usize,
    spread: bool,
    print_size: bool,
    images: Vec<Sheet>,
    task: Option<Task<()>>,
}

struct Sheet {
    image: Arc<Image>,
    label: String,
    width: f32,
    height: f32,
}

impl Sheet {
    fn new(pdf: &Preview, index: usize) -> Option<Self> {
        let page = pdf.pages.get(index)?;
        let svg = pdf.page(index)?;
        Some(Self {
            image: Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes())),
            label: label(index, page),
            width: f32::lossy_from(page.width_pt * 96. / 72.),
            height: f32::lossy_from(page.height_pt * 96. / 72.),
        })
    }

    fn draw(&self, print: bool, fit_height: Pixels, border: Hsla) -> Div {
        let image = img(self.image.clone())
            .object_fit(ObjectFit::Contain)
            .bg(white())
            .border_1()
            .border_color(border)
            .flex_none();
        let column = v_flex().items_center().gap_1().child(div().text_xs().child(self.label.clone()));
        if print {
            column.flex_none().w(px(self.width)).child(image.w(px(self.width)).h(px(self.height)))
        } else {
            let ratio = self.width / self.height;
            column.flex_1().min_w_0().child(image.w_full().max_w(fit_height * ratio).aspect_ratio(ratio))
        }
    }
}

fn label(index: usize, page: &PageInfo) -> String {
    let number = index + 1;
    if page.blank {
        return format!("{number} · Blank page");
    }
    let header = if page.header { "Head" } else { "No head" };
    let folio = page.folio.map(|n| format!("Folio {n}")).unwrap_or_else(|| "No folio".into());
    format!("{number} · {header} · {folio}")
}

/// Index zero is a right-hand page on its own.
fn range(index: usize, count: usize, spread: bool) -> std::ops::Range<usize> {
    if !spread || index == 0 {
        return index..(index + 1).min(count);
    }
    let left = (index - 1) / 2 * 2 + 1;
    left..(left + 2).min(count)
}

impl PageView {
    pub(super) fn cancel(&mut self) {
        self.task = None;
    }

    pub(super) fn pending(&self) -> bool {
        self.task.is_some() || self.images.is_empty()
    }
}

impl ExportDialog {
    pub(super) fn set_page(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(pdf) = self.pdf().cloned() else { return };
        let view = &mut self.page_view;
        view.index = index.min(pdf.count().saturating_sub(1));
        let visible = range(view.index, pdf.count(), view.spread);
        // SVG conversion also runs off the UI thread. Replacing this task
        // cancels its delivery if another jump or layout supersedes it.
        view.task = Some(cx.spawn(async move |this, cx| {
            let images =
                cx.background_spawn(async move { visible.filter_map(|i| Sheet::new(&pdf, i)).collect() }).await;
            // The writer may have closed Export.
            this.update(cx, |d, cx| {
                d.page_view.images = images;
                d.page_view.task = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn navigation(&self, pdf: &Preview, cx: &mut Context<Self>) -> Div {
        let view = &self.page_view;
        let count = pdf.count();
        let visible = range(view.index, count, view.spread);
        let last = count.saturating_sub(1);
        let button = |label: &'static str, index: usize| {
            Button::new(label)
                .small()
                .compact()
                .ghost()
                .label(label)
                .disabled(visible.contains(&index))
                .on_click(cx.listener(move |d, _, _, cx| d.set_page(index, cx)))
        };
        let page = if visible.len() == 2 {
            format!("{}–{} of {count}", visible.start + 1, visible.end)
        } else {
            format!("{} of {count}", visible.start + 1)
        };
        let movement = h_flex()
            .gap_1()
            .justify_between()
            .child(button("First", 0))
            .child(button("‹", visible.start.saturating_sub(1)))
            .child(page)
            .child(button("›", visible.end.min(last)))
            .child(button("Last", last));
        let chapters: Vec<(usize, String)> = self
            .preview_state
            .proof
            .as_ref()
            .map(|p| {
                pdf.chapters
                    .iter()
                    .copied()
                    .zip(&p.sample.chapters)
                    .map(|(index, c)| (index, format!("{} · {}  —  p. {}", c.number, c.title, index + 1)))
                    .collect()
            })
            .unwrap_or_default();
        let dialog = cx.entity().downgrade();
        let current_pages = visible.clone();
        let modes = h_flex()
            .gap_1()
            .flex_wrap()
            .child(
                Button::new("jump-pdf")
                    .compact()
                    .small()
                    .dropdown_caret(true)
                    .label("Chapters")
                    .disabled(chapters.is_empty())
                    .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                        for (index, label) in &chapters {
                            let d = dialog.clone();
                            let index = *index;
                            menu = menu.item(
                                PopupMenuItem::new(label.clone())
                                    .checked(current_pages.contains(&index))
                                    .on_click(move |_, _, cx| {
                                        d.update(cx, |d, cx| d.set_page(index, cx)).ok();
                                    }),
                            );
                        }
                        menu
                    }),
            )
            .child(Button::new("pdf-pair").compact().small().label("Facing").selected(view.spread).on_click(
                cx.listener(|d, _, _, cx| {
                    d.page_view.spread = !d.page_view.spread;
                    d.set_page(d.page_view.index, cx);
                }),
            ))
            .child(Button::new("pdf-print").compact().small().label("Print size").selected(view.print_size).on_click(
                cx.listener(|d, _, _, cx| {
                    d.page_view.print_size = !d.page_view.print_size;
                    cx.notify();
                }),
            ));
        let mut pane = v_flex().gap_1().child(movement).child(modes);
        for face in &pdf.substitutions {
            pane = pane.child(
                div().text_color(cx.theme().warning).child(format!("Missing font “{face}” · using Libertinus Serif")),
            );
        }
        pane
    }

    pub(super) fn pages(&self, failed: bool, height: Pixels, cx: &mut Context<Self>) -> Div {
        let view = &self.page_view;
        let mut pane = v_flex().gap_2().min_w_0().flex_none();
        if let Some(pdf) = self.pdf() {
            pane = pane.child(self.navigation(pdf, cx));
        }
        if self.pdf().is_none() || view.pending() {
            let label = match (failed, view.images.is_empty()) {
                (true, false) => "Older preview · Layout failed",
                (true, true) => "Layout failed",
                (false, false) => "Older preview · Rendering changes…",
                (false, true) => "Laying out PDF pages…",
            };
            pane = pane.child(div().debug_selector(|| "pdf-status".into()).text_color(cx.theme().warning).child(label));
        }
        if !view.images.is_empty() {
            // Reserve room for the navigation, caption and gaps.
            let fit_height = (height - px(120.)).max(px(180.));
            let border = cx.theme().border;
            let sheets = h_flex()
                .items_start()
                .gap_2()
                .w_full()
                .flex_none()
                .children(view.images.iter().map(|s| s.draw(view.print_size, fit_height, border)));
            pane = pane.child(if view.print_size {
                sheets.overflow_x_scrollbar().id("pdf-sheets").into_any_element()
            } else {
                sheets.id("pdf-sheets").into_any_element()
            });
        }
        pane
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn spreads_keep_the_cover_on_the_right_and_handle_a_lone_last_page() {
        use super::range;
        assert_eq!(range(0, 6, true), 0..1);
        assert_eq!(range(1, 6, true), 1..3);
        assert_eq!(range(2, 6, true), 1..3);
        assert_eq!(range(2, 6, false), 2..3);
        assert_eq!(range(5, 6, true), 5..6);
    }
}
