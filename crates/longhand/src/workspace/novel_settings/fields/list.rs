//! Field list rendering and ordering controls shared by Project levels,
//! Scene and Codex types.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Project;
use longhand_core::fields::Field;

use super::Page;

impl Page {
    pub(super) fn order(&mut self, field: &Field, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let before = self.definitions(&ws.read(cx).project);
        let Some(i) = before.iter().position(|f| f == field) else { return };
        let mut matching = before.iter().enumerate().filter(|(_, f)| f.target == field.target);
        let other = if up { matching.rfind(|(j, _)| *j < i) } else { matching.find(|(j, _)| *j > i) };
        if let Some((j, _)) = other {
            let mut fields = before.clone();
            fields.swap(i, j);
            self.apply(&before, fields, false, None, window, cx);
        }
    }

    pub(super) fn render_field_list(&self, target: String, title: String, p: &Project, cx: &Context<Self>) -> Div {
        let definitions = self.definitions_for(&target, p);
        let selector = format!("add-field-{target}");
        let mut group = v_flex().gap_1().child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .font_semibold()
                        .text_color(cx.theme().muted_foreground)
                        .child(title.to_uppercase()),
                )
                .child(
                    Button::new(SharedString::from(selector.clone()))
                        .xsmall()
                        .outline()
                        .label("Add field")
                        .debug_selector(move || selector)
                        .on_click(cx.listener(move |this, _, w, cx| this.edit(target.clone(), None, w, cx))),
                ),
        );
        if definitions.is_empty() {
            group = group.child(div().text_sm().text_color(cx.theme().muted_foreground).child("No fields yet."));
        }
        for (i, f) in definitions.iter().enumerate() {
            let (up, down, edit, remove) = (f.clone(), f.clone(), f.clone(), f.clone());
            let button = |label: &'static str| {
                let selector = format!("{}-{}-{label}", f.target, f.key);
                Button::new(SharedString::from(selector.clone()))
                    .debug_selector(move || selector)
                    .xsmall()
                    .outline()
                    .label(label)
            };
            group = group.child(
                h_flex()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(cx.theme().border)
                    .items_center()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_sm().truncate().child(f.name.clone()))
                            .child(div().truncate().text_xs().text_color(cx.theme().muted_foreground).child(format!(
                                "{} · {}",
                                f.key,
                                f.kind.label()
                            ))),
                    )
                    .child(
                        button("Up")
                            .disabled(i == 0)
                            .on_click(cx.listener(move |this, _, w, cx| this.order(&up, true, w, cx))),
                    )
                    .child(
                        button("Down")
                            .disabled(i + 1 == definitions.len())
                            .on_click(cx.listener(move |this, _, w, cx| this.order(&down, false, w, cx))),
                    )
                    .child(button("Edit").on_click(
                        cx.listener(move |this, _, w, cx| this.edit(edit.target.clone(), Some(edit.clone()), w, cx)),
                    ))
                    .child(button("Remove…").on_click(
                        cx.listener(move |this, _, w, cx| this.change(Some(remove.clone()), None, w, cx)),
                    )),
            );
        }
        group
    }
}
