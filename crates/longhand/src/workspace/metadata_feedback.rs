//! Send accepted metadata to connected planning views and the inspector.

use gpui_kit::*;
use longhand_core::scene::DocumentMeta;

use super::{Doc, Workspace};
use crate::inspector::InspectorTab;
use crate::metadata_feedback::Changes;

impl Workspace {
    pub(super) fn document_meta_edited(&mut self, meta: &DocumentMeta, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_document_metadata(std::iter::once(meta), None, window, cx);
    }

    pub(super) fn edit_document_metadata<'a>(
        &mut self,
        edits: impl IntoIterator<Item = &'a DocumentMeta>,
        planning_origin: Option<EntityId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut changes = Changes::default();
        let mut updated = false;
        let mut inspector_dirty = planning_origin.is_some();
        for meta in edits {
            let before = self.pane.pending_meta.get(&meta.id)
                .or_else(|| self.project.document(&meta.id).map(|scene| scene.meta()));
            let Some(before) = before.filter(|before| *before != meta) else { continue };
            inspector_dirty |= before.time != meta.time || before.pov != meta.pov;
            changes.add(before, meta);
            self.pane.pending_meta.insert(meta.id.clone(), meta.clone());
            updated = true;
        }
        if !updated {
            return;
        }
        self.inspector_dirty |= inspector_dirty;
        if self.manuscript().is_some() {
            self.refresh_open_view(cx);
        }
        if !changes.is_empty() {
            self.cue_connected_metadata(changes, planning_origin, window, cx);
        }
        self.schedule_save(window, cx);
    }

    fn cue_connected_metadata(&self, mut changes: Changes, origin: Option<EntityId>, window: &Window, cx: &mut Context<Self>) {
        if let Some(doc) = self.manuscript().filter(|doc| Some(doc.entity_id()) != origin) {
            doc.cue_metadata(changes.clone(), cx);
        }
        self.reflect_peer_metadata(&changes, origin, cx);
        let [_, inspector_visible] = self.sidebars(window);
        if origin.is_some() && inspector_visible && self.inspector.read(cx).tab() == InspectorTab::Details
            && let Some(scene) = self.inspected_document()
        {
            changes.restrict(|id, _| id == &scene);
            self.inspector.update(cx, |inspector, cx| inspector.cue_metadata(changes, window, cx));
        }
    }

    fn reflect_peer_metadata(&self, changes: &Changes, origin: Option<EntityId>, cx: &mut App) {
        if !self.shows_both() {
            return;
        }
        let Some(open) = self.beside.as_ref().filter(|pane| pane.is_saved()).and_then(|pane| pane.open.as_ref())
            else { return };
        let Doc::Manuscript(doc) = &open.doc else { return };
        if Some(doc.entity_id()) == origin || !doc.can_reflect_peer_metadata(cx) {
            return;
        }
        // Preserve the peer's selection, scroll anchor and editor. Only the
        // discrete fields can travel ahead of the usual save-driven refresh.
        let pending = self.pane.pending_meta.values().filter_map(|edited| {
            let mut shown = self.project.document(&edited.id)?.meta().clone();
            shown.status = edited.status;
            shown.pov.clone_from(&edited.pov);
            shown.threads.clone_from(&edited.threads);
            shown.location.clone_from(&edited.location);
            shown.time.clone_from(&edited.time);
            shown.goal_words = edited.goal_words;
            Some((edited.id.clone(), shown))
        }).collect();
        doc.project_changed(&self.project, &pending, &self.planning, &open.target, cx);
        doc.cue_metadata(changes.clone(), cx);
    }
}
