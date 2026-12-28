//! Check both the saved page and live text before saving for a destructive action.

use gpui_kit::*;
use longhand_core::note::{Note, NotePath, web::COPY_OBSERVATIONS};

use super::{Doc, NoteDoc, Workspace};

impl Workspace {
    pub(in crate::workspace) fn blocks_flatten(&self, path: &NotePath, cx: &App) -> bool {
        if self.project.note(path).is_some_and(Note::has_web_block) {
            return true;
        }
        self.panes()
            .filter_map(|pane| pane.open.as_ref())
            .any(|open| {
                if open.note_path() != Some(path) {
                    return false;
                }
                let Doc::Note(NoteDoc::Text(editor)) = &open.doc else {
                    return false;
                };
                let body = editor.read(cx);
                body.repairing_page
                    || body.page_base.as_ref().is_some_and(Note::has_web_block)
                    || Note::parse(path, &body.text(cx)).has_web_block()
            })
    }

    pub(super) fn allow_flatten(&mut self, path: &NotePath, cx: &mut Context<Self>) -> bool {
        if self.blocks_flatten(path, cx) {
            self.report(COPY_OBSERVATIONS.into(), cx);
            return false;
        }
        true
    }
}
