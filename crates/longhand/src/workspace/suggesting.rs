//! Bind a typing session to its source and save only its feedback.

use gpui_kit::*;
use longhand_core::review::{Document, Target};
use crate::editor::ProseEditor;
use crate::manuscript::ManuscriptDoc;
use super::{Doc, Workspace};

actions!(workspace, [Suggesting]);

impl Workspace {
    pub(super) fn suggesting_source(&self, cx: &App) -> Option<(Document, Entity<ProseEditor>)> {
        if self.in_reading_mode() { return None; }
        if let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|open| &open.doc) {
            let sheet = sheet.read(cx);
            return Some((Document::Entry(sheet.id().clone()), sheet.body().clone()));
        }
        if let Some(Doc::Manuscript(ManuscriptDoc::Reading(view))) = self.pane.open.as_ref().map(|open| &open.doc) {
            let view = view.read(cx);
            let editor = view.toolbar_editor()?;
            let (id, _) = view.mounted_editors().find(|(_, mounted)| *mounted == &editor)?;
            return Some((Document::Scene(id.clone()), editor));
        }
        self.annotated_document(cx).map(|(id, editor)| (Document::Scene(id), editor))
    }

    pub(super) fn on_suggesting(&mut self, _: &Suggesting, window: &mut Window, cx: &mut Context<Self>) {
        let Some((doc, editor)) = self.suggesting_source(cx).filter(|(_, e)| e.read(cx).can_suggest()) else {
            return self.report("Open a scene or edit an entry’s Notes to suggest changes.".into(), cx);
        };
        if !self.flush_typed(&editor, true, cx) { return; }
        if !editor.read(cx).suggesting() && matches!(doc, Document::Scene(_)) && !self.pane.is_saved() {
            self.save_now(cx);
            if !self.pane.is_saved() { return; }
        }
        if let Document::Scene(id) = &doc
            && let Some(Doc::Manuscript(ManuscriptDoc::Reading(view))) = self.pane.open.as_ref().map(|open| &open.doc)
        {
            view.update(cx, |view, cx| view.activate_document(id, cx));
        }
        let session = (!editor.read(cx).suggesting()).then(|| (doc, cx.weak_entity()));
        editor.update(cx, |editor, cx| {
            editor.toolbar_motion.toggle(session.is_none(), window, cx);
            editor.set_suggesting(session, cx);
            editor.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn flush_typed(&mut self, editor: &Entity<ProseEditor>, finish: bool, cx: &mut Context<Self>) -> bool {
        let Some(change) = editor.read(cx).typed_change(finish, cx) else { return true };
        if let Some(saved) = &change.saved
            && saved.replacement.as_deref() == Some(&change.replacement) && saved.body == change.reason.trim()
        {
            editor.update(cx, |editor, cx| editor.saved_draft(Ok(Some(saved.clone())), finish, cx));
            return true;
        }
        let result = self.project.save_typed_suggestion(
            &change.target, &change.base, change.saved.as_ref(), &change.replacement, &change.reason,
        ).map_err(|error| error.to_string());
        let ok = result.is_ok();
        editor.update(cx, |editor, cx| {
            editor.saved_draft(result, finish, cx);
            if ok && let Target::Scene(id, _) = &change.target {
                editor.set_annotations(self.project.annotations(id), cx);
            }
        });
        if ok {
            self.review_changed(cx);
            self.inspector_dirty = true;
            self.schedule_commit(cx);
        }
        ok
    }

    pub(super) fn flush_typing(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(open) = &self.pane.open else { return true };
        if let Doc::Manuscript(doc) = &open.doc {
            doc.finish_edits(cx);
        }
        let editors = if let Doc::Manuscript(ManuscriptDoc::Reading(view)) = &open.doc {
            view.read(cx).mounted_editors().map(|(_, editor)| editor.clone()).collect()
        } else {
            open.prose(cx).into_iter().collect::<Vec<_>>()
        };
        editors.iter().all(|editor| self.flush_typed(editor, true, cx))
    }
}
