//! Scene fields in the Details tab.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::scene::SceneMeta;

use super::{Colors, Inspector, InspectorEvent, SceneInfo, field};
use crate::binder::BinderRef;

impl Inspector {
    pub(super) fn render_form(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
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
            .child(
                field("Location", self.render_location(&info.meta, cx), None, c)
                    .debug_selector(|| "inspector-location".into()),
            )
            .child(
                field("Author", Input::new(&self.author).small().aria_label("Author"), None, c)
                    .debug_selector(|| "inspector-author".into()),
            )
            .child(
                self.render_time_field(info, c, cx)
                    .key_context("InspectorValue")
                    .debug_selector(|| "inspector-time".into()),
            )
            .child(self.render_threads_field(info, c, cx).debug_selector(|| "inspector-threads".into()))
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

}
