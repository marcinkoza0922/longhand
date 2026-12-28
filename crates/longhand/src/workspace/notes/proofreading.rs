//! Load and save a note's local spelling and grammar decisions.
use super::*;

impl Workspace {
    pub(super) fn ignore_note(
        &mut self,
        editor: &Entity<SceneEditor>,
        issue: &longhand_core::language::Diagnostic,
        quote: &str,
        revision: &str,
        cx: &mut Context<Self>,
    ) {
        self.save_now(cx);
        let Some(path) = self.pane.open.as_ref().and_then(|o| o.note_path()).cloned() else {
            return;
        };
        let body = editor.read(cx);
        if longhand_core::story::stale::prose_hash(body.text_str()) != revision
            || !body.diagnostics().contains(issue)
        {
            return;
        }
        let mut notes = body.annotations().clone();
        if !notes.ignore(
            &longhand_core::review::TextSlot::Notes,
            body.text_str(),
            issue,
            quote,
        ) {
            return;
        }
        if let Err(e) = self.project.save_note_decisions(&path, &notes) {
            return self.report_error(e, cx);
        }
        editor.update(cx, |e, cx| e.set_ignored(notes.ignored().to_vec(), cx));
        self.schedule_commit(cx);
    }

    pub(super) fn load_note_decisions(
        &mut self,
        path: &NotePath,
        doc: &NoteDoc,
        cx: &mut Context<Self>,
    ) {
        match self.project.note_decisions(path) {
            Ok(notes) => {
                let editor = match doc {
                    NoteDoc::Text(editor) => editor.clone(),
                    NoteDoc::Fields { sheet, .. } => sheet.read(cx).body().clone(),
                };
                editor.update(cx, |e, cx| e.set_ignored(notes.ignored().to_vec(), cx));
            }
            Err(e) => self.report_error(e, cx),
        }
    }
}
