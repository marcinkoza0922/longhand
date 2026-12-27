//! The thread graph's header: Events vs. Scenes mode switch, spacing chips
//! (by order, to scale) and zoom buttons (shown in To scale mode),
//! `+ New thread`, and thread/item counts.

use gpui_kit::component::{IconName, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::preferences::Detail;
use super::{Colors, LaneActions, ThreadGraph, ThreadMode, ToggleMode, ToggleSpacing, ZoomFit, ZoomIn, ZoomOut};
use crate::manuscript::{FilterScenes, controls::button, dropdown::Kind};
use crate::story::toolbar::{ChipColors, Controls, chip, header, new_threads_button};

impl ThreadGraph {
    pub(super) fn render_toolbar(&self, c: Colors, _window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let chips = ChipColors::of(cx);
        let mode = self.mode;
        let mode_chips: Vec<AnyElement> = [
            (ThreadMode::Manuscript, "Scenes", "Show scenes in manuscript order"),
            (ThreadMode::Events, "Events", "Show story events by thread with causal links"),
        ]
        .into_iter()
        .map(|(m, label, tip)| {
            chip(("thread-graph-mode", usize::from(m == ThreadMode::Events)), label, m == mode, true, chips)
                .debug_selector(move || {
                    format!("thread-graph-mode-{}", if m == ThreadMode::Events { "events" } else { "scenes" })
                })
                .tooltip(crate::keys::tip(crate::keys::tooltip(tip, &ToggleMode, cx)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.set_mode(m, cx);
                }))
                .into_any_element()
        })
        .collect();

        let events_mode = mode == ThreadMode::Events;
        let to_scale = self.to_scale && events_mode;
        let spacing: Vec<AnyElement> = [
            (false, "By order", "One column per event, in story order"),
            (true, "To scale", "Spaced out along story time"),
        ]
        .into_iter()
        .map(|(scale, label, tip)| {
            chip(("thread-graph-spacing", usize::from(scale)), label, scale == to_scale, events_mode, chips)
                .debug_selector(move || format!("thread-graph-spacing-{}", if scale { "scale" } else { "order" }))
                .tooltip(crate::keys::tip(crate::keys::tooltip(tip, &ToggleSpacing, cx)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.set_to_scale(scale, cx);
                }))
                .into_any_element()
        })
        .collect();
        let zoom_button = |id: &'static str, label: &'static str, tip: &'static str, action: &dyn Action| {
            chip(id, label, false, to_scale, chips)
                .debug_selector(move || id.to_owned())
                .tooltip(crate::keys::tip(crate::keys::tooltip(tip, action, cx)))
        };
        let zoom = h_flex()
            .p(px(2.))
            .gap(px(2.))
            .rounded_md()
            .border_1()
            .border_color(c.border)
            .child(
                zoom_button("thread-graph-zoom-out", "−", "Zoom out", &ZoomOut)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(-1., None, cx))),
            )
            .child(
                zoom_button("thread-graph-zoom-in", "+", "Zoom in", &ZoomIn)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(1., None, cx))),
            )
            .child(
                zoom_button("thread-graph-zoom-fit", "Fit", "Fit the dated events to the view", &ZoomFit)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_fit(cx))),
            );

        let mut controls = Controls::default().segmented("Show", mode_chips, chips);
        if events_mode {
            controls = controls.segmented("Spacing", spacing, chips);
            if to_scale {
                controls = controls.label(div().text_xs().text_color(c.muted).child("Zoom")).control(zoom);
            }
        } else {
            let detail = [
                (Detail::Overview, "Overview", "Fit manuscript"),
                (Detail::Compact, "Compact", "Show scene titles"),
                (Detail::Cards, "Cards", "Show words and POV"),
            ]
            .into_iter()
            .map(|(level, name, tip)| {
                chip(name, name, self.prefs.detail == level, true, chips)
                    .debug_selector(move || format!("thread-{name}"))
                    .tooltip(crate::keys::tip(if level == Detail::Overview {
                        crate::keys::tooltip(tip, &ZoomFit, cx)
                    } else {
                        tip.into()
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.scene_detail(level, cx);
                    }))
                    .into_any_element()
            })
            .collect::<Vec<_>>();
            let by = [(false, "Equal", "Equal scene widths"), (true, "By words", "Give longer scenes more room")]
                .into_iter()
                .map(|(words, name, tip)| {
                    chip(if words { "by-words" } else { "by-scenes" }, name, self.prefs.words == words, true, chips)
                        .tooltip(crate::keys::tip(crate::keys::tooltip(tip, &ToggleSpacing, cx)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.focus.focus(window, cx);
                            this.space_by_words(words, cx);
                        }))
                        .into_any_element()
                })
                .collect::<Vec<_>>();
            controls = controls.segmented("Zoom", detail, chips).segmented("Spacing", by, chips);
        }
        let controls = controls.summary(self.summary(), c.muted, IconName::Info);

        let filter = if events_mode {
            None
        } else {
            let menu = self
                .dropdown
                .as_ref()
                .filter(|d| d.kind == Kind::Filters)
                .map(|menu| self.model.book.filter_menu(crate::manuscript::controls::FilterScope::Threads, menu, cx));
            Some(
                div()
                    .relative()
                    .flex_none()
                    .child(button(
                        "filter-scenes",
                        "Filter",
                        "Filter scenes",
                        FilterScenes,
                        menu.is_some() || self.filters.active(),
                        &self.focus,
                        cx,
                    ))
                    .children(menu),
            )
        };
        let menu = self.lane_menu(cx);
        let changed = self.prefs.only.is_some() || !self.prefs.collapsed.is_empty() || !self.prefs.pins.is_empty();
        let lanes = div()
            .relative()
            .flex_none()
            .child(button(
                "thread-lanes",
                "Lanes",
                "Thread and lane actions",
                LaneActions,
                menu.is_some() || changed,
                &self.focus,
                cx,
            ))
            .children(menu);
        header(cx)
            .when_some(self.model.scope_title.clone(), |el, title| {
                el.child(div().flex_none().text_xs().text_color(c.muted).child(title))
            })
            .child(new_threads_button(&self.focus, cx))
            .children(filter)
            .child(lanes)
            .child(controls)
            .into_any_element()
    }

    /// "3 threads · 12 events · 2 undated" or "3 threads · 12 scenes".
    fn summary(&self) -> String {
        let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let graph = &self.model.graph;
        let threads = graph.lanes.iter().filter(|lane| lane.thread.is_some()).count();
        let items = graph.columns.len();
        match self.model.mode {
            ThreadMode::Events => {
                let mut summary = vec![plural(threads, "thread", "threads"), plural(items, "event", "events")];
                let undated = items - graph.dated_columns;
                if undated > 0 {
                    summary.push(format!("{undated} undated"));
                }
                summary.join(" · ")
            }
            ThreadMode::Manuscript => {
                [plural(threads, "thread", "threads"), plural(items, "scene", "scenes")].join(" · ")
            }
        }
    }
}
