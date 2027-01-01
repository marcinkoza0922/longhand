//! The overview ruler shares the editor scrollbar's viewport and scale.
//! Each tick owns the same area for hovering, previewing and jumping.

use std::ops::Range;
use std::rc::Rc;

use gpui_base::input::{EditorScrollbarContext, EditorScrollbarRenderer};
use gpui_base::{Scrollbar, ScrollbarHandle as _, ScrollbarMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;

use super::{Hover, MarkKind, ProseEditor, hover_listener, leading_mark};

/// Build alongside the thumb in prepaint, when this frame's wrapping, row
/// heights and viewport are available. The scrollbar owns all unmarked space.
pub(in crate::editor) fn scrollbar(editor: WeakEntity<ProseEditor>) -> EditorScrollbarRenderer {
    Rc::new(move |track, window, cx| {
        let bar = Scrollbar::vertical(&track)
            .mode(ScrollbarMode::Scrolling)
            .placement(track.placement());
        let Some(handle) = editor.upgrade() else {
            return bar.into_any_element();
        };
        let prose_editor = handle.read(cx);
        if prose_editor.marks.ordered.is_empty() {
            return bar.into_any_element();
        }
        let ruler = prose_editor.ruler(&editor, &track, window, cx);
        div().relative().size_full().child(bar).child(ruler).into_any_element()
    })
}

struct Tick {
    top: Pixels,
    group: Range<usize>,
}

impl ProseEditor {
    fn ruler(&self, editor: &WeakEntity<Self>, track: &EditorScrollbarContext, window: &Window, cx: &App) -> Div {
        let state = self.state.read(cx);
        let height = track.viewport_bounds().size.height;
        // The editor uses equal top and bottom padding.
        let padding = f64::from(f32::from(height - track.scroll_viewport_size().height)) / 2.;
        let line = f64::from(f32::from(state.line_height().unwrap_or_default()));
        let map = state.display_map();
        let hit = (window.rem_size() * 0.75).min(height);
        let mut ticks: Vec<Tick> = Vec::new();
        for (ix, mark) in self.marks.ordered.iter().enumerate() {
            let row = map.offset_to_display_row(mark.range.start, false);
            let middle = map.display_row_top(row) + f64::from(map.display_row_height(row)) / 2.;
            let fraction = (padding + middle * line) / track.content_height_f64().max(1.);
            let top = (height * f32::lossy_from(fraction) - hit.half()).clamp(px(0.), height - hit);
            // Compare with the first mark in a group so a dense run can't
            // turn into one long, unreachable stretch of the document.
            match ticks.last_mut().filter(|tick| top < tick.top + hit) {
                Some(tick) => tick.group.end = ix + 1,
                None => ticks.push(Tick { top, group: ix..ix + 1 }),
            }
        }

        // Centre the hairline on the scrollbar. The marks extend to its
        // left for annotations and issues, and its right for language.
        let width = Scrollbar::width();
        div()
            .debug_selector(|| "mark-ruler".into())
            .absolute()
            .right_0()
            .top_0()
            .bottom_0()
            .w(width)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(width.half())
                    .w_px()
                    .bg(crate::theme::document::theme(cx).foreground.opacity(0.18)),
            )
            .children(
                ticks
                    .into_iter()
                    .enumerate()
                    .map(|(ix, tick)| self.ruler_tick(editor.clone(), tick, hit, ix, cx)),
            )
    }

    fn ruler_tick(
        &self,
        editor: WeakEntity<Self>,
        tick: Tick,
        hit: Pixels,
        ix: usize,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let group = tick.group;
        let marks = self
            .marks
            .ordered
            .get(group.clone())
            .expect("tick was grouped from these marks");
        let (ix_in_group, primary) = marks
            .iter()
            .enumerate()
            .rev()
            .max_by_key(|(_, mark)| mark.kind.importance())
            .expect("each tick represents at least one mark");
        let offset = primary.range.start;
        let active = self.marks.hovered.as_ref().is_some_and(|h| h.overlaps(&group));
        let theme = crate::theme::document::theme(cx);
        let preview = editor.clone();
        let hovered = Hover::Ruler {
            primary: group.start + ix_in_group,
            group,
        };
        let target = hovered.clone();
        div()
            .id(("ruler-tick", offset))
            .debug_selector(move || format!("ruler-tick-{ix}"))
            .absolute()
            .left_0()
            .right_0()
            .top(tick.top)
            .h(hit)
            .flex()
            .items_center()
            .when(active, |s| s.bg(theme.foreground.opacity(0.14)).rounded_sm())
            .children([false, true].map(|right| {
                let mark = leading_mark(
                    marks
                        .iter()
                        .filter(|m| matches!(m.kind, MarkKind::Spelling | MarkKind::Grammar) == right),
                );
                div()
                    .flex_1()
                    .h_0p5()
                    .when_some(mark, |s, m| s.bg(m.kind.color(theme)).when(active, |s| s.h_1()))
            }))
            .on_hover(hover_listener(editor.clone(), hovered))
            .tooltip(move |window, cx| target.tooltip(&preview, window, cx))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.prevent_default();
                // The editor can disappear with its pane.
                editor.update(cx, |prose_editor, cx| prose_editor.go_to_mark(offset, window, cx)).ok();
            })
    }
}
