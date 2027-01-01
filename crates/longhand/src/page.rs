//! The page (`docs/design/ui/page-and-panels.md#the-page`): what the writer
//! writes is a sheet in the page color, centred on a desk.
//!
//! The documents already lay their text out in a centred column; this draws
//! the sheet and the desk behind it. The column and the sheet have the same
//! width, so nothing is laid out again to fit.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
pub(crate) mod reflow;

/// Measure the actual pane, including when the view shares a split. Only
/// schedule a new frame when the layout needs a different width.
pub(crate) fn measure_width<T: 'static, F: FnOnce(&mut T, Pixels) + 'static>(
    previous: Pixels,
    cx: &Context<T>,
    resize: F,
) -> impl IntoElement + use<T, F> {
    measure_axis(previous, Axis::Horizontal, cx, resize)
}

pub(crate) fn measure_height<T: 'static, F: FnOnce(&mut T, Pixels) + 'static>(
    previous: Pixels,
    cx: &Context<T>,
    resize: F,
) -> impl IntoElement + use<T, F> {
    measure_axis(previous, Axis::Vertical, cx, resize)
}

fn measure_axis<T: 'static, F: FnOnce(&mut T, Pixels) + 'static>(
    previous: Pixels,
    axis: Axis,
    cx: &Context<T>,
    resize: F,
) -> impl IntoElement + use<T, F> {
    let view = cx.entity().downgrade();
    canvas(move |bounds, _, cx| {
        let extent = bounds.size.along(axis);
        if extent != previous {
            cx.defer(move |cx| {
                // The pane may have closed since layout.
                view.update(cx, |this, cx| {
                    resize(this, extent);
                    cx.notify();
                }).ok();
            });
        }
    }, |_, (), _, _| ()).absolute().size_full()
}

/// The desk that must show on each side for the sheet to have edges; in a
/// narrower pane the sheet fills it.
pub(crate) const MIN_DESK: Pixels = px(24.);

/// Where the sheet is in its pane, and whether the desk shows beside it.
fn sheet_bounds(pane: Bounds<Pixels>, width: Pixels) -> (Bounds<Pixels>, bool) {
    if pane.size.width < width + MIN_DESK * 2. {
        return (pane, false);
    }
    let left = pane.left() + ((pane.size.width - width) / 2.).floor();
    (Bounds::new(point(left, pane.top()), size(width, pane.size.height)), true)
}

/// The desk and, on it, a sheet `width` wide, filling the (relative) parent.
/// The parent's first child, so the document is drawn over it.
pub(crate) fn backdrop(width: Pixels, cx: &App) -> impl IntoElement + use<> {
    colored_backdrop(width, px(0.), cx.theme().background, cx)
}

pub(crate) fn writing_page(width: Pixels, cx: &App) -> impl IntoElement + use<> {
    writing_page_at(width, px(0.), cx)
}

pub(crate) fn writing_page_at(width: Pixels, offset: Pixels, cx: &App) -> impl IntoElement + use<> {
    colored_backdrop(width, offset, crate::theme::document::theme(cx).background, cx)
}

fn colored_backdrop(width: Pixels, offset: Pixels, page: Hsla, cx: &App) -> impl IntoElement + use<> {
    let crate::theme::PageColors { desk, border } = crate::theme::page_colors(cx);
    canvas(
        |_, _, _| {},
        move |pane, (), window, _| {
            let (mut sheet, on_desk) = sheet_bounds(pane, width);
            sheet.origin.x += offset;
            if on_desk {
                window.paint_quad(fill(pane, desk));
            }
            window.paint_quad(fill(sheet, page));
            if on_desk {
                let side = size(px(1.), sheet.size.height);
                window.paint_quad(fill(Bounds::new(sheet.origin, side), border));
                window.paint_quad(fill(Bounds::new(point(sheet.right() - px(1.), sheet.top()), side), border));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The space beside a centred column, to its left or right: a click there
/// runs `on_click`, which should move the keyboard to the document. In a
/// flex row, before and after the column.
pub(crate) fn desk_side(
    id: &'static str,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div().id(id).debug_selector(move || id.into()).flex_1().min_w_0().on_mouse_down(MouseButton::Left, move |_, window, cx| {
        on_click(window, cx);
        // Or the panes around it would take the focus.
        window.prevent_default();
        cx.stop_propagation();
    })
}

/// Sources without a viewer share a compact desk in each editor pane.
pub(crate) fn source_desk(cx: &App) -> Div {
    component::v_flex()
        .debug_selector(|| "source-desk".into())
        .size_full()
        .bg(crate::theme::page_colors(cx).desk)
        .p_3()
        .items_center()
        .justify_center()
}

/// Let the contents set the height, with room for wrapping in a narrow pane.
pub(crate) fn source_card(cx: &App) -> Div {
    component::v_flex()
        .debug_selector(|| "source-card".into())
        .w(px(600.))
        .max_w_full()
        .max_h_full()
        .min_h_0()
        .rounded_lg()
        .border_1()
        .border_color(crate::theme::page_colors(cx).border)
        .bg(cx.theme().background)
        .py_2()
        .overflow_hidden()
}

pub(crate) fn source_title(icon: assets::IconName, title: String, cx: &App) -> Div {
    use component::{Icon, StyledExt as _, h_flex};
    h_flex()
        .flex_shrink_0()
        .gap_3()
        .child(Icon::new(icon).size(px(36.)).text_color(cx.theme().primary))
        .child(div().min_w_0().text_xl().font_semibold().child(title))
}

/// Keep web and file source values aligned, including in a split pane.
pub(crate) fn source_field(label: &'static str, value: String) -> impl IntoElement {
    use gpui_kit::component::{StyledExt as _, h_flex};
    h_flex()
        .items_start()
        .gap_3()
        .flex_shrink_0()
        .text_sm()
        .child(div().w_24().flex_shrink_0().font_semibold().child(label))
        .child(div().min_w_0().flex_1().child(value))
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: GPUI's `test` attribute would come with it.
    use super::{Bounds, Pixels, point, px, sheet_bounds, size};

    fn pane(width: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(100.), px(10.)), size(px(width), px(500.)))
    }

    #[test]
    fn the_sheet_is_centred_with_desk_on_both_sides() {
        let (sheet, on_desk) = sheet_bounds(pane(1000.), px(600.));
        assert!(on_desk);
        assert_eq!(sheet, Bounds::new(point(px(300.), px(10.)), size(px(600.), px(500.))));
    }

    #[test]
    fn a_narrow_pane_is_all_sheet() {
        assert!(sheet_bounds(pane(648.), px(600.)).1, "just enough desk");
        for width in [647., 600., 300.] {
            assert_eq!(sheet_bounds(pane(width), px(600.)), (pane(width), false), "{width}");
        }
    }
}
