//! Deleting a Codex entry, with a warning and choice when tracked facts are
//! solely about that entry.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::Slug;

use super::super::notes::left_behind;
use super::Workspace;
use crate::binder::BinderRef;

impl Workspace {
    pub(in crate::workspace) fn delete_entity(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.project.entity(&id).map(|e| e.meta().name.clone()) else { return };
        let mut description = "Longhand saves the entry in project history before removing its file.".to_owned();
        if let Some(left) = left_behind(self.project.entity_uses(&id)) {
            description = format!("{description} {left}");
        }
        let sole_facts: Vec<Slug> =
            self.project.facts_solely_about_entity(&id).into_iter().map(|f| f.id.clone()).collect();
        if sole_facts.is_empty() {
            Self::confirm_delete(format!("Delete “{name}”?"), &description, window, cx, move |ws, window, cx| {
                ws.finish_delete_entity(&id, &[], window, cx);
            });
            return;
        }
        let count = sole_facts.len();
        let noun = if count == 1 { "fact is" } else { "facts are" };
        let delete_facts = Rc::new(Cell::new(false));
        let this = cx.entity().downgrade();
        let full_desc = format!(
            "{description} {count} tracked {noun} only about “{name}”. Use Undo in the status bar to restore it."
        );
        window.open_dialog(cx, move |dialog, _, cx| {
            let checked = delete_facts.get();
            let toggle = delete_facts.clone();
            let check_ok = delete_facts.clone();
            let this_ok = this.clone();
            let id_ok = id.clone();
            let facts_ok = sole_facts.clone();
            let muted = cx.theme().muted_foreground;
            dialog
                .title(format!("Delete “{name}”?"))
                .w(px(460.))
                .child(
                    v_flex()
                        .gap_3()
                        .child(div().text_sm().text_color(muted).child(full_desc.clone()))
                        .child(
                            Checkbox::new("delete-entity-sole-facts")
                                .checked(checked)
                                .label(format!(
                                    "Also delete {count} {} only about “{name}” (otherwise leave unlinked in Knowledge Matrix)",
                                    if count == 1 { "fact" } else { "facts" }
                                ))
                                .on_click(move |on: &bool, _, _| toggle.set(*on)),
                        ),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(
                            DialogAction::new().child(
                                Button::new("delete-entity-confirm")
                                    .with_variant(ButtonVariant::Danger)
                                    .label("Delete"),
                            ),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    window.close_dialog(cx);
                    let also_delete = if check_ok.get() { facts_ok.as_slice() } else { &[] };
                    this_ok.update(cx, |ws, cx| ws.finish_delete_entity(&id_ok, also_delete, window, cx)).ok();
                    false
                })
        });
    }

    fn finish_delete_entity(
        &mut self,
        id: &Slug,
        also_delete_facts: &[Slug],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let item = BinderRef::Entity(id.clone());
        let Some(change) = self.commit_before_deleting(&item, cx) else { return };
        if self.is_open(&item) {
            self.close_open(cx);
        }
        match self.project.delete_entity(id) {
            Ok(()) => {
                for fid in also_delete_facts {
                    if let Err(e) = self.project.delete_record::<longhand_core::story::Fact>(fid) {
                        self.report_error(e, cx);
                    }
                }
                self.reopen_sheet(window, cx);
                self.codex_changed(cx);
                self.story_changed(cx);
                self.schedule_commit(cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }
}
