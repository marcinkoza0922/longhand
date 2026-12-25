//! The scene's form: Status, POV and Synopsis (plus Title when inspecting a
//! scene from a planning or story view), and Location, Author, Place on
//! timeline and Threads tucked behind a compact **More** summary row by default.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::scene::SceneMeta;

use super::{Colors, Inspector, InspectorEvent, SceneInfo, TimeShown, field};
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
            .when(show_threads, |this| {
                this.child(
                    field("Location", self.render_location(&info.meta, cx), None, c)
                        .debug_selector(|| "inspector-location".into()),
                )
                .child(
                    field("Author", Input::new(&self.author).small().aria_label("Author"), None, c)
                        .debug_selector(|| "inspector-author".into()),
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

    fn render_location(&self, meta: &SceneMeta, cx: &mut Context<Self>) -> Div {
        h_flex()
            .gap_1()
            .child(
                div().debug_selector(|| "scene-location".into()).flex_1().min_w_0().child(
                    Select::new(&self.location)
                        .small()
                        .menu_width(px(240.))
                        .accessibility_label("Location")
                        .search_placeholder("Search or type a new name…"),
                ),
            )
            .when_some(meta.location.as_ref().filter(|id| self.cards.get(id).is_some()).cloned(), |row, id| {
                row.child(
                    Button::new("inspector-open-location")
                        .small()
                        .ghost()
                        .icon(IconName::ArrowRight)
                        .tooltip("Open the scene's location")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(InspectorEvent::Open(BinderRef::Entity(id.clone())))
                        })),
                )
            })
    }

    /// Compact summary of Location, Author, Place on timeline and Threads shown on the collapsed More row.
    fn more_summary(&self, info: &SceneInfo) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(id) = &info.meta.location {
            let name = info
                .locations
                .iter()
                .find(|(loc_id, _)| loc_id == id)
                .map(|(_, n)| n.clone())
                .or_else(|| self.cards.get(id).map(|c| c.name.clone()))
                .unwrap_or_else(|| id.to_string());
            parts.push(name);
        }
        if let Some(author) = info.meta.author.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            parts.push(author.to_owned());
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
        let summary = (!self.more).then(|| self.more_summary(info)).flatten();
        let (label, icon, tip) = match (self.more, &summary) {
            (true, _) => ("Less", IconName::ChevronUp, "Hide location, author, place on timeline and threads".to_owned()),
            (false, Some(s)) => {
                ("More", IconName::ChevronDown, format!("Show location, author, place on timeline and threads · {s}"))
            }
            (false, None) => {
                ("More", IconName::ChevronDown, "Show location, author, place on timeline and threads".to_owned())
            }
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
