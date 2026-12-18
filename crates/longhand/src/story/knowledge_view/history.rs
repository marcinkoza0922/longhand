//! The selected cell's history under the knowledge matrix: a character's
//! changes for the fact, where each is placed and which is in effect; or,
//! with the fact's header selected, everyone's state at the step.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::records::{Anchor, Change};

use super::model::{Placement, StepKind};
use super::{Colors, HISTORY_H, KnowledgeView};
use crate::story::colors::{state_color, state_icon};

impl KnowledgeView {
    pub(super) fn render_history(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        if let Some(group_ix) = self.selected_group_index() {
            return self.render_group_history(group_ix, c, cx);
        }
        let (Some(fact), Some(row)) = (self.selected_fact(), self.selected_fact_index()) else {
            return div().into_any_element();
        };
        let steps = &self.matrix.order(self.order).steps;
        let step_name = |at: usize| match steps.get(at) {
            Some(s) if s.kind == StepKind::Start => "Start".to_owned(),
            _ => format!("Step {at}"),
        };
        let header = |title: AnyElement, hint: String| {
            h_flex()
                .flex_none()
                .px_3()
                .py_1()
                .gap_2()
                .border_b_1()
                .border_color(c.grid)
                .child(div().flex_1().min_w_0().child(title))
                .child(div().flex_none().text_xs().text_color(c.muted).child(hint))
        };
        let (head, rows): (AnyElement, Vec<AnyElement>) = match self.selected_character() {
            None => {
                // The fact as a whole: everyone's state here.
                let title = h_flex()
                    .gap_2()
                    .text_sm()
                    .child(div().font_semibold().truncate().child(fact.statement.clone()))
                    .child(div().flex_none().text_xs().text_color(c.muted).child(if fact.truth {
                        "true"
                    } else {
                        "not true"
                    }))
                    .into_any_element();
                let rows = self.matrix.characters.iter().enumerate()
                    .map(|(col, character)| {
                        let cell = self.matrix.cell(self.order, row, col, self.step);
                        let color = state_color(cell.state, cx);
                        h_flex()
                            .px_3()
                            .py_0p5()
                            .gap_2()
                            .text_sm()
                            .child(div().w(px(180.)).truncate().child(character.name.clone()))
                            .child(div().w(px(16.)).text_color(color).child(state_icon(cell.state)))
                            .child(div().text_color(color).child(cell.state.label()))
                            .into_any_element()
                    })
                    .collect();
                (header(title, "Enter opens the fact".into()).into_any_element(), rows)
            }
            Some(character) => {
                let title = h_flex()
                    .gap_2()
                    .text_sm()
                    .child(div().flex_none().font_semibold().child(character.name.clone()))
                    .child(div().flex_none().text_color(c.muted).child("·"))
                    .child(div().min_w_0().truncate().text_color(c.muted).child(fact.statement.clone()))
                    .into_any_element();
                let states = fact.states.iter().find(|s| s.who == character.who);
                let in_effect = self.matrix.cell(self.order, row, self.selection.col.unwrap_or(0), self.step).change;
                let rows: Vec<AnyElement> = states
                    .map(|s| s.changes.as_slice())
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .map(|(i, change)| {
                        let placement = self.matrix.placement(self.order, row, &character.who, i);
                        let current = in_effect == Some(i);
                        self.history_row(change, &placement, current, &step_name, c, cx)
                    })
                    .collect();
                let rows = if rows.is_empty() {
                    vec![
                        div()
                            .px_3()
                            .py_1()
                            .text_sm()
                            .text_color(c.muted)
                            .child(format!("{} has no changes for this fact: unaware throughout.", character.name))
                            .into_any_element(),
                    ]
                } else {
                    rows
                };
                (header(title, "Enter sets the state here".into()).into_any_element(), rows)
            }
        };
        v_flex()
            .flex_none()
            .h(px(HISTORY_H))
            .border_t_1()
            .border_color(c.border)
            .child(head)
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .id("knowledge-history")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.history_scroll)
                        .py_0p5()
                        .children(rows)
                        .vertical_scrollbar(&self.history_scroll),
                ),
            )
            .into_any_element()
    }

    fn render_group_history(&self, group_ix: usize, c: Colors, cx: &App) -> AnyElement {
        let Some(group) = self.matrix.groups.get(group_ix) else { return div().into_any_element() };
        let rows: Vec<AnyElement> = match self.selection.col {
            Some(col) => group
                .fact_indices
                .iter()
                .filter_map(|&fi| {
                    let fact = self.matrix.facts.get(fi)?;
                    let cell = self.matrix.cell(self.order, fi, col, self.step);
                    let color = state_color(cell.state, cx);
                    Some(
                        h_flex()
                            .px_3()
                            .py_0p5()
                            .gap_2()
                            .text_sm()
                            .child(div().w(px(16.)).text_color(color).child(state_icon(cell.state)))
                            .child(div().w(px(110.)).text_color(color).child(cell.state.label()))
                            .child(div().flex_1().min_w_0().truncate().child(fact.statement.clone()))
                            .into_any_element(),
                    )
                })
                .collect(),
            None => self
                .matrix
                .characters
                .iter()
                .enumerate()
                .map(|(col, character)| {
                    let summary = self.matrix.group_summary(self.order, group_ix, col, self.step);
                    let color = crate::story::colors::group_status_color(summary.status, cx);
                    h_flex()
                        .px_3()
                        .py_0p5()
                        .gap_2()
                        .text_sm()
                        .child(div().w(px(180.)).truncate().child(character.name.clone()))
                        .child(div().w(px(16.)).text_color(color).child(summary.status.icon()))
                        .child(div().w(px(90.)).text_color(color).child(summary.status.label()))
                        .child(div().text_xs().text_color(c.muted).child(summary.detail()))
                        .into_any_element()
                })
                .collect(),
        };
        let title = match self.selected_character() {
            Some(who) => format!("{} · {} ({} facts)", who.name, group.name, group.fact_indices.len()),
            None => format!("{} ({} facts)", group.name, group.fact_indices.len()),
        };
        v_flex()
            .flex_none()
            .h(px(HISTORY_H))
            .border_t_1()
            .border_color(c.border)
            .child(
                h_flex()
                    .flex_none()
                    .px_3()
                    .py_1()
                    .gap_2()
                    .border_b_1()
                    .border_color(c.grid)
                    .child(div().flex_1().min_w_0().text_sm().font_semibold().truncate().child(title))
                    .child(div().flex_none().text_xs().text_color(c.muted).child("Enter expands or collapses")),
            )
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .id("knowledge-group-history")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.history_scroll)
                        .py_0p5()
                        .children(rows)
                        .vertical_scrollbar(&self.history_scroll),
                ),
            )
            .into_any_element()
    }

    /// One change in the selected cell's history.
    fn history_row(
        &self,
        change: &Change,
        placement: &Placement,
        current: bool,
        step_name: &dyn Fn(usize) -> String,
        c: Colors,
        cx: &App,
    ) -> AnyElement {
        let color = state_color(change.state, cx);
        let mut anchor = self.matrix.anchor_label(change.anchor().as_ref());
        // In reading order, an event's change happens at the scene showing it.
        if let (Some(Anchor::Event(_)), Placement::At(at)) = (change.anchor(), placement)
            && let Some(step) = self.matrix.order(self.order).steps.get(*at)
            && step.kind == StepKind::Scene
        {
            anchor.push_str(&format!(", shown in {}", step.title));
        }
        let (when, status, status_color): (String, String, Hsla) = match placement {
            Placement::At(at) if *at > self.step => (step_name(*at), "later".into(), c.muted),
            Placement::At(at) if current => (step_name(*at), "in effect".into(), c.fg),
            Placement::At(at) => (step_name(*at), String::new(), c.muted),
            Placement::Unplaced(why) => ("—".into(), format!("not placed: {why}"), c.warning),
        };
        let later = matches!(placement, Placement::At(at) if *at > self.step);
        let mut extra: Vec<String> = Vec::new();
        if let Some(belief) = change.belief.as_deref().filter(|b| !b.is_empty()) {
            extra.push(format!("Belief: {belief}"));
        }
        if let Some(source) = change.source.as_deref().filter(|s| !s.is_empty()) {
            extra.push(format!("Source: {}", self.matrix.source_label(source)));
        }
        if let Some(note) = change.note.as_deref().filter(|n| !n.is_empty()) {
            extra.push(format!("Note: {note}"));
        }
        v_flex()
            .px_3()
            .py_0p5()
            .when(later, |this| this.opacity(0.6))
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .child(div().flex_none().w(px(60.)).text_xs().text_color(c.muted).child(when))
                    .child(div().flex_none().w(px(16.)).text_color(color).child(state_icon(change.state)))
                    .child(
                        div()
                            .flex_none()
                            .w(px(140.))
                            .text_color(color)
                            .when(current, |this| this.font_semibold())
                            .child(change.state.label()),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(anchor))
                    .when(matches!(placement, Placement::Unplaced(_)), |this| {
                        this.child(Icon::new(IconName::TriangleAlert).xsmall().text_color(c.warning))
                    })
                    .child(div().flex_none().text_xs().text_color(status_color).child(status)),
            )
            .when(!extra.is_empty(), |this| {
                this.child(div().pl(px(60. + 16. + 16.)).text_xs().text_color(c.muted).child(extra.join("  ·  ")))
            })
            .into_any_element()
    }
}
