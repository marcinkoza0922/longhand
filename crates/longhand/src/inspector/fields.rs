//! Ordered planning controls shared by scenes and all section levels.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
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
        let mut list = v_flex().gap_2();
        for row in self.fields.clone() {
            let (key, clear, selector) = (row.key.clone(), row.key.clone(), format!("field-{}", row.key));
            let header = h_flex().child(div().flex_1().text_xs().text_color(c.muted).child(row.name.clone())).when(
                row.value.is_some(),
                |h| {
                    h.child(
                        Button::new(SharedString::from(format!("clear-{}", row.key)))
                            .ghost()
                            .xsmall()
                            .label("Clear")
                            .tooltip("Leave this field unanswered")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(InspectorEvent::EditField { key: clear.clone(), clear: true });
                            })),
                    )
                },
            );
            let control = if let Some(state) = row.bool_value {
                let checked = state == Some(true);
                let status = match state {
                    Some(true) => "Yes",
                    Some(false) => "No",
                    None => "Unanswered",
                };
                div()
                    .py_0p5()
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
                    )
                    .into_any_element()
            } else {
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector)
                    .track_focus(&self.next_stop(cx))
                    .border_1()
                    .rounded_md()
                    .border_color(c.bar_track)
                    .hover(|s| s.bg(c.hover))
                    .focus(|s| s.border_color(c.ring))
                    .px_2()
                    .py_1()
                    .text_sm()
                    .text_color(if row.value.is_some() { c.fg } else { c.muted })
                    .cursor_pointer()
                    .child(row.value.clone().unwrap_or_else(|| "Set value…".into()))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(InspectorEvent::EditField { key: key.clone(), clear: false });
                    }))
                    .into_any_element()
            };
            list = list.child(
                v_flex()
                    .gap_0p5()
                    .child(header)
                    .child(control)
                    .when(!row.help.is_empty(), |v| v.child(div().text_xs().text_color(c.muted).child(row.help)))
                    .children(row.error.map(|e| div().text_xs().text_color(c.warning).child(e))),
            );
        }
        list
    }
}
