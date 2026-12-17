//! The scene's form: its title, status, point of view and synopsis, always
//! there, and the fields behind More: its word goal (with the words against
//! it), time and threads. Each of those is shown without More once a scene
//! of the novel uses it (`docs/design/ui/README.md#the-scenes-form`).

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;
use longhand_core::scene::SceneMeta;

use super::{Colors, Inspector, InspectorEvent, SceneInfo, Subject, TimeShown, field, thousands};
use crate::binder::BinderRef;

/// Some of the fields that are behind More until a scene uses them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MoreFields {
    pub goal: bool,
    pub time: bool,
    pub threads: bool,
}

impl MoreFields {
    const ALL: Self = Self { goal: true, time: true, threads: true };

    /// Those filled in for a scene.
    pub fn used_in(meta: &SceneMeta) -> Self {
        Self { goal: meta.goal_words.is_some(), time: meta.time.is_some(), threads: !meta.threads.is_empty() }
    }

    /// These and those.
    pub fn and(self, other: Self) -> Self {
        Self { goal: self.goal || other.goal, time: self.time || other.time, threads: self.threads || other.threads }
    }
}

impl Inspector {
    /// Whether More is open, for the UI state.
    pub fn shows_more(&self) -> bool {
        self.more
    }

    /// The fields with something to show without More: those some scene of
    /// the novel uses, those this scene's events fill in, and one with a
    /// mistake in it.
    fn needed_fields(&self, info: &SceneInfo) -> MoreFields {
        let shows_something = MoreFields {
            goal: self.goal_error.is_some(),
            time: self.time_error.is_some() || info.time != TimeShown::Undated,
            threads: !info.event_threads.is_empty(),
        };
        info.used.and(MoreFields::used_in(&info.meta)).and(shows_something)
    }

    /// Work out which fields are shown without More. A field that is shown
    /// stays while its scene does, or emptying it to type another value
    /// would take it away; `reset` starts again.
    pub(super) fn update_needed_fields(&mut self, reset: bool) {
        let Subject::Scene(info) = &self.subject else { return };
        let needed = self.needed_fields(info);
        self.needed = if reset { needed } else { self.needed.and(needed) };
    }

    fn toggle_more(&mut self, cx: &mut Context<Self>) {
        self.more = !self.more;
        self.update_needed_fields(true);
        cx.emit(InspectorEvent::MoreToggled);
        cx.notify();
    }

    pub(super) fn render_form(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let shown = if self.more { MoreFields::ALL } else { self.needed };
        v_flex()
            .on_action(cx.listener(Self::cancel_field))
            .gap_2()
            .px_1()
            .child(field("Title", Input::new(&self.title).small().aria_label("Title"), None, c))
            .child(field("Status", Select::new(&self.status).small().accessibility_label("Status"), None, c))
            .child(field("POV", self.render_pov(&info.meta, cx), None, c))
            .child(field("Synopsis", Textarea::new(&self.synopsis).small().aria_label("Synopsis"), None, c)
                .debug_selector(|| "inspector-synopsis".into()))
            .when(!self.fields.is_empty(), |form| form.child(self.render_fields(c, cx)))
            .when(shown.goal, |this| {
                this.child(self.render_goal_field(info, c).key_context("InspectorValue").debug_selector(|| "inspector-goal".into()))
            })
            .when(shown.time, |this| {
                this.child(self.render_time_field(info, c, cx).key_context("InspectorValue").debug_selector(|| "inspector-time".into()))
            })
            .when(shown.threads, |this| {
                this.child(self.render_threads_field(info, c, cx).debug_selector(|| "inspector-threads".into()))
            })
            // With every field in use, there is nothing to show or hide.
            .when(self.needed != MoreFields::ALL, |this| this.child(self.render_more(c, cx)))
            .into_any_element()
    }

    fn render_pov(&self, meta: &SceneMeta, cx: &mut Context<Self>) -> Div {
        let label = meta.pov.as_ref().map(|id| self.card_name(id)).unwrap_or_else(|| "None".into());
        h_flex()
            .gap_1()
            .child(
                div().debug_selector(|| "scene-pov".into()).flex_1().min_w_0().child(
                    Button::new("inspector-pov")
                        .track_focus(&self.pov_focus)
                        .small()
                        .outline()
                        .w_full()
                        .dropdown_caret(true)
                        .label(label)
                        .tooltip("Choose the point-of-view character")
                        .on_click(cx.listener(|this, _, window, cx| this.pick_pov(window, cx))),
                ),
            )
            .when_some(meta.pov.clone(), |row, id| {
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

    /// More, which shows every field, or Less, which shows those needed.
    fn render_more(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let (label, icon, tip) = match self.more {
            true => ("Less", IconName::ChevronUp, "Hide the fields no scene uses"),
            false => ("More", IconName::ChevronDown, "Show every field: goal, time and threads"),
        };
        h_flex()
            .id("inspector-more")
            .debug_selector(|| "inspector-more".into())
            .tooltip(crate::keys::tip(tip))
            .track_focus(&self.more_focus)
            .gap_1()
            // In line with the sections' headers, which aren't in the form.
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
            .child(label)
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
