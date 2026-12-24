//! Drawing the knowledge matrix as a whole: the scrubber, the grid, the
//! legend and the history stacked, with the view's keyboard actions; and
//! what shows when there are no facts.

use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::records::KnowledgeState;

use super::view_state::order_key;
use super::{CONTEXT, Colors, KnowledgeView};
use crate::empty_state::{Empty, Room};
use crate::story::colors::{state_color, state_icon};

impl KnowledgeView {
    /// What the icons and marks mean.
    fn render_legend(&self, c: Colors, cx: &App) -> AnyElement {
        let states = KnowledgeState::ALL.iter().map(|state| {
            let label = match state {
                KnowledgeState::BelievesFalse => "Believes otherwise (mistaken)",
                KnowledgeState::Unaware
                | KnowledgeState::Suspects
                | KnowledgeState::Knows
                | KnowledgeState::Forgot => state.label(),
            };
            h_flex()
                .gap_1()
                .child(div().text_color(state_color(*state, cx)).child(state_icon(*state)))
                .child(label)
        });
        h_flex()
            .flex_none()
            .flex_wrap()
            .px_3()
            .py_1()
            .gap_x_4()
            .border_t_1()
            .border_color(c.border)
            .text_xs()
            .text_color(c.muted)
            .children(states)
            .child(
                h_flex()
                    .gap_1()
                    .child(div().w(px(18.)).h(px(12.)).rounded_sm().border_1().border_dashed().border_color(c.irony))
                    .child("the reader knows more"),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(Icon::new(IconName::TriangleAlert).xsmall().text_color(c.warning))
                    .child(format!("a change not placed in {} order", order_key(self.order))),
            )
            .into_any_element()
    }

}

impl Render for KnowledgeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Colors::new(cx);
        let focused = self.focus.contains_focused(window, cx);
        let scrubber = self.render_scrubber(c, cx);
        let body = if self.matrix.facts.is_empty() {
            Empty::Knowledge.render(Room::View, cx)
        } else {
            self.render_grid(window, focused, c, cx)
        };
        let history = if self.matrix.facts.is_empty() { None } else { Some(self.render_history(c, cx)) };
        let keys = v_flex()
            .id("knowledge_view")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_move_up))
            .on_action(cx.listener(Self::on_move_down))
            .on_action(cx.listener(Self::on_move_left))
            .on_action(cx.listener(Self::on_move_right))
            .on_action(cx.listener(Self::on_first_fact))
            .on_action(cx.listener(Self::on_last_fact))
            .on_action(cx.listener(Self::on_activate))
            .on_action(cx.listener(Self::on_cancel))
            .on_action(cx.listener(Self::on_step_forward))
            .on_action(cx.listener(Self::on_step_back))
            .on_action(cx.listener(Self::on_first_step))
            .on_action(cx.listener(Self::on_last_step))
            .on_action(cx.listener(Self::on_switch_order))
            .on_action(cx.listener(Self::on_open_fact))
            .on_action(cx.listener(Self::on_open_character))
            .on_action(cx.listener(Self::on_set_unaware))
            .on_action(cx.listener(Self::on_set_suspects))
            .on_action(cx.listener(Self::on_set_knows))
            .on_action(cx.listener(Self::on_set_believes_false))
            .on_action(cx.listener(Self::on_set_forgot))
            .on_action(cx.listener(Self::on_remove_change))
            .flex_1()
            .min_h_0()
            .child(div().flex_1().min_h_0().child(body))
            .when(!self.matrix.facts.is_empty(), |this| this.child(self.render_legend(c, cx)))
            .children(history);
        // The keys are the matrix's, not the header's: its dropdown is typed in.
        v_flex().size_full().relative().bg(c.bg).text_color(c.fg)
            .child(crate::story::measure_width(self.width, cx, |view, width| {
                view.width = width;
                view.scroll_pending = true;
            }))
            .child(scrubber).child(keys)
    }
}
