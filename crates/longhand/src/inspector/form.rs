//! The scene's form: Status, POV and Synopsis (plus Title when inspecting a
//! scene from a planning or story view), and Goal, Time and Threads tucked
//! behind a compact **More** summary row by default.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;
use longhand_core::scene::SceneMeta;

use super::{Colors, Inspector, InspectorEvent, SceneInfo, TimeShown, field, thousands};
use crate::binder::BinderRef;

impl Inspector {
    /// Whether More is open, for the UI state.
    pub fn shows_more(&self) -> bool {
        self.more
    }

    fn toggle_more(&mut self, cx: &mut Context<Self>) {
        self.more = !self.more;
        cx.emit(InspectorEvent::MoreToggled);
        cx.notify();
    }

    pub(super) fn render_form(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let show_goal = self.more || self.goal_error.is_some();
        let show_time = self.more || self.time_error.is_some() || matches!(info.time, TimeShown::Wrong(_));
        let show_threads = self.more;
        v_flex()
            .on_action(cx.listener(Self::cancel_field))
            .gap_2()
            .px_1()
            .when(info.show_title, |this| {
                this.child(field("Title", Input::new(&self.title).small().aria_label("Title"), None, c))
            })
            .child(field("Status", Select::new(&self.status).small().accessibility_label("Status"), None, c))
            .child(field("POV", self.render_pov(&info.meta, cx), None, c))
            .child(
                field("Synopsis", Textarea::new(&self.synopsis).small().aria_label("Synopsis"), None, c)
                    .debug_selector(|| "inspector-synopsis".into()),
            )
            .when(show_goal, |this| {
                this.child(
                    self.render_goal_field(info, c)
                        .key_context("InspectorValue")
                        .debug_selector(|| "inspector-goal".into()),
                )
            })
            .when(show_time, |this| {
                this.child(
                    self.render_time_field(info, c, cx)
                        .key_context("InspectorValue")
                        .debug_selector(|| "inspector-time".into()),
                )
            })
            .when(show_threads, |this| {
                this.child(self.render_threads_field(info, c, cx).debug_selector(|| "inspector-threads".into()))
            })
            .child(self.render_more(info, c, cx))
            .into_any_element()
    }

    fn render_pov(&self, meta: &SceneMeta, cx: &mut Context<Self>) -> Div {
        h_flex()
            .gap_1()
            .child(
                div().debug_selector(|| "scene-pov".into()).flex_1().min_w_0().child(
                    Select::new(&self.pov)
                        .small()
                        .menu_width(px(240.))
                        .accessibility_label("POV")
                        .search_placeholder("Search or type a new name…"),
                ),
            )
            .when_some(meta.pov.as_ref().filter(|id| self.cards.get(id).is_some()).cloned(), |row, id| {
                row.child(
                    Button::new("inspector-open-pov")
                        .small()
                        .ghost()
                        .icon(IconName::ArrowRight)
                        .tooltip("Open the point-of-view character")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(InspectorEvent::Open(BinderRef::Entity(id.clone())))
                        })),
                )
            })
    }

    /// The word goal, and under it the scene's words against it.
    fn render_goal_field(&self, info: &SceneInfo, c: Colors) -> Div {
        let note = self.goal_error.clone().map(|e| (e, c.danger));
        let input = Input::new(&self.goal)
            .small()
            .aria_label("Word goal")
            .suffix(div().text_xs().text_color(c.muted).child("words"));
        let progress = info.meta.goal_words.map(|goal| render_progress(info.words, usize::lossy_from(goal), c));
        let input = div().debug_selector(|| "inspector-goal-input".into()).child(input);
        field("Goal", v_flex().gap_1().child(input).children(progress), note, c)
    }

    /// Compact summary of Goal, Time and Threads shown on the collapsed More row.
    fn more_summary(info: &SceneInfo) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(goal) = info.meta.goal_words {
            let goal = usize::lossy_from(goal);
            let pct = u32::lossy_from((fraction(info.words, goal) * 100.).floor());
            parts.push(format!("{pct}% of {}", thousands(goal)));
        }
        match &info.time {
            TimeShown::Own(date) | TimeShown::FromEvents(date) => parts.push(date.clone()),
            TimeShown::Undated | TimeShown::Wrong(_) => {}
        }
        let threads = info.meta.threads.len() + info.inherited_threads.len() + info.event_threads.len();
        if threads > 0 {
            let unit = if threads == 1 { "thread" } else { "threads" };
            parts.push(format!("{threads} {unit}"));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }

    /// More (with a compact summary when collapsed), or Less when expanded.
    fn render_more(&self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let summary = (!self.more).then(|| Self::more_summary(info)).flatten();
        let (label, icon, tip) = match (self.more, &summary) {
            (true, _) => ("Less", IconName::ChevronUp, "Hide goal, time and threads".to_owned()),
            (false, Some(s)) => ("More", IconName::ChevronDown, format!("Show goal, time and threads · {s}")),
            (false, None) => ("More", IconName::ChevronDown, "Show goal, time and threads".to_owned()),
        };
        h_flex()
            .id("inspector-more")
            .debug_selector(|| "inspector-more".into())
            .tooltip(crate::keys::tip(tip))
            .track_focus(&self.more_focus)
            .w_full()
            .gap_1()
            .mx(px(-4.))
            .px_1()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .text_xs()
            .text_color(c.muted)
            .cursor_pointer()
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(Icon::new(icon).xsmall())
            .child(div().flex_none().child(label))
            .children(summary.map(|s| div().flex_1().min_w_0().truncate().opacity(0.85).child(format!("· {s}"))))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_more(cx)))
            .into_any_element()
    }
}

/// How much of the goal is written, from 0 to 1.
fn fraction(words: usize, goal: usize) -> f32 {
    if words >= goal { 1.0 } else { f32::lossy_from(words) / f32::lossy_from(goal) }
}

/// "1,200 of 2,500 (48%)".
pub(super) fn progress_text(words: usize, goal: usize) -> String {
    let (of, percent) = (format!("{} of {}", thousands(words), thousands(goal)), fraction(words, goal) * 100.);
    if words >= goal { format!("{of} — goal reached") } else { format!("{of} ({}%)", u32::lossy_from(percent.floor())) }
}

/// The words against the goal, over a bar.
fn render_progress(words: usize, goal: usize, c: Colors) -> Div {
    let fill = if words >= goal { c.success } else { c.bar };
    let written = div().h_full().rounded_full().w(relative(fraction(words, goal))).bg(fill);
    v_flex()
        .debug_selector(|| "scene-goal-progress".into())
        .gap_1()
        .text_xs()
        .child(progress_text(words, goal))
        .child(div().w_full().h(px(3.)).rounded_full().bg(c.bar_track).child(written))
}
