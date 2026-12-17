//! Right-pane editors for the Codex root and individual Codex entity types
//! (type details, groups, ID changes, deletion and live sheet preview).

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::entity::EntityType;
use longhand_core::{Project, Slug};

use super::{Page, SchemaNode, preview};
use crate::type_editor::TypeEditor;

impl Page {
    pub(in crate::workspace) fn edit_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let Some(id) = self.codex_id() else { return };
        let Some(ty) = ws.read(cx).project.entity_type(&id).cloned() else { return };
        let usage = ws.read(cx).type_usage(&id);
        let title = format!("Type details — {}", ty.name);
        let editor = cx.new(|cx| TypeEditor::new(id.clone(), ty.clone(), usage, window, cx));
        let page = cx.entity().downgrade();
        let first = Cell::new(true);
        self.error = None;
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                editor.update(cx, |e, cx| e.focus(window, cx));
            }
            let max_h = (window.viewport_size().height * 0.72).min(px(560.));
            let (page_ok, editor_ok, id_ok, before_ok) = (page.clone(), editor.clone(), id.clone(), ty.clone());
            dialog
                .title(title.clone())
                .w(px(560.))
                .child(
                    div()
                        .id("type-details-scroll")
                        .debug_selector(|| "type-details-modal".into())
                        .max_h(max_h)
                        .overflow_y_scroll()
                        .child(editor.clone()),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new()
                                .trigger(|button| button.debug_selector(|| "cancel-type".into()).label("Cancel")),
                        )
                        .child(
                            DialogAction::new().child(
                                Button::new("save-type")
                                    .debug_selector(|| "save-type".into())
                                    .primary()
                                    .label("Save type"),
                            ),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    let next = match editor_ok.read(cx).entity_type(cx) {
                        Ok(next) => next,
                        Err(e) => {
                            editor_ok.update(cx, |ed, cx| ed.set_error(Some(e), cx));
                            return false;
                        }
                    };
                    match page_ok.update(cx, |page, cx| page.save_details(&id_ok, &before_ok, next, window, cx)) {
                        Ok(Ok(())) => true,
                        Ok(Err(e)) => {
                            editor_ok.update(cx, |ed, cx| ed.set_error(Some(e), cx));
                            false
                        }
                        Err(_) => true,
                    }
                })
        });
    }

    fn save_details(
        &mut self,
        id: &Slug,
        before: &EntityType,
        ty: EntityType,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let ws = self.workspace.upgrade().ok_or("Project closed.")?;
        ws.update(cx, |ws, cx| {
            if ws.project.entity_type(id) != Some(before) {
                return Err("This type changed. Cancel and reopen it.".into());
            }
            ws.save_both(cx)?;
            ws.save_schema(id, ty, window, cx)
        })?;
        self.error = None;
        cx.notify();
        Ok(())
    }

    pub(super) fn render_codex_root(&self, p: &Project, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let [_, codex_color] = crate::theme::section_colors(cx);
        let header = h_flex()
            .gap_2()
            .items_center()
            .child(div().flex_1().text_base().font_semibold().child("Codex"))
            .child(
                Button::new("codex-root-new-type")
                    .xsmall()
                    .outline()
                    .icon(IconName::Plus)
                    .label("New type…")
                    .on_click(cx.listener(|this, _, w, cx| {
                        if let Some(ws) = this.workspace.upgrade() {
                            ws.update(cx, |ws, cx| ws.new_schema_type(w, cx));
                        }
                    })),
            );

        let intro = div()
            .text_sm()
            .text_color(theme.muted_foreground)
            .child("Shape the types in your Codex. Add new types, edit fields and groups, or delete any type — including the defaults.");

        let mut list = v_flex().gap_1().child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground)
                .child("TYPES"),
        );
        let mut any = false;
        for (id, ty) in p.entity_types() {
            any = true;
            let entries = p.entities_of(id).len();
            let fields = ty.fields.len();
            let meta = format!(
                "codex/{}/ · {} {} · {} {}",
                ty.plural,
                entries,
                if entries == 1 { "entry" } else { "entries" },
                fields,
                if fields == 1 { "field" } else { "fields" },
            );
            let id_sel = id.clone();
            let id_del = id.clone();
            list = list.child(
                h_flex()
                    .id(SharedString::from(format!("codex-root-row-{id}")))
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme.border)
                    .items_center()
                    .child(Icon::empty().path(crate::assets::type_icon(ty.icon.as_deref())).small().text_color(codex_color))
                    .child(
                        v_flex()
                            .id(SharedString::from(format!("codex-root-select-{id}")))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_node(SchemaNode::CodexType(id_sel.clone()), cx);
                            }))
                            .child(div().text_sm().font_semibold().truncate().child(ty.name.clone()))
                            .child(div().text_xs().text_color(theme.muted_foreground).truncate().child(meta)),
                    )
                    .child(
                        Button::new(SharedString::from(format!("codex-root-delete-{id}")))
                            .xsmall()
                            .outline()
                            .label("Delete…")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if let Some(ws) = this.workspace.upgrade() {
                                    ws.update(cx, |ws, cx| ws.delete_entity_type(id_del.clone(), w, cx));
                                }
                            })),
                    ),
            );
        }
        if !any {
            list = list.child(
                div()
                    .p_3()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("No Codex types yet. Choose New type… to create your first one."),
            );
        }

        v_flex()
            .gap_3()
            .child(header)
            .child(intro)
            .child(list)
            .child(preview::codex_root_preview(p, cx))
    }

    pub(super) fn render_codex_type(&self, id: &Slug, p: &Project, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let [_, codex_color] = crate::theme::section_colors(cx);
        let Some(ty) = p.entity_type(id) else {
            return self.render_codex_root(p, cx);
        };
        let target = format!("codex:{id}");
        let fields = self.definitions_for(&target, p);

        let entries = p.entities_of(id).len();
        let usage = match entries {
            0 => "No entries yet".to_owned(),
            1 => "1 entry".to_owned(),
            n => format!("{n} entries"),
        };
        let id_cid = id.clone();
        let id_del = id.clone();
        let del_selector = format!("delete-type-{id}");
        let header = v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(Icon::empty().path(crate::assets::type_icon(ty.icon.as_deref())).small().text_color(codex_color))
                    .child(div().text_base().font_semibold().child(ty.name.clone()))
                    .child(div().text_xs().text_color(theme.muted_foreground).child(format!(
                        "codex/types/{id}.toml · {usage}"
                    ))),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .flex_wrap()
                    .child(
                        Button::new("schema-details")
                            .debug_selector(|| "schema-details".into())
                            .xsmall()
                            .outline()
                            .label("Type details…")
                            .on_click(cx.listener(|this, _, w, cx| this.edit_details(w, cx))),
                    )
                    .child(
                        Button::new("schema-change-id")
                            .xsmall()
                            .outline()
                            .label("Change ID…")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if let Some(ws) = this.workspace.upgrade() {
                                    ws.update(cx, |ws, cx| ws.change_entity_type_id(id_cid.clone(), w, cx));
                                }
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(del_selector.clone()))
                            .debug_selector(move || del_selector)
                            .xsmall()
                            .outline()
                            .label("Delete type…")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if let Some(ws) = this.workspace.upgrade() {
                                    ws.update(cx, |ws, cx| ws.delete_entity_type(id_del.clone(), w, cx));
                                }
                            })),
                    ),
            );

        let groups_summary = if ty.groups.is_empty() {
            "No groups. Open Type details… to add groups.".to_owned()
        } else {
            let names: Vec<&str> = ty.groups.iter().map(|g| g.name.as_str()).collect();
            format!("Groups: {}", names.join(" · "))
        };

        v_flex()
            .gap_3()
            .child(header)
            .child(div().text_xs().text_color(theme.muted_foreground).child(groups_summary))
            .child(self.render_field_list(target, format!("{} fields", ty.name), p, cx))
            .child(preview::codex_type_preview(ty, &fields, cx))
    }
}
