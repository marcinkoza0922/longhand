//! Annotation commands that need the workspace
//! (`docs/design/file-formats/annotations.md`, "In the app"): the ones
//! that ask for text (a comment, a reply, a replacement: several lines,
//! `Workspace::prompt_text`) and the inspector's requests (jump to one,
//! place an orphan at the selection, delete). The rest live in the editor
//! (`editor/annotations.rs`).

use gpui_kit::*;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};

use super::{Doc, Workspace};
use crate::editor::SceneEditor;
use crate::editor::annotations::{AddComment, AddSuggestion, ReplyToComment, excerpt};
use crate::inspector::{AnnotationList, AnnotationRequest};

/// How much of the annotated text a prompt quotes.
const QUOTE_CHARS: usize = 60;

impl Workspace {
    /// The open scene's editor: the only one that takes annotations.
    pub(super) fn annotated_editor(&self) -> Option<Entity<SceneEditor>> {
        match &self.open.as_ref()?.doc {
            Doc::Scene(editor) => Some(editor.clone()),
            Doc::Entity(_)
            | Doc::Type(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Threads(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Manual(_)
            | Doc::Settings(_)
            | Doc::Progress(_)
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
    /// the text is laid out.
    pub(super) fn show_annotation_from_env(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = std::env::var("LONGHAND_SHOW_ANNOTATION").ok().filter(|id| !id.is_empty()) else { return };
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
            this.update_in(cx, |this, window, cx| this.jump_to_annotation(&id, window, cx)).ok();
        })
        .detach();
    }

    /// A debugging aid for screenshots (`cargo xtask shot --keys`): with
    /// `LONGHAND_KEYS` set, press those keys once the window has settled
    /// (after `LONGHAND_SHOW_ANNOTATION`'s card). Keystrokes are separated by
    /// spaces, as in tests (`ctrl-alt-m enter`); text in double quotes is
    /// typed as it is, a `\n` in it pressing Enter, `\"` typing a quote.
    pub(super) fn press_keys_from_env(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(script) = std::env::var("LONGHAND_KEYS").ok().filter(|k| !k.trim().is_empty()) else { return };
        let os = cx.platform_info().os;
        let keys: Vec<Keystroke> = keystrokes(&script)
            .into_iter()
            .filter_map(|key| match Keystroke::parse_with_os(&key, os) {
                Ok(key) => Some(key),
                Err(e) => {
                    eprintln!("LONGHAND_KEYS: {key:?}: {e}");
                    None
                }
            })
            .collect();
        cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(1000)).await;
            for key in keys {
                // A frame between keys, so a dialog a key opens is drawn
                // and focused before the next one.
                cx.background_executor().timer(std::time::Duration::from_millis(60)).await;
                if cx.update(|window, cx| window.dispatch_keystroke(key, cx)).is_err() {
                    return;
                }
            }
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

/// `LONGHAND_KEYS`'s keystrokes: words separated by spaces, and the
/// characters of text in double quotes (`\n` for Enter).
fn keystrokes(script: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut chars = script.chars().peekable();
    let mut key = String::new();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' => quoted = false,
                // `\n` presses Enter; `\"` and `\\` type themselves.
                '\\' if chars.next_if_eq(&'n').is_some() => keys.push("enter".into()),
                '\\' if chars.peek().is_some_and(|&c| c == '"' || c == '\\') => {
                    keys.push(chars.next().expect("peeked").to_string())
                }
                c => keys.push(c.to_string()),
            }
        } else if c == '"' || c.is_whitespace() {
            if !key.is_empty() {
                keys.push(std::mem::take(&mut key));
            }
            quoted = c == '"';
        } else {
            key.push(c);
        }
    }
    if !key.is_empty() {
        keys.push(key);
    }
    keys
}

#[cfg(test)]
mod tests {
    #[test]
    fn keystrokes_split_keys_and_text() {
        let keys = super::keystrokes(r#"ctrl-alt-m "a b\nc" ctrl-enter"#);
        assert_eq!(keys, ["ctrl-alt-m", "a", " ", "b", "enter", "c", "ctrl-enter"]);
        let keys = super::keystrokes(r#""\"Hi\" \\" escape"#);
        assert_eq!(keys, ["\"", "H", "i", "\"", " ", "\\", "escape"]);
    }
}
