//! Group rollup rows in the knowledge matrix: collapsible group headers and
//! color-coded [`GroupKnowledgeSummary`] cells.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;
use longhand_core::story::fact_groups::GroupKnowledgeStatus;

use super::{COL_W, Colors, KnowledgeView, ROW_H, Selection};
use crate::story::colors::group_status_color;

impl KnowledgeView {
    /// A Fact Group rollup cell for column `col` at `(x, y)`.
    #[expect(clippy::too_many_arguments, reason = "a render helper: coordinates, colors and GPUI context")]
    pub(super) fn render_group_cell(
        &self,
        row: usize,
        group_ix: usize,
        col: usize,
        x: f32,
        y: f32,
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let group = self.matrix.groups.get(group_ix)?;
        let character = self.matrix.characters.get(col)?;
        let summary = self.matrix.group_summary(self.order, group_ix, col, self.step);
        let color = group_status_color(summary.status, cx);
        let unaware = summary.status == GroupKnowledgeStatus::Unaware;
        let selected = self.selection.row == row && self.selection.col == Some(col);
        let tip = format!(
            "{} · {}: {} ({})",
            character.name,
            group.name,
            summary.status.label(),
            summary.detail()
        );
        let cols = self.matrix.characters.len();
        let element = div()
            .id(("knowledge-group-cell", row * cols + col))
            .debug_selector(move || format!("knowledge-group-cell-{row}-{col}"))
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(COL_W))
            .h(px(ROW_H))
            .border_r_1()
            .border_b_1()
            .border_color(c.grid)
            .bg(if unaware { c.head.opacity(0.55) } else { color.opacity(0.16) })
            .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
            .when(selected, |this| this.bg(c.selected))
            .child(
                h_flex()
                    .size_full()
                    .justify_center()
                    .gap_1()
                    .text_color(color)
                    .when(unaware, |this| this.opacity(0.45))
                    .child(div().text_sm().child(summary.status.icon()))
                    .when(!unaware, |this| {
                        this.child(div().text_xs().font_medium().truncate().child(summary.status.short_label()))
                    }),
            )
            .when(selected, |this| {
                this.child(div().absolute().inset_0().border_2().border_color(if focused {
                    c.selected_border
                } else {
                    c.muted
                }))
            })
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.focus(window, cx);
                this.select(Selection { row, col: Some(col) }, cx);
                if event.click_count() >= 2 {
                    this.toggle_group(group_ix, cx);
                }
            }))
            .into_any_element();
        Some(element)
    }

    /// A Fact Group's collapsible header row on the left strip.
    pub(super) fn render_group_header(
        &self,
        row: usize,
        group_ix: usize,
        oy: f32,
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let group = self.matrix.groups.get(group_ix)?;
        let collapsed = self.collapsed_groups.contains(&group.id);
        let selected = self.selection.row == row && self.selection.col.is_none();
        let chevron = if collapsed { IconName::ChevronRight } else { IconName::ChevronDown };
        let count = group.fact_indices.len();
        let tip = format!("{} ({count} {}) — click to {}", group.name, if count == 1 { "fact" } else { "facts" }, if collapsed { "expand" } else { "collapse" });
        let header = h_flex()
            .id(("knowledge-group", row))
            .debug_selector(move || format!("knowledge-group-{row}"))
            .absolute()
            .left_0()
            .right_0()
            .top(px(f32::lossy_from(row) * ROW_H - oy))
            .h(px(ROW_H))
            .pl_2()
            .pr_2()
            .gap_1p5()
            .border_b_1()
            .border_color(c.grid)
            .bg(if selected { c.selected } else { c.head.opacity(0.65) })
            .when(selected, |this| {
                this.border_2().border_color(if focused { c.selected_border } else { c.muted })
            })
            .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
            .cursor_pointer()
            .child(Icon::new(chevron).xsmall().text_color(c.muted))
            .child(div().flex_1().min_w_0().truncate().text_xs().font_semibold().child(group.name.clone()))
            .child(div().flex_none().text_xs().text_color(c.muted).child(count.to_string()))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus(window, cx);
                this.select(Selection { row, col: None }, cx);
                this.toggle_group(group_ix, cx);
            }))
            .into_any_element();
        Some(header)
    }
}
