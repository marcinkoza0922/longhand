//! Field list rendering and ordering controls shared by Project levels,
//! Scene and Codex types (including inherited fields on Codex subtypes).

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::fields::Field;
use longhand_core::{Project, Slug};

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
        let mut group = self.field_list_header(target, title, cx);
        if definitions.is_empty() {
            group = group.child(div().text_sm().text_color(cx.theme().muted_foreground).child("No fields yet."));
        }
        for (i, f) in definitions.iter().enumerate() {
            group = group.child(self.own_field_row(f, i, definitions.len(), cx));
        }
        group
    }

    pub(super) fn render_codex_field_list(&self, id: &Slug, title: String, p: &Project, cx: &Context<Self>) -> Div {
        let target = format!("codex:{id}");
        let resolved = p.entity_type_resolved_fields(id);
        let own_total = resolved.iter().filter(|f| f.inherited_from.is_none()).count();
        let mut group = self.field_list_header(target.clone(), title, cx);
        if resolved.is_empty() {
            group = group.child(div().text_sm().text_color(cx.theme().muted_foreground).child("No fields yet."));
        }
        let mut own_index = 0;
        for entry in resolved {
            if let Some((_, origin_name)) = entry.inherited_from {
                let key = entry.def.key.clone();
                let label = entry.def.label();
                let kind = entry.def.kind.label();
                let disabled = entry.disabled;
                let action = if disabled { "Enable" } else { "Disable" };
                let selector = format!("{target}-{key}-{action}");
                let id_toggle = id.clone();
                let key_toggle = key.clone();
                let sub = if disabled {
                    format!("{key} · {kind} · Disabled (from {origin_name})")
                } else {
                    format!("{key} · {kind} · Inherited from {origin_name}")
                };
                let title_color = if disabled { cx.theme().muted_foreground } else { cx.theme().foreground };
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
                                .child(div().text_sm().text_color(title_color).truncate().child(label))
                                .child(div().truncate().text_xs().text_color(cx.theme().muted_foreground).child(sub)),
                        )
                        .child(
                            Button::new(SharedString::from(selector.clone()))
                                .debug_selector(move || selector)
                                .xsmall()
                                .outline()
                                .label(action)
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.toggle_inherited_field(&id_toggle, &key_toggle, w, cx);
                                })),
                        ),
                );
            } else {
                let f = entry.def.field(&target);
                group = group.child(self.own_field_row(&f, own_index, own_total, cx));
                own_index += 1;
            }
        }
        group
    }

    fn field_list_header(&self, target: String, title: String, cx: &Context<Self>) -> Div {
        let selector = format!("add-field-{target}");
        v_flex().gap_1().child(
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
        )
    }

    fn own_field_row(&self, f: &Field, index: usize, total: usize, cx: &Context<Self>) -> Div {
        let (up, down, edit, remove) = (f.clone(), f.clone(), f.clone(), f.clone());
        let button = |label: &'static str| {
            let selector = format!("{}-{}-{label}", f.target, f.key);
            Button::new(SharedString::from(selector.clone()))
                .debug_selector(move || selector)
                .xsmall()
                .outline()
                .label(label)
        };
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
                    .disabled(index == 0)
                    .on_click(cx.listener(move |this, _, w, cx| this.order(&up, true, w, cx))),
            )
            .child(
                button("Down")
                    .disabled(index + 1 == total)
                    .on_click(cx.listener(move |this, _, w, cx| this.order(&down, false, w, cx))),
            )
            .child(button("Edit").on_click(
                cx.listener(move |this, _, w, cx| this.edit(edit.target.clone(), Some(edit.clone()), w, cx)),
            ))
            .child(button("Remove…").on_click(
                cx.listener(move |this, _, w, cx| this.remove_field(remove.clone(), w, cx)),
            ))
    }
}
