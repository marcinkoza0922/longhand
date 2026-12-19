//! Ordered planning controls shared by scenes and all section levels, drawn
//! as compact label–value rows so custom fields stay scannable in a narrow
//! inspector.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Colors, Inspector, InspectorEvent};

#[derive(Clone)]
pub(crate) struct FieldRow {
    pub key: String,
    pub name: String,
    pub help: String,
    pub value: Option<String>,
    /// `Some(state)` for `FieldKind::Bool` rows (rendered as a checkbox),
    /// where `state` is `None` when unanswered or `Some(b)` when answered.
    pub bool_value: Option<Option<bool>>,
    pub error: Option<String>,
}

impl Inspector {
    pub(super) fn render_fields(&mut self, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut list = v_flex().gap_1p5().px_1();
        for row in self.fields.clone() {
            let (key, clear, selector) = (row.key.clone(), row.key.clone(), format!("field-{}", row.key));
            let label = div()
                .flex_none()
                .w(px(88.))
                .pt(px(5.))
                .text_xs()
                .text_color(c.muted)
                .truncate()
                .child(row.name.clone());
            let clear_btn = row.value.is_some().then(|| {
                let tip = format!("Clear {}", row.name);
                Button::new(SharedString::from(format!("clear-{}", row.key)))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .text_color(c.muted)
                    .tooltip(tip)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(InspectorEvent::EditField { key: clear.clone(), clear: true });
                    }))
            });
            let control = if let Some(state) = row.bool_value {
                let checked = state == Some(true);
                let status = match state {
                    Some(true) => "Yes",
                    Some(false) => "No",
                    None => "Unanswered",
                };
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_1()
                    .py_0p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .track_focus(&self.next_stop(cx))
                            .child(
                                Checkbox::new(SharedString::from(selector.clone()))
                                    .debug_selector(move || selector)
                                    .checked(checked)
                                    .label(status)
                                    .when(state.is_none(), |cb| cb.text_color(c.muted))
                                    .on_click(cx.listener(move |_, on: &bool, _, cx| {
                                        cx.emit(InspectorEvent::SetBoolField { key: key.clone(), value: *on });
                                    })),
                            ),
                    )
                    .children(clear_btn)
                    .into_any_element()
            } else {
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_0p5()
                    .child(
                        div()
                            .id(SharedString::from(selector.clone()))
                            .debug_selector(move || selector)
                            .track_focus(&self.next_stop(cx))
                            .flex_1()
                            .min_w_0()
                            .border_1()
                            .rounded_sm()
                            .border_color(c.bar_track)
                            .hover(|s| s.bg(c.hover))
                            .focus(|s| s.border_color(c.ring))
                            .px_2()
                            .py_0p5()
                            .text_sm()
                            .text_color(if row.value.is_some() { c.fg } else { c.muted })
                            .cursor_pointer()
                            .child(row.value.clone().unwrap_or_else(|| "None".into()))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(InspectorEvent::EditField { key: key.clone(), clear: false });
                            })),
                    )
                    .children(clear_btn)
                    .into_any_element()
            };
            list = list.child(
                v_flex()
                    .gap_0p5()
                    .child(h_flex().items_start().gap_2().child(label).child(control))
                    .when(!row.help.is_empty(), |v| v.child(div().text_xs().text_color(c.muted).child(row.help)))
                    .children(row.error.map(|e| div().text_xs().text_color(c.warning).child(e))),
            );
        }
        list
    }
}
