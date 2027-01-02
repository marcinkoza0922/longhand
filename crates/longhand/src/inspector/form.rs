//! Document fields in the Details tab.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::scene::DocumentMeta;

use super::{Colors, Inspector, InspectorEvent, DocumentInfo, field};
use crate::binder::BinderRef;
use crate::metadata_feedback::{Changes, Field};

impl Inspector {
    pub(crate) fn cue_metadata(&mut self, mut changes: Changes, window: &Window, cx: &mut Context<Self>) {
        changes.restrict(|_, field| match field {
            Field::Time => !self.time.read(cx).focus_handle(cx).is_focused(window),
            Field::Pov => !self.pov.read(cx).is_open(),
            Field::Location => !self.location.read(cx).is_open(),
            Field::Status => !self.status.read(cx).is_open(),
            Field::Threads => true,
            Field::Goal => false,
        });
        self.metadata_cue.reflect(changes, |view| &mut view.metadata_cue, cx);
    }

    fn reflected_field(&self, info: &DocumentInfo, field: Field, control: Div, cx: &App) -> Div {
        div().relative().children(self.metadata_cue.field("inspector", &info.meta.id, field, cx)).child(control)
    }

    pub(super) fn render_form(&mut self, info: &DocumentInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let time = self.render_time_field(info, c, cx).key_context("InspectorValue").debug_selector(|| "inspector-time".into());
        let threads = self.render_threads_field(info, c, cx).debug_selector(|| "inspector-threads".into());
        v_flex()
            .on_action(cx.listener(Self::cancel_field))
            .gap_2()
            .px_1()
            .child(self.item_header(c))
            .child(self.reflected_field(info, Field::Status,
                field("Status", Select::new(&self.status).small().accessibility_label("Status"), None, c), cx))
            .child(self.reflected_field(info, Field::Pov, field("POV", self.render_pov(&info.meta, cx), None, c), cx))
            .child(
                field("Synopsis", Textarea::new(&self.synopsis).small().aria_label("Synopsis"), None, c)
                    .debug_selector(|| "inspector-synopsis".into()),
            )
            .child(
                self.reflected_field(info, Field::Location, field("Location", self.render_location(&info.meta, cx), None, c)
                    .debug_selector(|| "inspector-location".into()), cx),
            )
            .child(
                field("Author", Input::new(&self.author).small().aria_label("Author"), None, c)
                    .debug_selector(|| "inspector-author".into()),
            )
            .child(self.reflected_field(info, Field::Time, time, cx))
            .child(self.reflected_field(info, Field::Threads, threads, cx))
            .children(self.item_footer(c, cx))
            .into_any_element()
    }

    fn render_pov(&self, meta: &DocumentMeta, cx: &mut Context<Self>) -> Div {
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

    fn render_location(&self, meta: &DocumentMeta, cx: &mut Context<Self>) -> Div {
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
