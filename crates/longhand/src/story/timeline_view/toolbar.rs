//! The timeline's header: `+ New`, the order and lanes as chips, and how
//! many events and scenes there are.

use gpui_kit::component::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::model::{Lanes, Order};
use super::{Colors, CycleLanes, CycleOrder, TimelineView};
use crate::binder::StoryView;
use crate::story::toolbar::{ChipColors, Controls, chip, header, new_button};

impl TimelineView {
    pub(super) fn render_toolbar(&self, c: Colors, _window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let entries = &self.data.entries;
        let events = entries.iter().filter(|e| !e.is_document()).count();
        let scenes = entries.len() - events;
        let undated = entries.iter().filter(|e| e.span.is_none() && e.unresolved.is_none()).count();
        let unresolved = entries.iter().filter(|e| e.unresolved.is_some()).count();
        let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut summary = vec![plural(events, "event", "events"), plural(scenes, "scene", "scenes")];
        if undated > 0 {
            summary.push(format!("{undated} undated"));
        }
        let order = self.order;
        let lanes = self.lanes;
        let chips = ChipColors::of(cx);
        let order_chips: Vec<AnyElement> = (Order::ALL.into_iter().enumerate())
            .map(|(i, o)| {
                chip(("timeline-order", i), o.label(), o == order, true, chips)
                    .debug_selector(move || format!("timeline-order-{}", o.key()))
                    .tooltip(crate::keys::tip(crate::keys::tooltip(o.tooltip(), &CycleOrder, cx)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.choose_order(o, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let lane_chips: Vec<AnyElement> = (Lanes::ALL.into_iter().enumerate())
            .map(|(i, l)| {
                chip(("timeline-lanes", i), l.label(), l == lanes, order != Order::Both, chips)
                    .debug_selector(move || format!("timeline-lanes-{}", l.key()))
                    .when(order == Order::Both, |b| b.tooltip(crate::keys::tip("Choose Story or Reading to change lanes")))
                    .when(order != Order::Both, |b| {
                        b.tooltip(crate::keys::tip(crate::keys::tooltip(l.tooltip(), &CycleLanes, cx)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.focus.focus(window, cx);
                                this.set_lanes(l, cx);
                            }))
                    })
                    .into_any_element()
            })
            .collect();
        let (color, icon) = if unresolved > 0 {
            summary.push(format!("{unresolved} unresolved"));
            (c.warning, IconName::TriangleAlert)
        } else {
            (c.muted, IconName::Info)
        };
        let controls = Controls::default()
            .segmented("Order", order_chips, chips)
            .segmented("Lanes", lane_chips, chips)
            .summary(summary.join(" · "), color, icon);
        header(cx)
            .child(new_button(StoryView::Timeline, &self.focus, cx))
            .child(controls)
            .into_any_element()
    }
}
