//! Capture ideas and selected prose in one Inbox without leaving the page.

use std::rc::Rc;

use gpui_kit::component::input::TextareaState;
use gpui_kit::*;
use longhand_core::note::NotePath;
use longhand_core::stats;

use super::Workspace;
use crate::binder::BinderRef;
use crate::workspace::prompt::PromptBox;

actions!(workspace, [QuickNote, SendSelectionToNotes]);

/// Keeping the input also keeps its edits on Escape or clicking away.
pub(in crate::workspace) struct Draft {
    input: Entity<TextareaState>,
    heading: String,
}

impl Workspace {
    pub(in crate::workspace) fn note_heading(&self, cx: &App) -> String {
        let day = stats::local_date(self.writing.clock.now(cx), &self.writing.tz);
        match self.open_document_id() {
            Some(id) => format!("{day} — {}", self.document_title(id)),
            None => day.to_string(),
        }
    }

    pub(super) fn on_quick_note(&mut self, _: &QuickNote, window: &mut Window, cx: &mut Context<Self>) {
        if self.quick_draft.as_ref().is_none_or(|draft| draft.input.read(cx).value().is_empty()) {
            self.quick_draft = Some(Draft {
                input: cx.new(|cx| TextareaState::new(window, cx).auto_grow(4, 12)),
                heading: self.note_heading(cx),
            });
        }
        let Some(Draft { input, heading }) = &self.quick_draft else { return };
        let input = input.clone();
        let heading = heading.clone();
        self.ask(
            PromptBox::Text(input.clone()),
            "Quick note".into(),
            format!("Inbox · {heading}").into(),
            "Save",
            Rc::new(move |this, text, window, cx| {
                this.append_inbox(&heading, &text, window, cx)?;
                this.quick_draft = None;
                Ok(())
            }),
            window,
            cx,
        );
        // Resume at the end, so the next keystroke keeps the draft.
        input.update(cx, |input, cx| {
            let end = input.text().len();
            input.set_selected_range(end..end, cx);
        });
    }

    pub(super) fn on_send_selection(&mut self, _: &SendSelectionToNotes, window: &mut Window, cx: &mut Context<Self>) {
        if !self.prose_selection(window, cx).nonblank {
            return self.report("Select prose to send to the Inbox.".into(), cx);
        }
        let Some(editor) = self.prose_editor(cx) else { return };
        let text = editor.read(cx).text(cx);
        let selection = text.get(editor.read(cx).passage_range(cx)).unwrap_or_default();
        if let Err(e) = self.append_inbox(&self.note_heading(cx), selection, window, cx) {
            self.report(e.into(), cx);
        }
    }

    pub(in crate::workspace) fn append_inbox(
        &mut self,
        heading: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if text.trim().is_empty() {
            return Err("Enter or select some text for the Inbox.".into());
        }
        let path = self
            .project
            .notes()
            .find(|(p, _)| p.as_str().eq_ignore_ascii_case("Inbox.md"))
            .map_or_else(|| NotePath::new("Inbox.md").expect("a valid note name"), |(p, _)| p.clone());
        let item = BinderRef::Note(path.clone());
        if self.is_beside(&item) {
            return self
                .in_other_pane(cx, |this, cx| this.append_inbox(heading, text, window, cx))
                .expect("Inbox is beside the active document");
        }
        let open = self.is_open(&item);
        if open && !self.save_to_leave(cx) {
            return Err("The Inbox has edits that can't be saved.".into());
        }
        if self.project.note(&path).is_none() {
            let file = self.project.note_file(&path);
            if file.is_symlink() || file.exists() || file.parent().is_some_and(|p| p.is_symlink()) {
                return Err("Inbox.md already exists and couldn't be opened as a note.".into());
            }
            self.project.create_note(None, "Inbox", None).map_err(|e| e.to_string())?;
        }
        let note = self.project.note(&path).ok_or("Couldn't open Inbox.md.")?;
        let meta = note.meta().cloned();
        let prose = note.prose();
        let end = prose.len();
        let gap = if prose.is_empty() || prose.ends_with("\n\n") {
            ""
        } else if prose.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let entry = format!("{gap}## {heading}\n\n{}\n", text.trim_end_matches('\n'));
        self.project.save_note(&path, meta.as_ref(), &format!("{prose}{entry}")).map_err(|e| e.to_string())?;
        if open && let Some(editor) = self.prose_editor(cx) {
            let edit = (end..end, String::new(), entry);
            editor.update(cx, |editor, cx| editor.replace_matches(&[edit], window, cx));
        }
        self.notes_changed(cx);
        self.report_info("Added to Inbox".into(), None, cx);
        Ok(())
    }
}
