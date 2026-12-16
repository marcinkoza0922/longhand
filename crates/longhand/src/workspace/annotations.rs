//! Annotation commands that need the workspace
//! (`docs/design/file-formats/annotations.md`, "In the app"): the ones
//! that ask for text (a comment, a reply, a replacement: several lines,
//! `Workspace::prompt_text`) and the inspector's requests (jump to one,
//! place an orphan at the selection, delete). The rest live in the editor
//! (`editor/annotations.rs`).

use gpui_kit::*;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};

use super::{Doc, Workspace};
use crate::binder::BinderRef;
use crate::editor::SceneEditor;
use crate::editor::annotations::{AddComment, AddSuggestion, ReplyToComment, excerpt};
use crate::inspector::{AnnotationList, AnnotationRequest};

/// How much of the annotated text a prompt quotes.
const QUOTE_CHARS: usize = 60;

impl Workspace {
    /// The open scene's editor: the only one that takes annotations.
    pub(super) fn annotated_editor(&self) -> Option<Entity<SceneEditor>> {
        match &self.pane.open.as_ref()?.doc {
            Doc::Scene(editor) => Some(editor.clone()),
            Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Type(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Threads(_)
            | Doc::Findings(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => None,
        }
    }

    /// The open scene's editor, or a note in the status bar.
    fn editor_for_annotations(&mut self, cx: &mut Context<Self>) -> Option<Entity<SceneEditor>> {
        let editor = self.annotated_editor();
        if editor.is_none() {
            self.report("Comments and suggestions belong to scenes: open a scene first.".into(), cx);
        }
        editor
    }

    /// The editor's annotations changed (not its text): they need saving,
    /// and the inspector lists them.
    pub(super) fn editor_annotations_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inspector_dirty = true;
        self.review_dirty = true;
        self.schedule_save(window, cx);
    }

    /// The open scene's annotations for the inspector, live from its editor.
    pub(super) fn annotation_list(&self, cx: &App) -> Option<AnnotationList> {
        let editor = self.annotated_editor()?.read(cx);
        Some(AnnotationList::new(editor.annotations(), &editor.text(cx)).with_passes(&self.pass_infos()))
    }

    pub(super) fn on_add_comment(&mut self, _: &AddComment, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_for_annotations(cx) else { return };
        let Some(range) = editor.read(cx).annotation_range(cx) else {
            return self.report("Select the text to comment on.".into(), cx);
        };
        let Some(quote) = editor.read(cx).text(cx).get(range.clone()).map(|t| excerpt(t, QUOTE_CHARS)) else { return };
        self.prompt_text("Add a comment", format!("On “{quote}”"), String::new(), "Comment", move |_, body, _, cx| {
            let body = body.trim();
            if body.is_empty() {
                return Err("A comment needs some text.".into());
            }
            let mut comment = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
            comment.body = body.to_owned();
            editor.update(cx, |editor, cx| editor.add_annotation(comment, Some(range.clone()), cx));
            Ok(())
        }, window, cx);
    }

    pub(super) fn on_add_suggestion(&mut self, _: &AddSuggestion, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_for_annotations(cx) else { return };
        let Some(range) = editor.read(cx).annotation_range(cx) else {
            return self.report("Select the text to suggest a replacement for.".into(), cx);
        };
        let Some(quote) = editor.read(cx).text(cx).get(range.clone()).map(str::to_owned) else { return };
        let detail = format!("Replace “{}” with", excerpt(&quote, QUOTE_CHARS));
        self.prompt_text("Suggest a replacement", detail, quote.clone(), "Suggest", move |_, replacement, _, cx| {
            if replacement == quote {
                return Err("The replacement is the same as the text.".into());
            }
            let mut suggestion = Annotation::new(Kind::Suggestion, AUTHOR_HUMAN);
            suggestion.replacement = Some(replacement);
            editor.update(cx, |editor, cx| editor.add_annotation(suggestion, Some(range.clone()), cx));
            Ok(())
        }, window, cx);
    }

    pub(super) fn on_reply_to_comment(&mut self, _: &ReplyToComment, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_for_annotations(cx) else { return };
        let Some(thread) = editor.read(cx).comment_for_reply(cx) else {
            return self.report("Put the cursor in a comment to reply to it.".into(), cx);
        };
        let first = editor.read(cx).annotations().get(&thread).map(|a| a.body.clone()).unwrap_or_default();
        let detail = format!("Reply to “{}”", excerpt(&first, QUOTE_CHARS));
        self.prompt_text("Reply", detail, String::new(), "Reply", move |_, body, _, cx| {
            let body = body.trim();
            if body.is_empty() {
                return Err("A reply needs some text.".into());
            }
            let mut reply = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
            reply.body = body.to_owned();
            reply.reply_to = Some(thread.clone());
            editor.update(cx, |editor, cx| editor.add_annotation(reply, None, cx));
            Ok(())
        }, window, cx);
    }

    /// Show an annotation in the editor, with its card.
    pub(super) fn jump_to_annotation(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_for_annotations(cx) else { return };
        self.leave_place(cx);
        let placed = editor.update(cx, |editor, cx| {
            editor.focus(window, cx);
            editor.reveal_annotation(id, window, cx)
        });
        if !placed {
            self.report("That annotation has no place in the text; place it at a selection first.".into(), cx);
        }
    }

    /// A debugging aid for screenshots (`cargo xtask shot --annotation`),
    /// where nothing can hover or type: with `LONGHAND_SHOW_ANNOTATION` set
    /// to an id, show that annotation of the open scene and its card once
    /// the text is laid out; `finding:<id>` shows a finding's first passage.
    pub(super) fn show_annotation_from_env(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = std::env::var("LONGHAND_SHOW_ANNOTATION").ok().filter(|id| !id.is_empty()) else { return };
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
            this.update_in(cx, |this, window, cx| match BinderRef::parse(&id) {
                Some(BinderRef::Finding(finding)) => this.open_passage(&finding, None, window, cx),
                _ => this.jump_to_annotation(&id, window, cx),
            })
            .ok();
        })
        .detach();
    }

    /// What the inspector asked for about an annotation.
    pub(super) fn on_annotation_request(&mut self, request: &AnnotationRequest, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_for_annotations(cx) else { return };
        match request {
            AnnotationRequest::Jump(id) => self.jump_to_annotation(id, window, cx),
            AnnotationRequest::Place(id) => {
                let Some(range) = editor.read(cx).annotation_range(cx) else {
                    return self.report("Select the text to attach it to in the editor first.".into(), cx);
                };
                editor.update(cx, |editor, cx| editor.place_annotation(id, range, cx));
                self.notice = None;
            }
            AnnotationRequest::Delete(id) => editor.update(cx, |editor, cx| editor.delete_annotation(id, window, cx)),
        }
    }
}
