//! Deleting a Codex type. Refused while the type still has subtypes or
//! entries, matching Project level deletion in the schema editor.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::project::DeleteTypeEntries;

use super::super::Workspace;
use crate::binder::BinderRef;

impl Workspace {
    pub(in crate::workspace) fn delete_entity_type(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.project.entity_type(&id).map(|t| t.name.clone()) else { return };
        if let Some(reason) = super::super::novel_settings::fields::codex_delete_block_reason(&self.project, &id) {
            let msg = format!("Can't delete “{name}”: {reason}.");
            if let Some(settings) = &self.novel_settings {
                let fields = settings.fields.clone();
                let err = msg.clone();
                cx.defer(move |cx| {
                    fields.update(cx, |page, cx| page.set_error(Some(err), cx));
                });
            }
            self.report(msg.into(), cx);
            return;
        }
        let Some(impact) = self.project.type_deletion_impact(&id) else { return };
        let title = format!("Delete the type “{name}”?");
        let mut detail = "It has no subtypes or entries. Longhand saves a snapshot in project history first.".to_owned();
        if impact.template_notes > 0 {
            let word = if impact.template_notes == 1 { "note uses" } else { "notes use" };
            detail.push_str(&format!(" {} {word} this type as a template.", impact.template_notes));
        }
        if impact.ref_fields > 0 {
            let word = if impact.ref_fields == 1 { "reference field targets" } else { "reference fields target" };
            detail.push_str(&format!(" {} {word} this type.", impact.ref_fields));
        }
        window.blur(cx);
        Self::confirm_delete(title, &detail, window, cx, move |ws, _, cx| {
            ws.finish_delete_entity_type(&id, &name, cx);
        });
    }

    fn finish_delete_entity_type(&mut self, id: &Slug, name: &str, cx: &mut Context<Self>) {
        if self.save_both(cx).is_err() {
            return self.report("Save open documents before deleting this type.".into(), cx);
        }
        let item = BinderRef::EntityType(id.clone());
        let Some(change) = self.commit_before_deleting(&item, cx) else { return };
        if self.is_open(&item) {
            self.close_open(cx);
        }
        match self.project.delete_entity_type_with(id, DeleteTypeEntries::Forbid) {
            Ok(_) => {
                self.codex_changed(cx);
                self.refresh_planning(cx);
                self.search_changed(cx);
                if let Some(settings) = &self.novel_settings {
                    let fields = settings.fields.clone();
                    let deleted_id = id.clone();
                    cx.defer(move |cx| {
                        fields.update(cx, |page, cx| {
                            page.on_codex_type_deleted(&deleted_id, None, cx);
                        });
                    });
                }
                self.commit(Some(format!("Deleted Codex type {name}")), cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }
}
