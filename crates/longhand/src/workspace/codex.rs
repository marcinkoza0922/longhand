//! The Codex in the workspace: entity sheets and entity types
//! (`docs/design/file-formats/entity-sheets.md`). The inspector, which shows
//! entities beside the prose, is `inspector`.

use std::collections::HashMap;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::Provenance;
use longhand_core::story::RecordKind;

use super::notes::left_behind;
use super::{
    Doc, EditEntityType, MarkConfirmed, MoveToGroup, NewEntity, NewEntityType, OpenDoc, Workspace,
};
use crate::binder::{BinderRef, CODEX};
use crate::picker::{Picker, PickerItem};
use crate::sheet::{EntitySheet, EntitySheetEvent};
use crate::type_editor::{TypeEditor, TypeEditorEvent, TypeUsage};

impl Workspace {
    // ---- Opening --------------------------------------------------------

    pub(super) fn open_entity(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::Entity(id.clone());
        if self.is_open(&target) {
            return;
        }
        let again = id.clone();
        if !self.may_open(move |this, window, cx| this.open_entity(again, focus, window, cx), window, cx) {
            return;
        }
        if self.resume(&target, focus, window, cx) {
            return;
        }
        let Some(entity) = self.project.entity(&id) else { return };
        let (meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
        let ty = self.project.entity_type(&meta.kind).cloned();
        let (cards, view, links) = (self.cards.clone(), self.view_mode, self.links(Some(id.clone())));
        let checker = self.checker.clone();
        let sheet = cx.new(|cx| {
            let sheet = EntitySheet::new(meta, &prose, ty, cards, view, window, cx);
            sheet.body().update(cx, |body, cx| {
                body.set_links(Some(links), cx);
                body.set_checker(checker, cx);
            });
            sheet
        });
        let subscription = cx.subscribe_in(&sheet, window, |this, _, event, window, cx| match event {
            EntitySheetEvent::Changed => this.schedule_save(window, cx),
            EntitySheetEvent::SelectionChanged => cx.notify(),
            EntitySheetEvent::OpenEntity(id) => this.open_entity(id.clone(), true, window, cx),
            EntitySheetEvent::AddToDictionary(word) => this.add_to_dictionary(word, cx),
            EntitySheetEvent::MarkUpToDate(id) => {
                this.mark_up_to_date(longhand_core::story::RecordRef::Entity(id.clone()), cx)
            }
        });
        self.restore_cursor(&target, &sheet.read(cx).body().clone(), window, cx);
        if focus {
            sheet.update(cx, |sheet, cx| sheet.focus(window, cx));
        }
        self.set_open(OpenDoc { target, doc: Doc::Entity(sheet), _subscription: subscription }, cx);
    }

    pub(super) fn open_entity_type(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = BinderRef::EntityType(id.clone());
        if self.is_open(&target) {
            if focus {
                self.on_focus_editor(&super::FocusEditor, window, cx);
            }
            return;
        }
        let again = id.clone();
        if !self.may_open(move |this, window, cx| this.open_entity_type(again, focus, window, cx), window, cx) {
            return;
        }
        let Some(ty) = self.project.entity_type(&id).cloned() else { return };
        let usage = self.type_usage(&id);
        let types = self.type_names();
        let editor = cx.new(|cx| {
            let mut editor = TypeEditor::new(id, ty, usage, window, cx);
            editor.set_types(types, cx);
            editor
        });
        let subscription = cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            TypeEditorEvent::Changed => this.schedule_save(window, cx),
        });
        if focus {
            editor.update(cx, |editor, cx| editor.focus(window, cx));
        }
        self.set_open(OpenDoc { target, doc: Doc::Type(editor), _subscription: subscription }, cx);
    }

    /// How many sheets use a type, and each group they name.
    pub(super) fn type_usage(&self, id: &Slug) -> TypeUsage {
        let entities = self.project.entities_of(id);
        let mut groups = HashMap::new();
        for group in entities.iter().filter_map(|e| e.meta().group.clone()) {
            *groups.entry(group).or_default() += 1;
        }
        TypeUsage { entities: entities.len(), groups }
    }

    /// Entity types as `(id, name)`, for reference targets.
    pub(super) fn type_names(&self) -> Vec<(Slug, String)> {
        self.project.entity_types().map(|(id, ty)| (id.clone(), ty.name.clone())).collect()
    }

    /// Open the entity sheet again from the project, after a change made
    /// outside it (an id refactor) left its form out of date.
    fn reopen_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(BinderRef::Entity(id)) = self.open.as_ref().map(|open| open.target.clone()) else { return };
        let cursor = self.prose_editor(cx).map_or(0, |editor| editor.read(cx).cursor(cx));
        self.close_open(cx);
        if self.project.entity(&id).is_some() {
            self.open_entity(id, false, window, cx);
            if let Some(editor) = self.prose_editor(cx) {
                editor.update(cx, |editor, cx| editor.set_cursor(cursor, window, cx));
            }
        }
    }

    /// The entity the Codex actions apply to: the binder's selection, or
    /// the open sheet.
    pub(super) fn target_entity(&self, cx: &App) -> Option<Slug> {
        match self.target(cx) {
            Some(BinderRef::Entity(id)) => Some(id),
            _ => match self.open.as_ref().map(|open| &open.target) {
                Some(BinderRef::Entity(id)) => Some(id.clone()),
                _ => None,
            },
        }
    }

    /// The entity type the Codex actions apply to.
    fn target_type(&self, cx: &App) -> Option<Slug> {
        let of_entity = |id: &Slug| self.project.entity(id).map(|e| e.meta().kind.clone());
        match self.target(cx) {
            Some(BinderRef::EntityType(id) | BinderRef::EntityGroup { kind: id, .. }) => Some(id),
            Some(BinderRef::Entity(id)) => of_entity(&id),
            _ => match self.open.as_ref().map(|open| &open.target) {
                Some(BinderRef::Entity(id)) => of_entity(id),
                Some(BinderRef::EntityType(id)) => Some(id.clone()),
                _ => None,
            },
        }
    }

    /// The group a new entity goes in: the binder's selected one, or the
    /// selected entity's.
    fn target_group(&self, cx: &App) -> Option<Slug> {
        let target = self.target(cx)?;
        if let BinderRef::EntityGroup { group, .. } = target {
            return Some(group);
        }
        let BinderRef::Entity(id) = target else { return None };
        let meta = self.project.entity(&id)?.meta();
        Some(self.project.entity_type(&meta.kind)?.group_of(meta)?.id.clone())
    }

    // ---- Creating -------------------------------------------------------

    pub(super) fn on_new_entity(&mut self, _: &NewEntity, window: &mut Window, cx: &mut Context<Self>) {
        // On the Codex's own row, any type, whatever is open: that is the way
        // to the types that aren't listed while they are empty.
        let on_codex = self.binder.read(cx).selected_item().is_some_and(|item| item.id == CODEX.id());
        if let Some(kind) = self.target_type(cx).filter(|_| !on_codex) {
            return self.ask_entity_name(kind, self.target_group(cx), window, cx);
        }
        // Nothing says which type: ask.
        let (types, items): (Vec<Slug>, Vec<PickerItem>) = self
            .project
            .entity_types()
            .map(|(id, ty)| (id.clone(), PickerItem::new(ty.name.clone())))
            .unzip();
        if types.is_empty() {
            return self.report("Create a type first (New type…).".into(), cx);
        }
        let this = cx.entity().downgrade();
        Picker::open(
            "New entry of type…",
            items,
            move |ix, window, cx| {
                let Some(kind) = types.get(ix).cloned() else { return };
                this.update(cx, |ws, cx| ws.ask_entity_name(kind, None, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    fn ask_entity_name(&mut self, kind: Slug, group: Option<Slug>, window: &mut Window, cx: &mut Context<Self>) {
        let type_name = self.project.entity_type(&kind).map_or(kind.to_string(), |t| t.name.to_lowercase());
        let title = format!("New {type_name}");
        self.prompt(title, "Name", String::new(), "Create", move |this, name, window, cx| {
            let id = this.project.create_entity_in(&kind, group.as_ref(), name.trim()).map_err(|e| e.to_string())?;
            this.codex_changed(cx);
            this.schedule_commit(cx);
            this.open_entity(id, false, window, cx);
            // After the dialog has closed and put focus back.
            cx.spawn_in(window, async move |this, cx| {
                this.update_in(cx, |this, window, cx| {
                    if let Some(Doc::Entity(sheet)) = this.open.as_ref().map(|open| &open.doc) {
                        sheet.update(cx, |sheet, cx| sheet.focus(window, cx));
                    }
                })
                .ok();
            })
            .detach();
            Ok(())
        }, window, cx);
    }

    pub(super) fn on_new_entity_type(&mut self, _: &NewEntityType, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Name, singular (for example “Ship” or “Spell”)";
        self.prompt("New type", detail, String::new(), "Create", |this, name, window, cx| {
            let id = this.project.create_entity_type(name.trim()).map_err(|e| e.to_string())?;
            this.codex_changed(cx);
            this.schedule_commit(cx);
            this.open_entity_type(id, false, window, cx);
            cx.spawn_in(window, async move |this, cx| {
                this.update_in(cx, |this, window, cx| this.on_focus_editor(&super::FocusEditor, window, cx)).ok();
            })
            .detach();
            Ok(())
        }, window, cx);
    }

    pub(super) fn on_edit_entity_type(&mut self, _: &EditEntityType, window: &mut Window, cx: &mut Context<Self>) {
        match self.target_type(cx) {
            Some(kind) => self.open_entity_type(kind, true, window, cx),
            None => self.report("Select an entry or a type in the Codex.".into(), cx),
        }
    }

    // ---- Changing -------------------------------------------------------

    pub(super) fn on_mark_confirmed(&mut self, _: &MarkConfirmed, _: &mut Window, cx: &mut Context<Self>) {
        match self.target(cx) {
            Some(BinderRef::Event(id)) => return self.mark_record_reviewed(RecordKind::Event, id, cx),
            Some(BinderRef::Fact(id)) => return self.mark_record_reviewed(RecordKind::Fact, id, cx),
            Some(BinderRef::Thread(id)) => return self.mark_record_reviewed(RecordKind::Thread, id, cx),
            _ => {}
        }
        let Some(id) = self.target_entity(cx) else {
            return self.report("Select an entry, event, fact or thread to mark as reviewed.".into(), cx);
        };
        let Some(current) = self.project.entity(&id).map(|e| e.meta().provenance) else { return };
        if current != Provenance::Agent {
            return self.report(format!("Nothing to review: {}.", current.label().to_lowercase()).into(), cx);
        }
        self.save_now(cx);
        match self.project.set_entity_provenance(&id, Provenance::Confirmed) {
            Ok(()) => {
                if let Some(Doc::Entity(sheet)) = self.open.as_ref().map(|open| &open.doc)
                    && sheet.read(cx).id() == &id
                {
                    sheet.update(cx, |sheet, cx| sheet.set_provenance(Provenance::Confirmed, cx));
                }
                self.notice = None;
                self.inspector_dirty = true;
                self.schedule_commit(cx);
                cx.notify();
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// "Move to group…": pick one of the type's groups, or none.
    pub(super) fn on_move_to_group(&mut self, _: &MoveToGroup, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.target_entity(cx) else {
            return self.report("Select an entry to move to a group.".into(), cx);
        };
        let Some(meta) = self.project.entity(&id).map(|e| e.meta().clone()) else { return };
        let Some(ty) = self.project.entity_type(&meta.kind) else { return };
        if ty.groups.is_empty() {
            let message = format!("The type {} has no groups. Add some in its editor (Edit type).", ty.name);
            return self.report(message.into(), cx);
        }
        let current = ty.group_of(&meta).map(|g| g.id.clone());
        let (mut groups, mut items): (Vec<Option<Slug>>, Vec<PickerItem>) = (ty.groups.iter())
            .filter(|g| Some(&g.id) != current.as_ref())
            .map(|g| (Some(g.id.clone()), PickerItem::new(g.name.clone())))
            .unzip();
        if meta.group.is_some() {
            groups.push(None);
            items.push(PickerItem::new("No group"));
        }
        let this = cx.entity().downgrade();
        Picker::open(
            format!("Move “{}” to group…", meta.name),
            items,
            move |ix, _, cx| {
                let Some(group) = groups.get(ix).cloned() else { return };
                this.update(cx, |ws, cx| ws.move_to_group(&id, group, cx)).ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    pub(super) fn move_to_group(&mut self, id: &Slug, group: Option<Slug>, cx: &mut Context<Self>) {
        self.save_now(cx);
        let Some(entity) = self.project.entity(id) else { return };
        let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
        meta.group = group.map(|g| g.to_string());
        if let Err(e) = self.project.save_entity(meta, &prose) {
            return self.report_error(e, cx);
        }
        if let Some(Doc::Entity(sheet)) = self.open.as_ref().map(|open| &open.doc)
            && sheet.read(cx).id() == id
            && let Some(meta) = self.project.entity(id).map(|e| e.meta().clone())
        {
            sheet.update(cx, |sheet, cx| {
                sheet.set_group(meta.group, cx);
                sheet.set_provenance(meta.provenance, cx);
            });
        }
        self.codex_changed(cx);
        self.select_in_binder(&BinderRef::Entity(id.clone()), cx);
        self.schedule_commit(cx);
    }

    pub(super) fn rename_entity(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        // An open sheet has the name field; editing it there keeps one
        // source of truth.
        if let Some(Doc::Entity(sheet)) = self.open.as_ref().map(|open| &open.doc)
            && sheet.read(cx).id() == &id
        {
            return sheet.update(cx, |sheet, cx| sheet.focus_name(window, cx));
        }
        let Some(name) = self.project.entity(&id).map(|e| e.meta().name.clone()) else { return };
        self.prompt("Rename entry", "Name", name, "Rename", move |this, name, _, cx| {
            let name = name.trim();
            if name.is_empty() {
                return Err("An entry needs a name.".into());
            }
            let entity = this.project.entity(&id).ok_or("The entry no longer exists.")?;
            let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
            meta.name = name.to_owned();
            this.project.save_entity(meta, &prose).map_err(|e| e.to_string())?;
            this.codex_changed(cx);
            this.schedule_commit(cx);
            Ok(())
        }, window, cx);
    }

    pub(super) fn change_entity_id(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Entry ID (lowercase letters, digits and hyphens; also the file name). \
                      Scenes and entries that refer to it are updated.";
        self.prompt("Change entry ID", detail, id.to_string(), "Change ID", move |this, new, window, cx| {
            let new = Slug::new(new.trim()).map_err(|e| e.to_string())?;
            this.save_now(cx);
            this.project.change_entity_id(&id, &new).map_err(|e| e.to_string())?;
            if let Some(open) = &mut this.open
                && open.target == BinderRef::Entity(id.clone())
            {
                open.target = BinderRef::Entity(new.clone());
            }
            this.kept.follow(|item| (item == &BinderRef::Entity(id.clone())).then(|| BinderRef::Entity(new.clone())));
            // References in the open sheet's form changed on disk.
            this.reopen_sheet(window, cx);
            this.codex_changed(cx);
            this.select_in_binder(&BinderRef::Entity(new), cx);
            this.schedule_commit(cx);
            Ok(())
        }, window, cx);
    }

    pub(super) fn change_entity_type_id(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "Type ID (lowercase letters, digits and hyphens; also the file name). \
                      Its entries are updated.";
        self.prompt("Change type ID", detail, id.to_string(), "Change ID", move |this, new, window, cx| {
            let new = Slug::new(new.trim()).map_err(|e| e.to_string())?;
            this.save_now(cx);
            this.project.change_entity_type_id(&id, &new).map_err(|e| e.to_string())?;
            if let Some(open) = &mut this.open
                && open.target == BinderRef::EntityType(id.clone())
            {
                open.target = BinderRef::EntityType(new.clone());
                if let Doc::Type(editor) = &open.doc {
                    editor.update(cx, |editor, cx| editor.set_id(new.clone(), cx));
                }
            }
            this.reopen_sheet(window, cx);
            this.codex_changed(cx);
            this.select_in_binder(&BinderRef::EntityType(new), cx);
            this.schedule_commit(cx);
            Ok(())
        }, window, cx);
    }

    // ---- Deleting -------------------------------------------------------

    pub(super) fn delete_entity(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.project.entity(&id).map(|e| e.meta().name.clone()) else { return };
        let mut description = "Its file is removed from the project folder. A snapshot is committed first, \
                               so it stays in the project's history and can be restored."
            .to_owned();
        if let Some(left) = left_behind(self.project.entity_uses(&id)) {
            description = format!("{description} {left}");
        }
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, id) = (this.clone(), id.clone());
            alert
                .confirm()
                .title(format!("Delete “{name}”?"))
                .description(description.clone())
                .ok_text("Delete")
                .on_ok(move |_, window, cx| {
                    this.update(cx, |this, cx| {
                        let item = BinderRef::Entity(id.clone());
                        if !this.commit_before_deleting(&item, cx) {
                            return;
                        }
                        if this.is_open(&item) {
                            this.close_open(cx);
                        }
                        match this.project.delete_entity(&id) {
                            Ok(()) => {
                                this.reopen_sheet(window, cx);
                                this.codex_changed(cx);
                                this.schedule_commit(cx);
                            }
                            Err(e) => this.report_error(e, cx),
                        }
                    })
                    .ok();
                    true
                })
        });
    }

    pub(super) fn delete_entity_type(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.project.entity_type(&id).map(|t| t.name.clone()) else { return };
        let count = self.project.entities_of(&id).len();
        if count > 0 {
            let plural = if count == 1 { "entry" } else { "entries" };
            return self.report(format!("“{name}” still has {count} {plural}; delete them first.").into(), cx);
        }
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, id) = (this.clone(), id.clone());
            alert
                .confirm()
                .title(format!("Delete the type “{name}”?"))
                .description("It has no entries. A snapshot is committed first, so it can be restored.")
                .ok_text("Delete")
                .on_ok(move |_, _, cx| {
                    this.update(cx, |this, cx| {
                        let item = BinderRef::EntityType(id.clone());
                        if !this.commit_before_deleting(&item, cx) {
                            return;
                        }
                        if this.is_open(&item) {
                            this.close_open(cx);
                        }
                        match this.project.delete_entity_type(&id) {
                            Ok(()) => {
                                this.codex_changed(cx);
                                this.schedule_commit(cx);
                            }
                            Err(e) => this.report_error(e, cx),
                        }
                    })
                    .ok();
                    true
                })
        });
    }
}
