//! Modal field dialog wiring, saving and impact-reviewed field changes/removal.

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter, DialogId};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::Select;
use gpui_kit::component::{Sizable as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::fields::Field;
use longhand_core::project::FieldCopies;

use super::Page;
use super::field_dialog::FieldEditor;
use crate::sheet::{Choice, choice_state};

pub(super) enum ChangeOutcome {
    Applied,
    Confirming,
}

impl Page {
    pub(super) fn edit(&mut self, target: String, original: Option<Field>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let (parent_title, types, levels, fact_categories) = {
            let p = &ws.read(cx).project;
            let parent_title = self.target_title(&target, p);
            let mut types = vec![Choice::new("Any entry", None)];
            types.extend(p.entity_types().map(|(id, t)| Choice::new(t.name.clone(), Some(id.to_string()))));
            let mut levels = vec![Choice::new("Any section", None)];
            levels.extend(p.levels().field_types().map(|l| Choice::new(l.name.clone(), Some(l.id.to_string()))));
            let mut fact_categories = vec![Choice::new("Other / uncategorized facts", None)];
            fact_categories.extend(
                p.predicates().categories().into_iter().map(|(k, label)| Choice::new(label, Some(k))),
            );
            (parent_title, types, levels, fact_categories)
        };
        let title = if original.is_some() {
            format!("Edit field — {parent_title}")
        } else {
            format!("New field — {parent_title}")
        };
        let editor = cx.new(|cx| {
            FieldEditor::new(
                self.workspace.clone(),
                target,
                original.clone(),
                types,
                levels,
                fact_categories,
                window,
                cx,
            )
        });
        let editor_for_dialog = editor.clone();
        let page = cx.entity().downgrade();
        let first = Cell::new(true);
        self.error = None;
        let dialog_id = window.open_dialog(cx, move |dialog, window, cx| {
            let editor = editor_for_dialog.clone();
            if first.replace(false) {
                editor.update(cx, |ed, cx| ed.focus(window, cx));
            }
            let max_h = (window.viewport_size().height * 0.72).min(px(560.));
            let (page_ok, editor_ok) = (page.clone(), editor.clone());
            let mut footer = DialogFooter::new();
            if let Some(orig) = original.clone() {
                let (page_rm, editor_rm) = (page.clone(), editor.clone());
                footer = footer
                    .child(
                        Button::new("remove-editing-field")
                            .debug_selector(|| "remove-editing-field".into())
                            .danger()
                            .label("Delete…")
                            .on_click(move |_, window, cx| {
                                let dialog_id = editor_rm.read(cx).dialog;
                                let weak_editor = editor_rm.downgrade();
                                let res = page_rm.update(cx, |page, cx| {
                                    page.change(Some(orig.clone()), None, dialog_id, Some(weak_editor), window, cx)
                                });
                                match res {
                                    Ok(Ok(ChangeOutcome::Applied)) => {
                                        if let Some(id) = dialog_id {
                                            window.close_dialog_by_id(id, cx);
                                        }
                                    }
                                    Ok(Ok(ChangeOutcome::Confirming)) | Err(_) => {}
                                    Ok(Err(e)) => editor_rm.update(cx, |ed, cx| ed.set_error(Some(e), cx)),
                                }
                            }),
                    )
                    .child(div().flex_1());
            }
            footer = footer
                .child(
                    DialogClose::new()
                        .trigger(|button| button.debug_selector(|| "cancel-field".into()).label("Cancel")),
                )
                .child(
                    DialogAction::new().child(
                        Button::new("save-field")
                            .debug_selector(|| "save-field".into())
                            .primary()
                            .label("Save field"),
                    ),
                );
            dialog
                .title(title.clone())
                .w(px(520.))
                .child(
                    div()
                        .debug_selector(|| "field-editor-modal".into())
                        .max_h(max_h)
                        .pr_3()
                        .child(editor.clone())
                        .overflow_y_scrollbar()
                        .id("field-editor-scroll"),
                )
                .footer(footer)
                .on_ok(move |_, window, cx| {
                    let (orig, parsed, dialog_id) =
                        editor_ok.read_with(cx, |ed, cx| (ed.original.clone(), ed.value(cx), ed.dialog));
                    let field = match parsed {
                        Ok(field) => field,
                        Err(e) => {
                            editor_ok.update(cx, |ed, cx| ed.set_error(Some(e), cx));
                            return false;
                        }
                    };
                    let weak_editor = editor_ok.downgrade();
                    match page_ok.update(cx, |page, cx| {
                        page.change(orig, Some(field), dialog_id, Some(weak_editor), window, cx)
                    }) {
                        Ok(Ok(ChangeOutcome::Applied)) => true,
                        Ok(Ok(ChangeOutcome::Confirming)) => false,
                        Ok(Err(e)) => {
                            editor_ok.update(cx, |ed, cx| ed.set_error(Some(e), cx));
                            false
                        }
                        Err(_) => true,
                    }
                })
        });
        editor.update(cx, |ed, _| ed.dialog = Some(dialog_id));
    }

    pub(super) fn remove_field(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        self.error = self.change(Some(field), None, None, None, window, cx).err();
        cx.notify();
    }

    pub(super) fn apply(
        &mut self,
        before: &[Field],
        fields: Vec<Field>,
        checkpoint: bool,
        copies: Option<&FieldCopies>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.error = self.apply_result(before, fields, checkpoint, copies, window, cx).err();
        cx.notify();
    }

    fn apply_result(
        &mut self,
        before: &[Field],
        fields: Vec<Field>,
        checkpoint: bool,
        copies: Option<&FieldCopies>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let ws = self.workspace.upgrade().ok_or("Project closed.")?;
        ws.update(cx, |ws, cx| {
            ws.save_both(cx)?;
            if self.definitions(&ws.project) != before {
                return Err("The fields changed. Reopen this page and try again.".to_owned());
            }
            if checkpoint && !ws.commit_first("The fields weren't changed", cx) {
                return Err("Could not save the previous fields in History.".into());
            }
            if let Some(copies) = copies {
                ws.project.copy_field_answers(copies).map_err(|e| e.to_string())?;
            }
            if let Some(id) = self.codex_id() {
                let mut ty = ws.project.entity_type(&id).ok_or("This type was removed.")?.clone();
                ty.fields = fields
                    .into_iter()
                    .map(|field| {
                        // Preserve explicit names even when they match the default label.
                        if let Some(def) = ty.fields.iter().find(|d| d.key == field.key)
                            && def.field(&field.target) == field
                        {
                            return def.clone();
                        }
                        field.into()
                    })
                    .collect();
                ws.save_schema(&id, ty, window, cx)?;
            } else {
                ws.project.set_fields(fields).map_err(|e| e.to_string())?;
                ws.structure_changed(cx);
                ws.refresh_planning(cx);
                ws.search_changed(cx);
            }
            if checkpoint {
                ws.commit(Some("Change schema fields".into()), cx);
            }
            Ok(())
        })?;
        self.error = None;
        cx.notify();
        Ok(())
    }

    pub(super) fn change(
        &mut self,
        old: Option<Field>,
        next: Option<Field>,
        modal: Option<DialogId>,
        editor: Option<WeakEntity<FieldEditor>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<ChangeOutcome, String> {
        let ws = self.workspace.upgrade().ok_or("Project closed.")?;
        let p = &ws.read(cx).project;
        let before = self.definitions(p);
        let mut fields = before.clone();
        if let Some(field) = &next {
            let checked = match self.codex_id() {
                Some(id) => field.check_settings(p, Some(&id)),
                None => field.check_definition(p),
            };
            checked.map_err(|e| e.to_string())?;
        }
        let Some(old) = old else {
            fields.extend(next);
            self.apply_result(&before, fields, false, None, window, cx)?;
            return Ok(ChangeOutcome::Applied);
        };
        let Some(i) = fields.iter().position(|f| f == &old) else {
            return Err("This field has changed. Cancel and reopen it.".into());
        };
        let removal = next.is_none();
        let review = next.as_ref().is_none_or(|f| {
            f.kind != old.kind
                || f.to != old.to
                || f.multiple != old.multiple
                || f.min != old.min
                || f.max != old.max
                || old.options.iter().any(|o| !f.options.contains(o))
        });
        fields.remove(i);
        if let Some(field) = next {
            fields.insert(i, field);
        }
        let uses = p.field_uses(&old);
        let views = p.views_using_field(&old);
        let field_id = crate::manuscript::model::custom::id(&old);
        let filtered = ws.read(cx).planning.filters.custom.contains_key(&field_id);
        if !review || (uses.is_empty() && views.is_empty() && !removal && !filtered) {
            self.apply_result(&before, fields, false, None, window, cx)?;
            return Ok(ChangeOutcome::Applied);
        }
        let action = if removal { "Delete" } else { "Change" };
        let title = format!("{action} “{}”?", old.name);
        let copies = if removal {
            fields.iter().filter_map(|f| p.field_copies(&old, f)).collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let mut detail = if removal {
            format!("{} answers remain in the files under “{}” for recovery.", uses.len(), old.key)
        } else {
            format!(
                "{} answers. Compatible answers stay available. Others remain under “{}” for recovery.",
                uses.len(),
                old.key
            )
        };
        if !views.is_empty() {
            detail.push_str(&format!(" Used in views · {}.", views.join(", ")));
        }
        if filtered {
            detail.push_str(" This field is in an active filter.");
        }
        let destination = (!copies.is_empty()).then(|| {
            detail.push_str(" You can also copy compatible answers to an empty field on the same item.");
            let mut choices = vec![Choice::new("Keep for recovery only", None)];
            choices.extend(copies.iter().map(|plan| {
                let field = plan.destination();
                Choice::new(
                    format!("Copy {} to {} · {}", plan.count(), field.name, field.key),
                    Some(field.key.clone()),
                )
            }));
            choice_state(choices, None, window, cx)
        });
        detail.push_str(&format!(" The current project will be saved in History first.\n\n{}", uses.join("\n")));
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, before, fields) = (this.clone(), before.clone(), fields.clone());
            let (copies, destination, editor) = (copies.clone(), destination.clone(), editor.clone());
            alert
                .confirm()
                .title(title.clone())
                .ok_text(action)
                .description(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .max_h(px(230.))
                                .pr_3()
                                .child(detail.clone())
                                .overflow_y_scrollbar()
                                .id("field-impact"),
                        )
                        .children(destination.as_ref().map(|choice| Select::new(choice).small())),
                )
                .on_ok(move |_, window, cx| {
                    let key = destination
                        .as_ref()
                        .and_then(|state| state.read(cx).selected_value())
                        .and_then(Option::as_ref);
                    let plan = key.and_then(|key| copies.iter().find(|c| c.destination().key == *key));
                    let result = this.update(cx, |this, cx| {
                        this.apply_result(&before, fields.clone(), true, plan, window, cx)
                    });
                    match result {
                        Ok(Ok(())) => {
                            if let Some(id) = modal {
                                window.close_dialog_by_id(id, cx);
                            }
                        }
                        Ok(Err(e)) => {
                            if let Some(ed) = editor.as_ref().and_then(WeakEntity::upgrade) {
                                ed.update(cx, |ed, cx| ed.set_error(Some(e), cx));
                            } else {
                                this.update(cx, |this, cx| this.set_error(Some(e), cx)).ok();
                            }
                        }
                        Err(_) => {}
                    }
                    true
                })
        });
        Ok(ChangeOutcome::Confirming)
    }
}
