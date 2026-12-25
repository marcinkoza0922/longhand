//! Field list rendering, drag-and-drop reordering and visibility controls for
//! Codex types (built-in & inherited fields separated from custom fields).

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::{FieldOrigin, builtins};
use longhand_core::fields::Field;
use longhand_core::{Project, Slug};

use super::Page;
use super::dragging::{DraggedField, FieldDrop};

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

    pub(super) fn render_codex_field_list(&self, id: &Slug, p: &Project, cx: &Context<Self>) -> Div {
        let target = format!("codex:{id}");
        let is_builtin = builtins::is_builtin_top_level(id);
        let ty_name = p.entity_type(id).map_or_else(|| id.to_string(), |t| t.name.clone());
        let resolved = p.entity_type_resolved_fields(id);

        let mut base_entries = Vec::new();
        let mut own_entries = Vec::new();
        for entry in resolved {
            match entry.origin {
                FieldOrigin::BuiltIn { .. } | FieldOrigin::Inherited { .. } => base_entries.push(entry),
                FieldOrigin::Own => own_entries.push(entry),
            }
        }

        let mut root = v_flex().gap_4();

        if !base_entries.is_empty() {
            let mut section = v_flex().gap_1().child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(cx.theme().muted_foreground)
                    .child("BUILT-IN & INHERITED FIELDS"),
            );
            for entry in base_entries {
                let origin_name = match &entry.origin {
                    FieldOrigin::BuiltIn { root_name, .. } => root_name.clone(),
                    FieldOrigin::Inherited { ancestor_name, .. } => ancestor_name.clone(),
                    FieldOrigin::Own => continue,
                };
                let key = entry.def.key.clone();
                let label = entry.def.label();
                let kind = entry.def.kind.label();
                let hidden = entry.hidden;
                let inherited_hidden = entry.inherited_hidden;
                let action = if hidden { "Show" } else { "Hide" };
                let selector = format!("{target}-{key}-{action}");
                let id_toggle = id.clone();
                let key_toggle = key.clone();
                let sub = if is_builtin {
                    if hidden {
                        format!("{key} · {kind} · Hidden")
                    } else {
                        format!("{key} · {kind} · Built-in")
                    }
                } else if hidden && !inherited_hidden {
                    format!("{key} · {kind} · Hidden on {ty_name}")
                } else if hidden && inherited_hidden {
                    format!("{key} · {kind} · Hidden on {origin_name}")
                } else if !hidden && inherited_hidden {
                    format!("{key} · {kind} · Shown (overrides {origin_name})")
                } else {
                    format!("{key} · {kind} · Inherited from {origin_name}")
                };
                let title_color = if hidden { cx.theme().muted_foreground } else { cx.theme().foreground };
                section = section.child(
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
            }
            root = root.child(section);
        }

        let mut custom = self.field_list_header(target.clone(), "Custom fields".into(), cx);
        if own_entries.is_empty() {
            custom = custom.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("No custom fields yet."),
            );
        } else {
            let own_total = own_entries.len();
            for (own_index, entry) in own_entries.into_iter().enumerate() {
                let f = entry.def.field(&target);
                custom = custom.child(self.own_field_row(&f, own_index, own_total, cx));
            }
        }
        root.child(custom)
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
                        .label("Add field…")
                        .debug_selector(move || selector)
                        .on_click(cx.listener(move |this, _, w, cx| this.edit(target.clone(), None, w, cx))),
                ),
        )
    }

    fn own_field_row(&self, f: &Field, index: usize, total: usize, cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let (up, down, edit, delete) = (f.clone(), f.clone(), f.clone(), f.clone());
        let button = |label: &'static str| {
            let selector = format!("{}-{}-{label}", f.target, f.key);
            Button::new(SharedString::from(selector.clone()))
                .debug_selector(move || selector)
                .xsmall()
                .ghost()
                .label(label)
        };
        let move_button = |name: &'static str, icon: IconName, tip: &'static str| {
            let selector = format!("{}-{}-{name}", f.target, f.key);
            Button::new(SharedString::from(selector.clone()))
                .debug_selector(move || selector)
                .xsmall()
                .ghost()
                .icon(icon)
                .tooltip(tip)
        };
        let row_id = format!("field-row-{}-{}", f.target, f.key);
        let row_sel = row_id.clone();
        let drop_here = self.field_drop.as_ref().filter(|d| d.target == f.target && d.key == f.key);
        let drop_before = drop_here.is_some_and(|d| !d.after);
        let drop_after = drop_here.is_some_and(|d| d.after);
        let line_color = theme.drag_border;
        let line = || div().absolute().left_0().right_0().h(px(2.)).bg(line_color);

        let payload = DraggedField {
            target: f.target.clone(),
            key: f.key.clone(),
            name: SharedString::from(f.name.clone()),
            grip: Point::default(),
        };
        let move_target = f.target.clone();
        let move_key = f.key.clone();
        let drop_target = f.target.clone();
        let drop_key = f.key.clone();

        h_flex()
            .id(SharedString::from(row_id))
            .debug_selector(move || row_sel)
            .relative()
            .gap_1()
            .px_2()
            .py_1()
            .rounded_sm()
            .border_1()
            .border_color(theme.border)
            .items_center()
            .cursor_grab()
            .on_drag(payload, |dragged, grip, _, cx| {
                cx.new(|_| DraggedField { grip, ..dragged.clone() })
            })
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedField>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                if !inside {
                    if this.field_drop.as_ref().is_some_and(|d| d.target == move_target && d.key == move_key) {
                        this.set_field_drop(None, cx);
                    }
                    return;
                }
                let dragged = event.drag(cx);
                if dragged.target != move_target || dragged.key == move_key {
                    return;
                }
                let after = event.event.position.y >= event.bounds.center().y;
                this.set_field_drop(Some(FieldDrop { target: move_target.clone(), key: move_key.clone(), after }), cx);
            }))
            .on_drop(cx.listener(move |this, dragged: &DraggedField, w, cx| {
                if dragged.target != drop_target {
                    return;
                }
                let after = this
                    .field_drop
                    .as_ref()
                    .filter(|d| d.target == drop_target && d.key == drop_key)
                    .is_some_and(|d| d.after);
                this.handle_field_drop(dragged, &drop_key, after, w, cx);
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().truncate().child(f.name.clone()))
                    .child(div().truncate().text_xs().text_color(theme.muted_foreground).child(format!(
                        "{} · {}",
                        f.key,
                        f.kind.label()
                    ))),
            )
            .child(
                move_button("Up", IconName::ChevronUp, "Move field up")
                    .disabled(index == 0)
                    .on_click(cx.listener(move |this, _, w, cx| this.order(&up, true, w, cx))),
            )
            .child(
                move_button("Down", IconName::ChevronDown, "Move field down")
                    .disabled(index + 1 == total)
                    .on_click(cx.listener(move |this, _, w, cx| this.order(&down, false, w, cx))),
            )
            .child(button("Edit").on_click(
                cx.listener(move |this, _, w, cx| this.edit(edit.target.clone(), Some(edit.clone()), w, cx)),
            ))
            .child(
                Button::new(SharedString::from(format!("{}-{}-Delete…", f.target, f.key)))
                    .debug_selector({
                        let sel = format!("{}-{}-Delete…", f.target, f.key);
                        move || sel
                    })
                    .xsmall()
                    .ghost()
                    .label("Delete…")
                    .on_click(cx.listener(move |this, _, w, cx| this.remove_field(delete.clone(), w, cx))),
            )
            .when(drop_before, |row| row.child(line().top(px(-2.))))
            .when(drop_after, |row| row.child(line().bottom(px(-2.))))
    }
}
