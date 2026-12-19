//! Right-pane editors for the Codex root and individual Codex entity types
//! (type details, inherited/own fields and deletion).

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::entity::EntityType;
use longhand_core::{Project, Slug};

use super::{Page, SchemaNode};
use crate::type_editor::TypeEditor;

/// Why a Codex type cannot currently be deleted, or `None` if it can.
pub(in crate::workspace) fn codex_delete_block_reason(p: &Project, id: &Slug) -> Option<String> {
    let subtypes = p.entity_type_children(Some(id)).len();
    if subtypes > 0 {
        return Some(format!(
            "Delete or move its {subtypes} {} first",
            if subtypes == 1 { "subtype" } else { "subtypes" }
        ));
    }
    let entries = p.entities_in_subtree(id).len();
    if entries > 0 {
        return Some(format!(
            "Delete or move its {entries} {} first",
            if entries == 1 { "entry" } else { "entries" }
        ));
    }
    None
}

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
                        .debug_selector(|| "type-details-modal".into())
                        .max_h(max_h)
                        .pr_3()
                        .child(editor.clone())
                        .overflow_y_scrollbar()
                        .id("type-details-scroll"),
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
        let new_id = ws.update(cx, |ws, cx| {
            if ws.project.entity_type(id) != Some(before) {
                return Err("This type changed. Cancel and reopen it.".into());
            }
            ws.save_both(cx)?;
            ws.save_schema(id, ty, window, cx)
        })?;
        if new_id != *id {
            self.on_codex_type_renamed(id, &new_id, cx);
        }
        self.error = None;
        cx.notify();
        Ok(())
    }

    pub(super) fn toggle_show_when_empty(
        &mut self,
        id: &Slug,
        show: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let res = ws.update(cx, |ws, cx| {
            ws.save_both(cx)?;
            let mut ty = ws.project.entity_type(id).ok_or("This type was removed.")?.clone();
            ty.show_when_empty = Some(show);
            ws.save_schema(id, ty, window, cx).map(|_| ())
        });
        self.error = res.err();
        cx.notify();
    }

    pub(super) fn toggle_inherited_field(
        &mut self,
        id: &Slug,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let res = ws.update(cx, |ws, cx| {
            ws.save_both(cx)?;
            let mut ty = ws.project.entity_type(id).ok_or("This type was removed.")?.clone();
            if let Some(pos) = ty.disabled_fields.iter().position(|k| k == key) {
                ty.disabled_fields.remove(pos);
            } else {
                ty.disabled_fields.push(key.to_owned());
            }
            ws.save_schema(id, ty, window, cx).map(|_| ())
        });
        self.error = res.err();
        cx.notify();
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
            .child("Shape the types in your Codex. Add types and subtypes, drag types in the tree to reparent them, or select a type to edit its fields.");

        let mut list = v_flex().gap_1().child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground)
                .child("TYPES"),
        );
        let roots = p.entity_type_children(None);
        for (id, ty) in &roots {
            let entries = p.entities_in_subtree(id).len();
            let subtypes = p.entity_type_descendants(id).len();
            let fields = ty.fields.len();
            let mut parts = vec![format!("codex/{}/", ty.plural)];
            if subtypes > 0 {
                parts.push(format!("{subtypes} {}", if subtypes == 1 { "subtype" } else { "subtypes" }));
            }
            parts.push(format!("{entries} {}", if entries == 1 { "entry" } else { "entries" }));
            parts.push(format!("{fields} {}", if fields == 1 { "field" } else { "fields" }));
            let meta = parts.join(" · ");
            let id_sel = (*id).clone();
            let id_vis = (*id).clone();
            let id_del = (*id).clone();
            let shown_when_empty = ty.is_shown_when_empty(id);
            let block = codex_delete_block_reason(p, id);
            let icon = crate::assets::type_icon(p.entity_type_effective_icon(id));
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
                    .child(Icon::empty().path(icon).small().text_color(codex_color))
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
                        Checkbox::new(SharedString::from(format!("codex-root-visible-{id}")))
                            .debug_selector(move || format!("codex-root-visible-{id_vis}"))
                            .checked(shown_when_empty)
                            .label("Show when empty")
                            .on_click({
                                let id_vis = (*id).clone();
                                cx.listener(move |this, on: &bool, w, cx| {
                                    this.toggle_show_when_empty(&id_vis, *on, w, cx);
                                })
                            }),
                    )
                    .child(
                        Button::new(SharedString::from(format!("codex-root-delete-{id}")))
                            .xsmall()
                            .danger()
                            .label("Delete")
                            .disabled(block.is_some())
                            .tooltip(block.unwrap_or_else(|| "Delete this type".into()))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if let Some(ws) = this.workspace.upgrade() {
                                    ws.update(cx, |ws, cx| ws.delete_entity_type(id_del.clone(), w, cx));
                                }
                            })),
                    ),
            );
        }
        if roots.is_empty() {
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
    }

    pub(super) fn render_codex_type(&self, id: &Slug, p: &Project, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let [_, codex_color] = crate::theme::section_colors(cx);
        let Some(ty) = p.entity_type(id) else {
            return self.render_codex_root(p, cx);
        };

        let entries = p.entities_in_subtree(id).len();
        let usage = match entries {
            0 => "No entries yet".to_owned(),
            1 => "1 entry".to_owned(),
            n => format!("{n} entries"),
        };
        let meta = match ty.parent.as_ref().and_then(|pid| p.entity_type(pid)) {
            Some(parent) => format!("Subtype of {} · codex/types/{id}.toml · {usage}", parent.name),
            None => format!("codex/types/{id}.toml · {usage}"),
        };
        let icon = crate::assets::type_icon(p.entity_type_effective_icon(id));
        let id_vis = id.clone();
        let id_del = id.clone();
        let shown_when_empty = ty.is_shown_when_empty(id);
        let block = codex_delete_block_reason(p, id);
        let del_selector = format!("delete-type-{id}");
        let header = v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(Icon::empty().path(icon).small().text_color(codex_color))
                    .child(div().text_base().font_semibold().child(ty.name.clone()))
                    .child(div().text_xs().text_color(theme.muted_foreground).child(meta)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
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
                        Button::new(SharedString::from(del_selector.clone()))
                            .debug_selector(move || del_selector)
                            .xsmall()
                            .danger()
                            .label("Delete")
                            .disabled(block.is_some())
                            .tooltip(block.unwrap_or_else(|| "Delete this type".into()))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if let Some(ws) = this.workspace.upgrade() {
                                    ws.update(cx, |ws, cx| ws.delete_entity_type(id_del.clone(), w, cx));
                                }
                            })),
                    )
                    .child(
                        Checkbox::new("codex-type-show-when-empty")
                            .debug_selector(|| "codex-type-show-when-empty".into())
                            .checked(shown_when_empty)
                            .label("Show in binder when empty")
                            .on_click(cx.listener(move |this, on: &bool, w, cx| {
                                this.toggle_show_when_empty(&id_vis, *on, w, cx);
                            })),
                    ),
            );

        v_flex()
            .gap_3()
            .child(header)
            .child(self.render_codex_field_list(id, format!("{} fields", ty.name), p, cx))
    }
}
