//! Annotation commands that need the workspace
//! (`docs/design/file-formats/annotations.md`, "In the app"): the ones
//! that ask for text (a comment, a reply, a replacement: several lines,
//! `Workspace::prompt_text`) and the inspector's requests (jump to one,
//! place an orphan at the selection, delete). The rest live in the editor
//! (`editor/annotations.rs`).

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};

use super::{Doc, Workspace};
use crate::binder::BinderRef;
use crate::editor::{ProseSelection, SceneEditor};
use crate::editor::annotations::{
    AddComment, AddProvisionalText, AddSuggestion, AddTodoText, MarkAsProvisional, MarkAsTodo, ReplyToComment, excerpt,
};
use crate::inspector::{AnnotationList, AnnotationRequest};
use crate::manuscript::ManuscriptDoc;

/// How much of the annotated text a reply prompt quotes.
const QUOTE_CHARS: usize = 60;

struct Passage {
    editor: Entity<SceneEditor>,
    range: std::ops::Range<usize>,
    source: String,
    quote: String,
}

impl Passage {
    fn attach(&self, note: Annotation, ws: &Workspace, cx: &mut App) -> Result<(), String> {
        let editor = self.editor.read(cx);
        let current = if note.kind == Kind::Comment {
            editor.comment_range(cx)
        } else {
            Some(editor.passage_range(cx))
        };
        if ws.annotated_editor(cx).as_ref() != Some(&self.editor)
            || current.as_ref() != Some(&self.range)
            || editor.text(cx).get(self.range.clone()) != Some(self.source.as_str())
        {
            return Err("The passage changed. Select the text again.".into());
        }
        self.editor.update(cx, |editor, cx| editor.add_annotation(note, Some(self.range.clone()), cx));
        Ok(())
    }
}

impl Workspace {
    /// A title field, search box or other pane can have its own selection.
    pub(super) fn prose_selection(&self, window: &Window, cx: &App) -> ProseSelection {
        if self.in_reading_mode() {
            return ProseSelection::default();
        }
        if matches!(self.pane.open.as_ref().map(|o|&o.doc),Some(Doc::Entity(_))){
            return ProseSelection{entry:true,..Default::default()};
        }
        self.prose_editor(cx)
            .filter(|e| e.read(cx).text_focused(window, cx))
            .map(|e| e.read(cx).selected_prose(cx))
            .unwrap_or_default()
    }

    /// Leave the menu's state alone while it has borrowed the keyboard.
    pub(super) fn sync_selection(&self, window: &Window, cx: &mut Context<Self>) {
        if self.focus.contains_focused(window, cx) {
            let mut selection = self.prose_selection(window, cx);
            if self.inspector.read(cx).contains_focus(window, cx) && let Some(editor) = self.annotated_editor(cx) {
                selection.comment = editor.read(cx).comment_range(cx).is_some();
            }
            if selection != ProseSelection::shown(cx) {
                cx.set_global(selection);
                App::notify(cx, self.inspector.entity_id());
            }
        }
    }

    fn passage(&self, comment: bool, window: &Window, cx: &App) -> Option<Passage> {
        let selection = self.prose_selection(window, cx);
        let enabled = if comment { selection.comment } else { selection.scene };
        if !enabled && !self.inspector.read(cx).contains_focus(window,cx) {
            return None;
        }
        let editor = self.annotated_editor(cx)?;
        let range = if comment { editor.read(cx).comment_range(cx)? } else { editor.read(cx).passage_range(cx) };
        let source = editor.read(cx).text(cx).get(range.clone())?.to_owned();
        if source.trim().is_empty(){return None;}
        let quote = editor.read(cx).quote(range.clone())?;
        Some(Passage { editor, range, source, quote })
    }

    /// The scene currently taking annotations — either a single open scene or
    /// the active inline scene in Continuous draft — together with its editor.
    pub(super) fn annotated_scene(&self, cx: &App) -> Option<(Slug, Entity<SceneEditor>)> {
        let open = self.pane.open.as_ref()?;
        match &open.doc {
            Doc::Scene(editor) => Some((open.scene_id()?.clone(), editor.clone())),
            Doc::Manuscript(ManuscriptDoc::Reading(view)) => {
                let view = view.read(cx);
                Some((view.active_scene()?.clone(), view.active_editor()?))
            }
            Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Timeline(_)
            | Doc::Knowledge(_)
            | Doc::Issues(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_)
            | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Manuscript(_)
            | Doc::Import(_) => None,
        }
    }

    /// The active scene's editor: the only one that takes annotations.
    pub(super) fn annotated_editor(&self, cx: &App) -> Option<Entity<SceneEditor>> {
        self.annotated_scene(cx).map(|(_, editor)| editor)
    }

    /// The open scene's editor, or a note in the status bar.
    fn editor_for_annotations(&mut self, cx: &mut Context<Self>) -> Option<Entity<SceneEditor>> {
        let editor = self.annotated_editor(cx);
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
        let editor = self.annotated_editor(cx)?.read(cx);
        Some(AnnotationList::new(editor.annotations(), &editor.text(cx)))
    }

    pub(super) fn on_add_comment(&mut self, _: &AddComment, window: &mut Window, cx: &mut Context<Self>) {
        if self.entry_feedback(crate::sheet::FeedbackAction::Comment,None,window,cx){return;}
        let Some(passage) = self.passage(true, window, cx) else {
            return self.report("Place the cursor on a word or select text in the scene.".into(), cx);
        };
        let detail = format!("On “{}”", passage.quote);
        self.ask_feedback("Add comment",format!("{detail}\nComment*"), String::new(), "Comment", std::rc::Rc::new(|_|div().into_any_element()), std::rc::Rc::new(move |this, body, _, cx| {
            let body = body.trim();
            if body.is_empty() {
                return Err("A comment needs some text.".into());
            }
            let mut comment = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
            comment.body = body.to_owned();
            passage.attach(comment, this, cx)
        }), window, cx);
    }

    pub(super) fn on_add_suggestion(&mut self, _: &AddSuggestion, window: &mut Window, cx: &mut Context<Self>) {
        if self.entry_feedback(crate::sheet::FeedbackAction::Suggest,None,window,cx){return;}
        let Some((_,editor))=self.annotated_scene(cx) else{return};
        if !editor.read(cx).text_focused(window,cx) && !self.inspector.read(cx).contains_focus(window,cx){return;}
        let range=editor.read(cx).passage_range(cx);
        let Some(source)=editor.read(cx).text(cx).get(range.clone()).map(str::to_owned) else{return};
        let passage=Passage{quote:source.clone(),source,range,editor};
        let detail = if passage.range.is_empty(){"Insert at the cursor".into()}else{format!("Current · {}\nProposed",excerpt(&passage.quote,QUOTE_CHARS))};
        let (extra,options)=self.suggestion_options(None,window,cx);
        self.ask_feedback("Suggest change",detail,passage.source.clone(),"Suggest",extra,std::rc::Rc::new(move |this,replacement,_,cx|{
            if replacement==passage.source{return Err("Enter a change.".into());}
            let mut suggestion=Annotation::new(Kind::Suggestion,AUTHOR_HUMAN);
            suggestion.replacement=Some(replacement);
            (suggestion.body,suggestion.issue)=options.values(cx);
            passage.attach(suggestion,this,cx)
        }),window,cx);
    }

    pub(super) fn on_mark_as_todo(&mut self, _: &MarkAsTodo, window: &mut Window, cx: &mut Context<Self>) {
        self.mark_draft_passage(Kind::Todo, window, cx);
    }

    pub(super) fn on_mark_as_provisional(&mut self, _: &MarkAsProvisional, window: &mut Window, cx: &mut Context<Self>) {
        self.mark_draft_passage(Kind::Provisional, window, cx);
    }

    fn mark_draft_passage(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(passage) = self.passage(false, window, cx) else {
            self.add_draft_text(kind, window, cx);
            return;
        };
        let (title, button) = if kind == Kind::Todo {
            ("Mark as TODO", "Mark TODO")
        } else {
            ("Mark as provisional", "Mark provisional")
        };
        let detail = format!("On “{}” (optional note)", passage.quote);
        self.prompt(title, detail, String::new(), button, move |this, body, _, cx| {
            let mut mark = Annotation::new(kind.clone(), AUTHOR_HUMAN);
            mark.body = body.trim().to_owned();
            passage.attach(mark, this, cx)?;
            this.report_info("Marked passage. Find it with Show draft marks…".into(), None, cx);
            Ok(())
        }, window, cx);
    }

    pub(super) fn on_add_todo_text(&mut self, _: &AddTodoText, window: &mut Window, cx: &mut Context<Self>) {
        self.add_draft_text(Kind::Todo, window, cx);
    }

    pub(super) fn on_add_provisional_text(&mut self, _: &AddProvisionalText, window: &mut Window, cx: &mut Context<Self>) {
        self.add_draft_text(Kind::Provisional, window, cx);
    }

    fn add_draft_text(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.editor_for_annotations(cx) else { return };
        let (title, detail, button) = if kind == Kind::Todo {
            ("Add TODO text", "Inserted into the scene and included in the collated draft with a warning.", "Insert TODO")
        } else {
            (
                "Add provisional text",
                "Inserted into the scene and included in the collated draft with a warning.",
                "Insert provisional",
            )
        };
        self.prompt(title, detail, String::new(), button, move |this, text, window, cx| {
            if text.trim().is_empty() {
                return Err("Enter the text to insert.".into());
            }
            editor.update(cx, |editor, cx| {
                editor.insert_draft_marked_text(text, kind.clone(), String::new(), window, cx);
            });
            this.report_info("Inserted text. Find it with Show draft marks…".into(), None, cx);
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
    /// the text is laid out; `issue:<id>` shows a finding's first passage.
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
            AnnotationRequest::PreviewCut(id) => self.preview_cut(&editor, id, window, cx),
            AnnotationRequest::DeleteCut(id) => self.confirm_delete_cut(&editor, id, window, cx),
        }
    }
}
