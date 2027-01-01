//! The Threads toolbar, mode switch, display options and event zoom controls.

use gpui_kit::component::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::preferences::Detail;
use super::{Colors, LaneActions, ThreadGraph, ThreadMode, ToggleMode, ZoomFit, ZoomIn, ZoomOut};
use crate::manuscript::controls::{FilterScope, button, display_button, filter_group, toolbar};
use crate::manuscript::dropdown::{Kind, Row};
use crate::story::toolbar::{ChipColors, Controls, chip, new_threads_button};

#[derive(Clone)]
enum DisplayChoice {
    Detail(Detail),
    ByWords(bool),
    ToScale(bool),
}

impl ThreadGraph {
    pub(super) fn render_toolbar(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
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
        let filters = if events_mode {
            Vec::new()
        } else {
            self.model.book.filter_controls(FilterScope::Threads, &self.first_filter, self.dropdown.as_ref(), cx)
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
        let summary = Controls::default().summary(self.summary(), c.muted, IconName::Info);
        toolbar(cx)
            .when(self.reflow.moving(), |row| row.border_color(c.background))
            .when_some(self.model.scope_title.clone(), |el, title| {
                el.child(div().max_w_full().truncate().text_xs().text_color(c.muted).child(title))
            })
            .child(new_threads_button(&self.focus, cx))
            .child(lanes)
            .child(crate::choice_button::segments(c.border).flex_none().children(mode_chips))
            .when(events_mode && self.to_scale, |row| row.child(self.event_zoom(chips, cx)))
            .child(div().flex().flex_1().min_w_4().h_6().child(summary))
            .child(filter_group(self.reflow, filters, Some(self.display(cx).into_any_element())))
            .into_any_element()
    }

    fn display(&self, cx: &mut Context<Self>) -> Div {
        let menu = self.dropdown.as_ref().filter(|menu| menu.kind == Kind::Options);
        let (active, tooltip) = match self.mode {
            ThreadMode::Manuscript => (self.prefs.detail != Detail::Compact || self.prefs.words, "Scene detail and spacing"),
            ThreadMode::Events => (self.to_scale, "Event spacing"),
        };
        div()
            .relative()
            .flex_none()
            .child(display_button("thread-display", tooltip, active || menu.is_some(), cx))
            .children(menu.map(|menu| {
                menu.render(
                    Some("Threads display".into()),
                    self.display_choices(),
                    |this, choice, _, cx| match choice {
                        DisplayChoice::Detail(detail) => this.document_detail(detail, cx),
                        DisplayChoice::ByWords(words) => this.space_by_words(words, cx),
                        DisplayChoice::ToScale(scale) => this.set_to_scale(scale, cx),
                    },
                    cx,
                )
            }))
    }

    // Each group has one checked choice. Keep both groups available while the
    // writer adjusts the graph (docs/spec/story.md#story-008).
    fn display_choices(&self) -> Vec<Row<DisplayChoice>> {
        let mut rows = Vec::new();
        if self.mode == ThreadMode::Manuscript {
            for (detail, name, description) in [
                (Detail::Overview, "Overview", "Fit manuscript"),
                (Detail::Compact, "Compact", "Scene titles"),
                (Detail::Cards, "Cards", "Words and POV"),
            ] {
                let mut row = Row::new(name, DisplayChoice::Detail(detail)).radio(self.prefs.detail == detail);
                row.key = "Zoom".into();
                row.detail = description.into();
                rows.push(row);
            }
        }
        let spacing = match self.mode {
            ThreadMode::Manuscript => [
                ("Equal", DisplayChoice::ByWords(false), !self.prefs.words, "Equal widths"),
                ("By words", DisplayChoice::ByWords(true), self.prefs.words, "Wider for longer scenes"),
            ],
            ThreadMode::Events => [
                ("By order", DisplayChoice::ToScale(false), !self.to_scale, "One column per event"),
                ("To scale", DisplayChoice::ToScale(true), self.to_scale, "By story time"),
            ],
        };
        for (index, (name, choice, selected, description)) in spacing.into_iter().enumerate() {
            let mut row = Row::new(name, choice).radio(selected);
            row.key = "Spacing".into();
            row.detail = description.into();
            row.separator = index == 0 && self.mode == ThreadMode::Manuscript;
            rows.push(row);
        }
        rows
    }

    fn event_zoom(&self, chips: ChipColors, cx: &mut Context<Self>) -> Div {
        let zoom_button = |id: &'static str, label: &'static str, tip: &'static str, action: &dyn Action| {
            chip(id, label, false, true, chips)
                .debug_selector(move || id.to_owned())
                .tooltip(crate::keys::tip(crate::keys::tooltip(tip, action, cx)))
        };
        crate::choice_button::segments(chips.border).flex_none()
            .child(
                zoom_button("thread-graph-zoom-out", "−", "Zoom out", &ZoomOut)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.zoom(-1., None, cx);
                    })),
            )
            .child(
                zoom_button("thread-graph-zoom-in", "+", "Zoom in", &ZoomIn)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.zoom(1., None, cx);
                    })),
            )
            .child(
                zoom_button("thread-graph-zoom-fit", "Fit", "Fit the dated events to the view", &ZoomFit)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.zoom_fit(cx);
                    })),
            )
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
