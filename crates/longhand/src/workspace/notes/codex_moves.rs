//! Moving a note to the Codex and an entry to Notes
//! (`docs/design/sections/notes.md#to-the-codex-and-back`). Each is one
//! commit, after a snapshot of what was there.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::note::NotePath;
use longhand_core::project::EntityUses;
use longhand_core::vcs::history::move_message;

use super::{MoveToCodex, MoveToNotes, Workspace};
use crate::binder::BinderRef;

impl Workspace {
    pub(super) fn on_move_to_codex(&mut self, _: &MoveToCodex, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.target_note(cx) else {
            return self.report("Select a note to move to the Codex.".into(), cx);
        };
        if !self.allow_flatten(&path, cx) { return; }
        let template = self.project.note(&path).and_then(|note| note.meta()?.kind());
        if let Some(kind) = template.filter(|kind| self.project.entity_type(kind).is_some()) {
            return self.move_to_codex(&path, &kind, window, cx);
        }
        let title = format!("Move “{}” to the Codex as…", path.name());
        self.pick_type(title, crate::workspace::create::Choices::Entities, window, cx, move |this, kind, window, cx| {
            this.move_to_codex(&path, &kind, window, cx);
        });
    }

    pub(in crate::workspace) fn move_to_codex(
        &mut self,
        path: &NotePath,
        kind: &Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.allow_flatten(path, cx) { return; }
        let item = BinderRef::Note(path.clone());
        if !self.commit_before_moving(&item, cx) {
            return;
        }
        let Some(change) = self.before_removal(&item, true, cx) else { return };
        let id = match self.project.note_to_codex(path, kind) {
            Ok(id) => id,
            Err(e) => return self.report_error(e, cx),
        };
        if self.is_open(&item) {
            self.close_open(cx);
        }
        self.notice = None;
        self.codex_changed(cx);
        self.open_entity(id.clone(), true, window, cx);
        let target = BinderRef::Entity(id);
        self.finish_change(change, Some(&target), cx);
        let summary = format!("Moved the note “{}” to the Codex", path.name());
        let message = self.history_item(&target).map(|to| move_message(&summary, &path.to_project(), &to.path));
        self.commit_blocking(Some(message.unwrap_or(summary)), cx);
    }

    pub(super) fn on_move_to_notes(&mut self, _: &MoveToNotes, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.target_entity(cx) else {
            return self.report("Select an entry to move to Notes.".into(), cx);
        };
        let Some(name) = self.project.entity(&id).map(|e| e.meta().name.clone()) else { return };
        let folders = self.project.note_folders().into_iter().cloned().map(Some);
        let places: Vec<Option<NotePath>> = std::iter::once(None).chain(folders).collect();
        if places.len() == 1 {
            return self.ask_to_move_to_notes(id, None, window, cx);
        }
        self.pick_folder(format!("Move “{name}” to Notes, in…"), places, window, cx, move |this, folder, window, cx| {
            this.ask_to_move_to_notes(id.clone(), folder, window, cx);
        });
    }

    /// Say what will point nowhere, if anything refers to the entry, then
    /// move it.
    fn ask_to_move_to_notes(
        &mut self,
        id: Slug,
        folder: Option<NotePath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // With the open document's edits, which may refer to it.
        self.save_now(cx);
        let Some(left) = left_behind(self.project.entity_uses(&id)) else {
            return self.move_to_notes(&id, folder.as_ref(), window, cx);
        };
        let Some(name) = self.project.entity(&id).map(|e| e.meta().name.clone()) else { return };
        let this = cx.entity().downgrade();
        // Once the picker that led here has closed: closing it closes
        // whichever dialog is on top.
        window.defer(cx, move |window, cx| {
            window.open_alert_dialog(cx, move |alert, _, _| {
                let (this, id, folder) = (this.clone(), id.clone(), folder.clone());
                alert
                    .confirm()
                    .title(format!("Move “{name}” to Notes?"))
                    .description(format!(
                        "{left} A note isn't linked, and nothing can refer to it. Moving it back to the Codex \
                         restores them."
                    ))
                    .ok_text("Move")
                    .on_ok(move |_, window, cx| {
                        // Gone with its window.
                        this.update(cx, |this, cx| this.move_to_notes(&id, folder.as_ref(), window, cx)).ok();
                        true
                    })
            });
        });
    }

    pub(in crate::workspace) fn move_to_notes(
        &mut self,
        id: &Slug,
        folder: Option<&NotePath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let item = BinderRef::Entity(id.clone());
        if !self.commit_before_moving(&item, cx) {
            return;
        }
        let name = self.title_of(&item).unwrap_or_else(|| id.to_string());
        let Some(change) = self.before_removal(&item, true, cx) else { return };
        let from = self.history_item(&item);
        let path = match self.project.entity_to_note(id, folder) {
            Ok(path) => path,
            Err(e) => return self.report_error(e, cx),
        };
        if self.is_open(&item) {
            self.close_open(cx);
        }
        self.notice = None;
        self.codex_changed(cx);
        self.open_note(path.clone(), true, window, cx);
        let summary = format!("Moved “{name}” from the Codex to Notes");
        let message = from.map(|doc| move_message(&summary, &doc.path, &path.to_project()));
        self.finish_change(change, Some(&BinderRef::Note(path)), cx);
        self.commit_blocking(Some(message.unwrap_or(summary)), cx);
    }

    /// Save and commit what is there, before `item` is moved between Notes
    /// and the Codex. `false`, with a report, if that can't be done.
    fn commit_before_moving(&mut self, item: &BinderRef, cx: &mut Context<Self>) -> bool {
        let name = self.title_of(item).unwrap_or_else(|| item.id().to_string());
        if !self.save_to_delete(item, cx) {
            self.report(format!("“{name}” wasn't moved: it has edits that can't be saved.").into(), cx);
            return false;
        }
        self.commit_first(&format!("“{name}” wasn't moved"), cx)
    }
}

/// What refers to an entry that goes away, as a sentence; `None` if nothing
/// does.
pub(in crate::workspace) fn left_behind(uses: EntityUses) -> Option<String> {
    let count = |n: usize, one: &str, many: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {many}")),
    };
    let references = count(uses.references, "reference", "references");
    let links = count(uses.links, "scene linked to it by hand", "scenes linked to it by hand");
    let what: Vec<String> = references.into_iter().chain(links).collect();
    let kept = if uses.references + uses.links == 1 { "is left as it is" } else { "are left as they are" };
    (!what.is_empty()).then(|| format!("It has {}, which {kept} and will point nowhere.", what.join(" and ")))
}
