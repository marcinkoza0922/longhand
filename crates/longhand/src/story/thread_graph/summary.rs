//! Details for the selected scene or lane, including pacing across the full scope.

use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::commands::Command;
use super::layout::Selection;
use super::scenes::distance;
use super::{Colors, ThreadGraph, ThreadMode};

impl ThreadGraph {
    fn command_button(id: &'static str, name: &'static str, command: Command, cx: &Context<Self>) -> impl IntoElement {
        Button::new(id)
            .outline()
            .xsmall()
            .label(name)
            .on_click(cx.listener(move |this, _, window, cx| this.run(command.clone(), window, cx)))
    }

    pub(super) fn hidden_threads(&self, cx: &Context<Self>) -> AnyElement {
        h_flex()
            .p_4()
            .gap_3()
            .text_sm()
            .child("All thread groups are hidden.")
            .child(Self::command_button("show-all", "Show all threads", Command::All, cx))
            .into_any_element()
    }

    pub(super) fn selection_summary(&self, c: Colors, cx: &Context<Self>) -> Option<AnyElement> {
        let lane = self.selected_lane()?;
        let info = self.model.lanes.get(lane)?;
        let title = info.title.clone();
        let thread = self.lane_id(lane);
        let panel = v_flex()
            .flex_none()
            .w_full()
            .gap_1()
            .px_3()
            .when(self.height < px(352. * self.unit), |panel| panel.py_0p5())
            .when(self.height >= px(352. * self.unit), |panel| panel.py_2())
            .border_t_1()
            .border_color(c.border)
            .text_xs()
            .text_color(c.muted);
        let line = h_flex().flex_none().gap_2().w_full();
        if let Some(Selection::Node(_)) = self.selected {
            if self.mode == ThreadMode::Events {
                return None;
            }
            let node = self.selected_node()?;
            let scene = self.model.book.scenes.get(node.column)?;
            let subtitle = self.model.events.get(&node.event)?.date.clone()?;
            return Some(
                panel
                    .child(
                        line.child(div().text_color(c.foreground).text_sm().truncate().child(scene.label.clone()))
                            .child(div().truncate().child(subtitle))
                            .child(div().truncate().child(title))
                            .when(self.inherited(node), |el| el.child("Inherited"))
                            .child(div().flex_1())
                            .child(Self::command_button(
                                "thread-side",
                                "Open to the side",
                                Command::Side(self.selected()?),
                                cx,
                            )),
                    )
                    .into_any_element(),
            );
        }
        let id = thread?;
        let thread = self.model.threads.get(&id)?;
        let report = self.model.pacing.get(&id)?;
        let count = self.model.counts.get(&id).copied().unwrap_or_default();
        let counts = format!(
            "{} {} · {count} {}",
            report.count,
            if report.count == 1 { "scene" } else { "scenes" },
            if count == 1 { "event" } else { "events" }
        );
        let actions = line
            .h(rems(1.625))
            .child(div().flex_none().text_color(c.foreground).text_sm().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().flex_none().child(counts))
            .child(Self::command_button(
                "thread-only",
                if self.prefs.only.is_some() { "Show all threads" } else { "Show only this thread" },
                Command::Only(id.clone()),
                cx,
            ))
            .child(Self::command_button("thread-edit", "Edit thread", Command::Edit(id.clone()), cx))
            .child(Self::command_button("thread-outline", "Open in Outline", Command::Outline(id.clone()), cx))
            .overflow_x_scrollbar();
        Some(
            panel
                .debug_selector(|| "thread-pacing".into())
                .child(actions)
                .child(
                    v_flex()
                        .id("thread-description")
                        .w_full()
                        .flex_none()
                        .max_h(rems(5.))
                        .overflow_y_scroll()
                        .line_height(relative(1.5))
                        .gap_1()
                        .when(!thread.summary.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex_none()
                                    .debug_selector(|| "thread-summary".into())
                                    .child(thread.summary.clone()),
                            )
                        })
                        .child(
                            div().flex_none().debug_selector(|| "thread-distances".into()).child(self.pacing_text(&id)),
                        ),
                )
                .into_any_element(),
        )
    }

    fn pacing_text(&self, id: &Slug) -> String {
        let Some(report) = self.model.pacing.get(id) else { return String::new() };
        let book = &self.model.book;
        let name = |ix| book.scenes.get(ix).map_or("", |s: &crate::manuscript::model::DocumentRow| s.label.as_str());
        let Some(last) = report.last else {
            return if report.count == 0 {
                "No appearances in this manuscript scope."
            } else {
                "Appears only in unplaced scenes."
            }
            .to_owned();
        };
        let mut parts = vec![format!("Last appearance in “{}” ({} of {})", name(last), last + 1, self.model.placed)];
        if report.since.scenes != 0 {
            parts.push(format!("{} since then", distance(report.since)))
        }
        if let Some((a, b, gap)) = report.longest {
            parts.push(format!("Longest gap from “{}” to “{}” · {}", name(a), name(b), distance(gap)));
        }
        if !report.missing.is_empty() {
            parts.push(format!("Absent from {}", report.missing.join(", ")));
        }
        parts.join("  •  ")
    }
}
