//! The knowledge matrix's header, with its scrubber: the view dropdown, the
//! order, the step arrows, the current scene or event, and a tick per step.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::knowledge::Order;

use super::model::{self, StepKind};
use super::view_state::order_key;
use super::{Colors, KnowledgeView, StepBack, StepForward, StoryEvent, SwitchOrder};
use crate::binder::StoryView;
use crate::story::toolbar::{Controls, header};
use crate::view_switcher::view_title;

impl KnowledgeView {
    pub(super) fn render_scrubber(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let steps = &self.matrix.order(self.order).steps;
        let info = steps.get(self.step);
        let order_tab = |order: Order, label: &'static str, cx: &mut Context<Self>| {
            let active = self.order == order;
            div()
                .id(order_key(order))
                .debug_selector(move || format!("knowledge-order-{}", order_key(order)))
                .px_2()
                .py_0p5()
                .rounded_sm()
                .text_xs()
                .cursor_pointer()
                .when(active, |this| this.bg(c.selected).text_color(c.fg).font_semibold())
                .when(!active, |this| this.text_color(c.muted).hover(|s| s.text_color(c.fg)))
                .child(label)
                .tooltip(crate::keys::tip(crate::keys::tooltip(
                    match order {
                        Order::Reading => "Step through the story in the order the reader meets it",
                        Order::Story => "Step through the story in the order things happen",
                    },
                    &SwitchOrder,
                    cx,
                )))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if this.order != order {
                        this.switch_order(cx);
                    }
                    this.focus(window, cx);
                }))
        };
        let arrow = |id: &'static str, icon: IconName, enabled: bool, forward: bool, cx: &mut Context<Self>| {
            div()
                .id(id)
                .p_0p5()
                .rounded_sm()
                .text_color(if enabled { c.fg } else { c.muted.opacity(0.5) })
                .when(enabled, |this| this.cursor_pointer().hover(|s| s.bg(c.hover)))
                .child(Icon::new(icon).small())
                .tooltip(crate::keys::tip(match (forward, enabled) {
                    (true, true) => crate::keys::tooltip("Step forward", &StepForward, cx),
                    (false, true) => crate::keys::tooltip("Step back", &StepBack, cx),
                    (true, false) => "This is the end of the story".into(),
                    (false, false) => "This is the start of the story".into(),
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let step = if forward { this.step + 1 } else { this.step.saturating_sub(1) };
                    this.set_step(step, cx);
                    this.focus(window, cx);
                }))
        };
        let last = steps.len().saturating_sub(1);
        let kind = info.map(|i| match i.kind {
            StepKind::Start => "START",
            StepKind::Scene => "SCENE",
            StepKind::Event => "EVENT",
            StepKind::Date => "DATE",
        });
        let title = info.map(|i| match i.kind {
            StepKind::Start => match self.order {
                Order::Reading => "Before the first scene".to_owned(),
                Order::Story => "Before the first dated scene or event".to_owned(),
            },
            StepKind::Scene | StepKind::Event | StepKind::Date => i.title.clone(),
        });
        let mut details: Vec<String> = Vec::new();
        if let Some(info) = info {
            if let Some(place) = &info.place {
                details.push(place.clone());
            }
            match &info.date {
                Some(date) => details.push(date.clone()),
                None if info.kind == StepKind::Scene => details.push("undated".into()),
                None => {}
            }
        }
        let selected_fact_id = self.selected_fact().map(|f| f.id.clone());
        let current_anchor = self.current_step().map(model::anchor_of);
        let line = header(cx)
            .gap_2()
            .border_b_0()
            .child(view_title(StoryView::Knowledge))
            .child(
                Button::new("knowledge-select-fact")
                    .debug_selector(|| "knowledge-select-fact".into())
                    .outline()
                    .xsmall()
                    .icon(IconName::Eye)
                    .label("Select fact…")
                    .tooltip("Select an existing fact, field or event from Codex entries")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(StoryEvent::PromoteFieldFact))),
            )
            .child(
                Button::new("knowledge-add-character")
                    .debug_selector(|| "knowledge-add-character".into())
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .label("Add character…")
                    .disabled(selected_fact_id.is_none())
                    .tooltip("Add a character and set their knowledge of the selected fact")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        if let Some(fact) = selected_fact_id.clone() {
                            cx.emit(StoryEvent::AddCharacterKnowledge { fact, anchor: current_anchor.clone() });
                        }
                    })),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_0p5()
                    .p_0p5()
                    .rounded_md()
                    .border_1()
                    .border_color(c.border)
                    .child(order_tab(Order::Reading, "Reading order", cx))
                    .child(order_tab(Order::Story, "Story order", cx)),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_0p5()
                    .child(arrow("knowledge-step-back", IconName::ChevronLeft, self.step > 0, false, cx))
                    .child(arrow("knowledge-step-forward", IconName::ChevronRight, self.step < last, true, cx)),
            )
            .child(div().flex_none().text_xs().text_color(c.muted).child(format!("{} / {}", self.step, last)))
            .child(Controls::default().label(
                div()
                    .flex_none()
                    .px_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(c.border)
                    .text_size(px(10.))
                    .text_color(c.muted)
                    .child(kind.unwrap_or_default())
            ).step(title.unwrap_or_default(), details.join(" · "), c.muted));
        // One tick per step, the current one raised; scenes are full
        // height and events short, so the two read apart without color.
        let ticks = steps.iter().enumerate().map(|(i, s)| {
            let current = i == self.step;
            let passed = i <= self.step;
            let height = match s.kind {
                StepKind::Event | StepKind::Date => 6.,
                StepKind::Start | StepKind::Scene => 10.,
            };
            div()
                .id(("knowledge-tick", i))
                .flex_1()
                .max_w(px(48.))
                .h(px(16.))
                .flex()
                .items_end()
                .justify_center()
                .cursor_pointer()
                .child(div().w_full().mx(px(1.)).h(px(if current { 16. } else { height })).rounded_sm().bg(
                    if current {
                        c.selected_border
                    } else if passed {
                        c.muted.opacity(0.55)
                    } else {
                        c.muted.opacity(0.2)
                    },
                ))
                .tooltip({
                    let text = match s.kind {
                        StepKind::Start => "Start".to_owned(),
                        StepKind::Scene => format!("Scene: {}", s.title),
                        StepKind::Event => format!("Event: {}", s.title),
                        StepKind::Date => format!("Date: {}", s.title),
                    };
                    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.set_step(i, cx);
                    this.focus(window, cx);
                }))
        });
        v_flex()
            .flex_none()
            .border_b_1()
            .border_color(c.border)
            .child(line)
            .when(!self.matrix.facts.is_empty(), |this| {
                this.child(h_flex().px_3().pb_1p5().items_end().children(ticks.collect::<Vec<_>>()))
            })
            .into_any_element()
    }
}
