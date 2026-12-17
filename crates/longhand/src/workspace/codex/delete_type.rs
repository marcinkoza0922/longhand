//! Deleting a Codex type, with choices for existing entries (reassign to
//! another type, move to Notes, or delete with the type).

use std::collections::HashSet;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::select::Select;
use gpui_kit::component::{Sizable as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::project::DeleteTypeEntries;

use super::super::Workspace;
use crate::binder::BinderRef;
use crate::sheet::{Choice, choice_state};

impl Workspace {
    pub(in crate::workspace) fn delete_entity_type(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.project.entity_type(&id).map(|t| t.name.clone()) else { return };
        let Some(impact) = self.project.type_deletion_impact(&id) else { return };
        let title = format!("Delete the type “{name}”?");
        let mut extras = Vec::new();
        if !impact.subtypes.is_empty() {
            let n = impact.subtypes.len();
            let word = if n == 1 { "subtype" } else { "subtypes" };
            extras.push(format!("This also removes {n} {word} ({}).", impact.subtypes.join(", ")));
        }
        if impact.template_notes > 0 {
            let word = if impact.template_notes == 1 { "note uses" } else { "notes use" };
            extras.push(format!("{} {word} this type as a template.", impact.template_notes));
        }
        if impact.ref_fields > 0 {
            let word = if impact.ref_fields == 1 { "reference field targets" } else { "reference fields target" };
            extras.push(format!("{} {word} this type.", impact.ref_fields));
        }
        window.blur(cx);
        if impact.entries == 0 {
            let mut detail = "It has no entries. Longhand saves a snapshot in project history first.".to_owned();
            for line in extras {
                detail.push(' ');
                detail.push_str(&line);
            }
            Self::confirm_delete(title, &detail, window, cx, move |ws, window, cx| {
                ws.finish_delete_entity_type(&id, &name, DeleteTypeEntries::Forbid, window, cx);
            });
            return;
        }
        let n = impact.entries;
        let word = if n == 1 { "entry" } else { "entries" };
        let mut excluded: HashSet<Slug> = self.project.entity_type_descendants(&id).into_iter().collect();
        excluded.insert(id.clone());
        let mut choices: Vec<Choice> = self
            .project
            .entity_types()
            .filter(|(other, _)| !excluded.contains(*other))
            .map(|(other, _)| {
                let label = self.project.entity_type_breadcrumb(other);
                Choice::new(format!("Reassign {n} {word} to {label}"), Some(format!("reassign:{other}")))
            })
            .collect();
        let default = choices.first().and_then(|c| c.value.clone()).or_else(|| Some("notes".into()));
        choices.push(Choice::new(format!("Move {n} {word} to Notes"), Some("notes".into())));
        choices.push(Choice::new(format!("Delete {n} {word} with the type"), Some("delete".into())));
        let select = choice_state(choices, default, window, cx);
        let mut detail = format!(
            "“{name}” has {n} {word}. Choose what happens to them. Longhand saves a snapshot in project history first."
        );
        if impact.references > 0 || impact.links > 0 {
            detail.push_str(
                " Reassigning keeps all references and links intact; moving to Notes or deleting leaves them pointing nowhere.",
            );
        }
        for line in extras {
            detail.push(' ');
            detail.push_str(&line);
        }
        let this = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let (this, id, name, select) = (this.clone(), id.clone(), name.clone(), select.clone());
            dialog
                .title(title.clone())
                .w(px(460.))
                .overlay_closable(false)
                .child(
                    v_flex()
                        .gap_2()
                        .child(detail.clone())
                        .child(div().debug_selector(|| "delete-type-strategy".into()).child(Select::new(&select).small())),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(
                            DialogAction::new().child(
                                Button::new("confirm-delete-type")
                                    .debug_selector(|| "confirm-delete-type".into())
                                    .danger()
                                    .label("Delete type"),
                            ),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    let chosen = select.read(cx).selected_value().and_then(Option::as_ref).cloned();
                    let strategy = match chosen.as_deref() {
                        Some("notes") => DeleteTypeEntries::MoveToNotes,
                        Some("delete") => DeleteTypeEntries::Delete,
                        Some(rest) if rest.starts_with("reassign:") => rest
                            .strip_prefix("reassign:")
                            .and_then(|s| Slug::new(s).ok())
                            .map_or(DeleteTypeEntries::MoveToNotes, DeleteTypeEntries::Reassign),
                        _ => DeleteTypeEntries::MoveToNotes,
                    };
                    this.update(cx, |ws, cx| ws.finish_delete_entity_type(&id, &name, strategy, window, cx)).ok();
                    true
                })
        });
    }

    fn finish_delete_entity_type(
        &mut self,
        id: &Slug,
        name: &str,
        strategy: DeleteTypeEntries,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.save_both(cx).is_err() {
            return self.report("Save open documents before deleting this type.".into(), cx);
        }
        let item = BinderRef::EntityType(id.clone());
        let empty = matches!(strategy, DeleteTypeEntries::Forbid);
        let change = if empty {
            let Some(change) = self.commit_before_deleting(&item, cx) else { return };
            Some(change)
        } else {
            if !self.commit_first(&format!("“{name}” wasn't deleted"), cx) {
                return;
            }
            None
        };
        if self.is_open(&item) {
            self.close_open(cx);
        }
        let reassigned_to = match &strategy {
            DeleteTypeEntries::Reassign(target) => Some(target.clone()),
            DeleteTypeEntries::Forbid | DeleteTypeEntries::MoveToNotes | DeleteTypeEntries::Delete => None,
        };
        match self.project.delete_entity_type_with(id, strategy) {
            Ok(outcome) => {
                let gone: Vec<Slug> = outcome
                    .deleted
                    .iter()
                    .cloned()
                    .chain(outcome.moved_to_notes.iter().map(|(eid, _)| eid.clone()))
                    .collect();
                if let Some(BinderRef::Entity(open_id)) = self.pane.target()
                    && gone.contains(open_id)
                {
                    self.close_open(cx);
                }
                if let Some(beside) = &mut self.beside
                    && let Some(BinderRef::Entity(open_id)) = beside.target()
                    && gone.contains(open_id)
                {
                    beside.open = None;
                }
                if !outcome.reassigned.is_empty() {
                    self.reopen_sheet(window, cx);
                }
                self.codex_changed(cx);
                if !outcome.moved_to_notes.is_empty() || reassigned_to.is_some() {
                    self.notes_changed(cx);
                }
                self.refresh_planning(cx);
                self.search_changed(cx);
                if let Some(settings) = &self.novel_settings {
                    let fields = settings.fields.clone();
                    let deleted_id = id.clone();
                    cx.defer(move |cx| {
                        fields.update(cx, |page, cx| {
                            page.on_codex_type_deleted(&deleted_id, reassigned_to.as_ref(), cx);
                        });
                    });
                }
                self.commit(Some(format!("Deleted Codex type {name}")), cx);
                if let Some(change) = change {
                    self.record_change(change, cx);
                }
            }
            Err(e) => self.report_error(e, cx),
        }
    }
}
