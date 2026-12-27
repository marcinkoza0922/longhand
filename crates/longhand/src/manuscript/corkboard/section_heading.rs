//! Corkboard lane headings for grouped rows.

use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::dragging::{DraggedCard, LaneTarget, Mark};
use super::{Corkboard, PADDING};
use crate::manuscript::cards::words;
impl Corkboard {
    pub(super) fn render_lane_heading(
        &self,
        title: &str,
        count: usize,
        word_count: usize,
        accent: Option<Hsla>,
        target: Option<LaneTarget>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let marked = target
            .as_ref()
            .is_some_and(|t| self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Lane(t.clone())));
        let count_label = if count == 1 { "1 item".to_owned() } else { format!("{count} items") };
        h_flex()
            .w_full()
            .px(px(PADDING))
            .pt_3()
            .pb_1p5()
            .gap_2()
            .items_center()
            .when(marked, |row| row.bg(theme.drop_target))
            .when_some(accent, |row, color| row.child(div().flex_none().size(px(9.)).rounded_full().bg(color)))
            .child(div().flex_none().text_sm().font_semibold().child(title.to_owned()))
            .child(div().flex_1().h(px(1.)).bg(theme.border.opacity(0.6)))
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("{count_label} · {}", words(word_count))),
            )
            .when_some(target, |row, target| {
                row.on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let drag = event.drag(cx).kind.clone();
                        this.drag_over_lane(&drag, target.clone(), cx);
                    }
                }))
            })
            .into_any_element()
    }
}
