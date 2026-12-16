//! "Move to group…": putting an entry in one of its type's groups, or in a
//! new one (`docs/design/sections/codex.md`, "Groups").

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::GroupDef;

use super::{Doc, MoveToGroup, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picked, Picker, PickerItem};

impl Workspace {
    /// "Move to group…": pick one of the type's groups, or none, or make one.
    pub(super) fn on_move_to_group(&mut self, _: &MoveToGroup, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.target_entity(cx) else {
            return self.report("Select an entry to move to a group.".into(), cx);
        };
        let Some(meta) = self.project.entity(&id).map(|e| e.meta().clone()) else { return };
        let Some(ty) = self.project.entity_type(&meta.kind) else { return };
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
        Picker::open_or_create(
            format!("Move “{}” to group…", meta.name),
            items,
            "New group",
            move |picked, window, cx| {
                let moved = this.update(cx, |ws, cx| {
                    let group = match picked {
                        Picked::Item(ix) => groups.get(ix).cloned(),
                        Picked::New(name) => ws.create_group(&meta.kind, &name, window, cx).map(Some),
                    };
                    if let Some(group) = group {
                        ws.move_to_group(&id, group, cx);
                    }
                });
                moved.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Add a group to an entry type, after its others.
    fn create_group(&mut self, kind: &Slug, name: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<Slug> {
        let editing = self.is_open(&BinderRef::EntityType(kind.clone()));
        if editing && !self.save_to_leave(cx) {
            self.report("The type has edits that can't be saved.".into(), cx);
            return None;
        }
        let mut ty = self.project.entity_type(kind)?.clone();
        // The group it has now is left out of the list.
        if let Some(group) = ty.groups.iter().find(|g| g.name.to_lowercase() == name.to_lowercase()) {
            return Some(group.id.clone());
        }
        let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("group").expect("valid"));
        let id = Slug::unique(base, |id| ty.groups.iter().any(|g| &g.id == id));
        ty.groups.push(GroupDef::new(id.clone(), name));
        if let Err(e) = self.project.save_entity_type(kind, ty) {
            self.report_error(e, cx);
            return None;
        }
        if editing {
            self.reopen(false, window, cx);
        }
        Some(id)
    }

    pub(super) fn move_to_group(&mut self, id: &Slug, group: Option<Slug>, cx: &mut Context<Self>) {
        self.save_now(cx);
        let Some(change) = self.before_move(&BinderRef::Entity(id.clone()), cx) else { return };
        let Some(entity) = self.project.entity(id) else { return };
        let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
        meta.group = group.map(|g| g.to_string());
        if let Err(e) = self.project.save_entity(meta, &prose) {
            return self.report_error(e, cx);
        }
        if let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|open| &open.doc)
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
        self.record_change(change, cx);
    }
}
