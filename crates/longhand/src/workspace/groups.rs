//! Changing an entry's Codex type or subtype ("Change type…"), or creating a
//! new subtype under the entry's parent family (`docs/design/sections/codex.md`).

use gpui_kit::*;
use longhand_core::Slug;

use super::{MoveToGroup, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picked, Picker, PickerItem};

impl Workspace {
    /// "Change type…": pick another Codex type or subtype (family members first),
    /// or create a new subtype under the entry's root type.
    pub(super) fn on_move_to_group(&mut self, _: &MoveToGroup, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.target_entity(cx) else {
            return self.report("Select an entry to change its type.".into(), cx);
        };
        let Some(meta) = self.project.entity(&id).map(|e| e.meta().clone()) else { return };
        let root = self.project.entity_type_root(&meta.kind);
        let types: Vec<Slug> = self
            .project
            .entity_types_in_tree_order(Some(&meta.kind))
            .into_iter()
            .filter(|t| t != &meta.kind)
            .collect();
        let items: Vec<PickerItem> = types
            .iter()
            .map(|tid| {
                let icon = crate::assets::type_icon(self.project.entity_type_effective_icon(tid));
                PickerItem::new(self.project.entity_type_breadcrumb(tid)).icon(icon)
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            format!("Change type of “{}”…", meta.name),
            items,
            "New subtype",
            move |picked, window, cx| {
                let moved = this.update(cx, |ws, cx| {
                    let target = match picked {
                        Picked::Item(ix) => types.get(ix).cloned(),
                        Picked::New(name) => ws.create_subtype_for_move(&root, &name, cx),
                    };
                    if let Some(target) = target {
                        ws.move_to_type(&id, target, window, cx);
                    }
                });
                moved.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    fn create_subtype_for_move(&mut self, parent: &Slug, name: &str, cx: &mut Context<Self>) -> Option<Slug> {
        let trimmed = name.trim();
        if let Some((existing, _)) = self
            .project
            .entity_type_children(Some(parent))
            .into_iter()
            .find(|(_, ty)| ty.name.trim().eq_ignore_ascii_case(trimmed))
        {
            return Some(existing.clone());
        }
        match self.project.create_entity_subtype(Some(parent), trimmed) {
            Ok(id) => Some(id),
            Err(e) => {
                self.report_error(e, cx);
                None
            }
        }
    }

    pub(super) fn move_to_type(
        &mut self,
        id: &Slug,
        new_kind: Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_now(cx);
        let target = BinderRef::Entity(id.clone());
        let Some(change) = self.before_file_move(&target, cx) else { return };
        if let Err(e) = self.project.change_entity_type(id, &new_kind) {
            return self.report_error(e, cx);
        }
        // Reopen the sheet if this entry is open so its fields and header
        // immediately reflect the new type/subtype's schema.
        if self.pane.target() == Some(&target) {
            self.close_open(cx);
            self.open_entity(id.clone(), false, window, cx);
        }
        if let Some(beside) = &self.beside
            && beside.target() == Some(&target)
        {
            self.beside = None;
            self.open_to_side(target.clone(), window, cx);
        }
        self.codex_changed(cx);
        self.select_in_binder(&target, cx);
        self.schedule_commit(cx);
        self.finish_change(change, Some(&target), cx);
    }
}
