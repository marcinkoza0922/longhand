//! Annotations in the prose editor (`docs/design/file-formats/annotations.md`,
//! "In the app"): comments, suggestions and link overrides on the open document.
//!
//! The editor owns the document's live [`DocumentAnnotations`]: their ranges
//! follow every edit exactly ([`AnnotationLayer::edited`]), and the
//! workspace saves them with the prose.
//!
//! - A comment's range gets a faint background, a suggestion's an underline
//!   in the suggestion color; both get a gutter mark ([`MarkLayer::Annotations`]).
//! - Hovering one shows its card: a comment thread with Reply, Resolve and
//!   Delete; a suggestion, its quote struck through beside the replacement,
//!   with Apply and Reject; a `no-link` override with Remove. A name linked
//!   by a `link` override shows the entry's card with "Remove link".
//! - The commands act on the annotation whose card is shown, else the one
//!   under the cursor. Those that need text (a comment, a reply, a
//!   replacement) are asked for by the workspace (`workspace/annotations.rs`).
//! - `link` and `no-link` overrides feed the editor's entry links
//!   (`LinkState::refresh`).
//! - Applying, rejecting and resolving, and adding, removing, switching or
//!   placing TODO/provisional draft marks, are steps of the editor's undo
//!   history: an apply or marked insertion goes with its text edit, and the
//!   other changes are marker steps without text (`EditorState::push_undo_marker`,
//!   a vendored change). Undo puts the annotation's status and place back; redo
//!   makes the change again ([`ProseEditor::history_replayed`]).
//! - Deleting a comment with replies, or someone else's note, asks first
//!   ([`ProseEditor::delete_annotation`]); non-draft deletes aren't undo steps.
//!
//! [`ProseEditor::set_annotations`] enables this layer for manuscript
//! documents. Codex entries keep their own feedback (docs/spec/review.md#review-002).

use std::ops::Range;

use gpui_base::input::InputHistoryEvent;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::*;
use longhand_core::annotation::{Annotation, Kind, DocumentAnnotations, Status};
use longhand_core::mentions::LinkOverride;
use longhand_core::motion::{self, Object};

use super::ProseEditor;
use super::ProseEditorEvent;
use super::links::Target;
use super::marks::MarkLayer;

mod cards;
mod commands;
mod dissolve;
mod layer;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod draft_tests;

pub use crate::workspace::{AcceptSuggestion, RejectSuggestion};
pub use cards::{author_label, excerpt, time_label};
pub(super) use cards::glow_card;
pub(super) use layer::{AnnotationLayer, is_comment_thread, is_deletable, is_link_override};
use layer::{Placed, StatusChange, is_open_note, is_open_suggestion, is_writers};
pub(crate) use dissolve::SuggestionUnderline;

actions!(
    scene_editor,
    [
        /// Comment on the selection.
        AddComment,
        /// Suggest a replacement for the selection.
        AddSuggestion,
        /// Reply to the comment under the cursor.
        ReplyToComment,
        /// Resolve the comment thread under the cursor.
        ResolveComment,
        /// Move to the next comment or suggestion.
        NextAnnotation,
        /// Move to the previous comment or suggestion.
        PreviousAnnotation,
        /// Link the selection, or the name under the cursor, to an entity you pick.
        LinkSelectionToEntity,
        /// Stop linking the selection, or the name under the cursor.
        DontLinkHere,
        /// Remove the link or no-link override under the cursor.
        RemoveLinkOverride,
        /// Delete the comment, suggestion or link override under the cursor.
        DeleteAnnotation,
        /// Mark the selection as TODO text (included in the collated draft).
        MarkAsTodo,
        /// Mark the selection as provisional text (included in the collated draft).
        MarkAsProvisional,
        /// Insert new text marked as TODO at the cursor.
        AddTodoText,
        /// Insert new text marked as provisional at the cursor.
        AddProvisionalText,
        /// Remove the TODO or provisional mark under the cursor, keeping the text.
        ClearDraftMark,
    ]
);

impl ProseEditor {
    // ---- State -------------------------------------------------------------

    /// Show these annotations; their ranges must refer to the current text.
    /// From now on the editor takes new annotations.
    pub fn set_annotations(&mut self, annotations: DocumentAnnotations, cx: &mut Context<Self>) {
        self.clear_suggestion_dissolve(cx);
        self.annotations.annotations = annotations;
        self.annotations.enabled = true;
        if self.defer_sync {
            return;
        }
        self.refresh_annotations(cx);
    }

    /// The document's annotations, with ranges into the current text.
    pub fn annotations(&self) -> &DocumentAnnotations {
        &self.annotations.annotations
    }

    /// Take in a change to the document's annotations made elsewhere (an
    /// agent's comment, merged into the file on save), keeping the ones
    /// here, unsaved changes included, with their exact ranges: a
    /// three-way merge ([`DocumentAnnotations::merge`]) with `base` the
    /// annotations as the project held them before and `theirs` after,
    /// both attached to `saved`, the document's prose as last saved. No prompt,
    /// and nothing to save: the workspace saves if there were changes here.
    pub fn merge_annotations(
        &mut self,
        base: &DocumentAnnotations,
        theirs: &DocumentAnnotations,
        saved: &str,
        cx: &mut Context<Self>,
    ) {
        let text = self.text(cx);
        let mut theirs = theirs.clone();
        if text != saved {
            // Their ranges are in the saved prose: place them in this text.
            theirs.reanchor(saved);
            theirs.attach(&text);
        }
        self.annotations.annotations.merge(base, &theirs, &text);
        if self.annotations.dissolve.as_ref().is_some_and(|d| !d.still_decided(&self.annotations.annotations)) {
            self.clear_suggestion_dissolve(cx);
        }
        self.hide_card(cx);
        self.refresh_annotations(cx);
    }

    /// The `link` and `no-link` overrides, for linking names.
    pub(super) fn link_overrides(&self) -> Vec<LinkOverride> {
        self.annotations.annotations.link_overrides()
    }

    /// Refresh the marks after moving the ranges with the text.
    pub(super) fn sync_annotation_marks(&mut self, cx: &mut Context<Self>) {
        let mut marks = self.annotations.marks(self.visibility);
        marks.sort_by_key(|m| (m.range.start, m.range.end));
        self.set_marks(MarkLayer::Annotations, marks, cx);
    }

    /// Redraw everything annotations affect: links, marks, decorations.
    fn refresh_annotations(&mut self, cx: &mut Context<Self>) {
        let overrides = self.link_overrides();
        if let Some(links) = &mut self.links {
            links.refresh(&self.text, &overrides);
        }
        self.sync_annotation_marks(cx);
        self.restyle(cx);
        cx.notify();
    }

    /// The annotations changed without the text changing: redraw, and tell
    /// the workspace (they need saving, and the inspector lists them).
    pub(super) fn annotations_changed(&mut self, cx: &mut Context<Self>) {
        self.hide_card(cx);
        self.refresh_annotations(cx);
        cx.emit(ProseEditorEvent::AnnotationsChanged);
    }

    /// The selection, as a byte range into the Markdown source.
    pub fn selection(&self, cx: &App) -> Range<usize> {
        self.state.read(cx).selected_range()
    }

    /// For links, issues and reattaching orphans: selection or word at
    /// the cursor. New comments and suggestions require a selection.
    pub fn annotation_range(&self, cx: &App) -> Option<Range<usize>> {
        let selection = self.selection(cx);
        if !selection.is_empty() {
            return Some(selection);
        }
        let at = selection.start.min(self.text.len());
        motion::object(&motion::Text::new(&self.text, &self.hidden), at, Object::Word, false)
            .filter(|r| !r.is_empty() && self.text.get(r.clone()).is_some_and(|t| !t.trim().is_empty()))
    }

    /// The annotation a command acts on: the one whose card is shown, else
    /// the smallest one under the cursor; only those `want` accepts.
    pub(in crate::editor) fn annotation_for_command(&self, want: impl Fn(&Annotation) -> bool, cx: &App) -> Option<String> {
        if let Some(Target::Annotation { id, .. }) = self.shown_card()
            && self.annotations.annotations.get(id).is_some_and(&want)
        {
            return Some(id.clone());
        }
        let offset = self.selection(cx).start;
        self.annotations.at(offset, want).map(|(a, _)| a.id.clone())
    }

    /// The comment thread a reply goes to: the one whose card is shown, or
    /// the one under the cursor.
    pub fn comment_for_reply(&self, cx: &App) -> Option<String> {
        self.annotation_for_command(is_comment_thread, cx)
    }

    /// Add an annotation at `range` of the current text (`None` for a
    /// reply). Returns its id; `None` if this editor takes no annotations.
    pub fn add_annotation(
        &mut self,
        annotation: Annotation,
        range: Option<Range<usize>>,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        if !self.annotations.enabled {
            return None;
        }
        let tracks_draft = annotation.is_draft_mark();
        let before = tracks_draft.then(|| self.annotations.annotations.draft_marks());
        let id = self.annotations.annotations.add(annotation, range, &self.text);
        if let Some(before) = before {
            let after = self.annotations.annotations.draft_marks();
            let step = self.state.update(cx, |state, _| state.push_undo_marker());
            self.annotations.record_draft_change(step, before, after);
        }
        self.annotations_changed(cx);
        Some(id)
    }

    /// Put an annotation (an orphan, usually) at `range` of the current text.
    pub fn place_annotation(&mut self, id: &str, range: Range<usize>, cx: &mut Context<Self>) {
        if self.text.get(range.clone()).is_none() {
            return;
        }
        let tracks_draft = self.annotations.annotations.get(id).is_some_and(Annotation::is_draft_mark);
        let before = tracks_draft.then(|| self.annotations.annotations.draft_marks());
        self.annotations.annotations.place(id, range, &self.text);
        if let Some(before) = before {
            let after = self.annotations.annotations.draft_marks();
            let step = self.state.update(cx, |state, _| state.push_undo_marker());
            self.annotations.record_draft_change(step, before, after);
        }
        self.annotations_changed(cx);
    }

    /// Delete an annotation and, for a comment, its replies, without asking
    /// (see [`Self::delete_annotation`]).
    pub fn remove_annotation(&mut self, id: &str, cx: &mut Context<Self>) {
        let tracks_draft = self.annotations.annotations.get(id).is_some_and(Annotation::is_draft_mark);
        let before = tracks_draft.then(|| self.annotations.annotations.draft_marks());
        self.annotations.annotations.remove(id);
        if let Some(before) = before {
            let after = self.annotations.annotations.draft_marks();
            let step = self.state.update(cx, |state, _| state.push_undo_marker());
            self.annotations.record_draft_change(step, before, after);
        }
        self.annotations_changed(cx);
    }

    /// Switch a TODO or provisional mark between the two kinds.
    pub(super) fn switch_draft_mark(&mut self, id: &str, kind: Kind, cx: &mut Context<Self>) {
        let before = self.annotations.annotations.draft_marks();
        if self.annotations.annotations.switch_draft_mark(id, kind) {
            let after = self.annotations.annotations.draft_marks();
            let step = self.state.update(cx, |state, _| state.push_undo_marker());
            self.annotations.record_draft_change(step, before, after);
            self.annotations_changed(cx);
        }
    }

    /// Insert `text` at the cursor and attach a TODO or provisional mark to it.
    pub fn insert_draft_marked_text(
        &mut self,
        text: String,
        kind: Kind,
        note: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.annotations.enabled || text.is_empty() {
            return;
        }
        let at = self.selection(cx).start;
        let end = at + text.len();
        let last = self.state.read(cx).last_undo_step();
        self.apply(
            longhand_core::format::Edit { range: at..at, text, selection: end..end },
            window,
            cx,
        );
        let step = self.state.read(cx).last_undo_step().filter(|s| Some(*s) != last);
        // `apply` updates `self.text` and shifts existing annotations via the
        // input's edit event, so attach the mark once that lands.
        cx.defer_in(window, move |this, _, cx| {
            let before = this.annotations.annotations.draft_marks();
            let mut mark = Annotation::new(kind, longhand_core::annotation::AUTHOR_HUMAN);
            mark.body = note;
            this.annotations.annotations.add(mark, Some(at..end), &this.text);
            let after = this.annotations.annotations.draft_marks();
            if let Some(step) = step {
                this.annotations.record_draft_change(step, before, after);
            }
            this.annotations_changed(cx);
        });
    }

    /// Delete an annotation, asking first when that would lose replies or
    /// someone else's words (a body the writer didn't write).
    pub fn delete_annotation(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let all = &self.annotations.annotations;
        let Some(a) = all.get(id) else { return };
        let replies = all.replies(id).count();
        let theirs = !is_writers(a) && !a.body.trim().is_empty();
        if replies == 0 && !theirs {
            return self.remove_annotation(id, cx);
        }
        let what = if a.kind == Kind::Suggestion { "suggestion" } else { "comment" };
        let title = match replies {
            0 => format!("Delete this {what}?"),
            1 => format!("Delete this {what} and its reply?"),
            n => format!("Delete this {what} and its {n} replies?"),
        };
        let description = format!(
            "{} wrote “{}”. Deleting can't be undone.",
            author_label(&a.author),
            excerpt(&a.body, 120)
        );
        let this = cx.entity().downgrade();
        let id = id.to_owned();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, id) = (this.clone(), id.clone());
            alert
                .confirm()
                .title(title.clone())
                .description(description.clone())
                .ok_text("Delete")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, _, cx| {
                    this.update(cx, |this, cx| this.remove_annotation(&id, cx)).ok();
                    true
                })
        });
    }

    /// An annotation's status and place now.
    fn placed(&self, id: &str) -> Option<Placed> {
        let a = self.annotations.annotations.get(id)?;
        Some(Placed { status: a.status, range: self.annotations.annotations.range(id) })
    }

    /// Resolve or reject, as a step of the undo history.
    fn set_annotation_status(&mut self, id: &str, status: Status, cx: &mut Context<Self>) {
        let Some(before) = self.placed(id) else { return };
        let underline = if status == Status::Rejected {
            self.suggestion_underline(id, false, cx)
        } else {
            None
        };
        self.clear_suggestion_dissolve(cx);
        let after = Placed { status, range: before.range.clone() };
        self.annotations.annotations.set_status(id, status);
        let step = self.state.update(cx, |state, _| state.push_undo_marker());
        self.annotations.history.insert(step, StatusChange { id: id.to_owned(), before, after });
        self.annotations_changed(cx);
        self.dissolve_suggestion(underline, cx);
    }

    /// The editor's history undid or redid a step: put back, or make again,
    /// the status or draft-mark change that went with it. The text is already
    /// as it was.
    pub(super) fn history_replayed(&mut self, event: &InputHistoryEvent, cx: &mut Context<Self>) {
        self.clear_suggestion_dissolve(cx);
        let mut changed = self.annotations.highlights.get(&event.step)
            .is_some_and(|change| change.replay(&mut self.annotations.annotations, event.undo));
        if let Some(change) = self.annotations.history.get(&event.step).cloned() {
            let to = if event.undo { change.before } else { change.after };
            let all = &mut self.annotations.annotations;
            if all.get(&change.id).is_some() {
                all.set_status(&change.id, to.status);
                // Placing it rewrites its quote from the text, so that a suggestion
                // undone is on its original text and can be applied again.
                if let Some(range) = to.range.filter(|r| self.text.get(r.clone()).is_some()) {
                    all.place(&change.id, range, &self.text);
                }
                changed = true;
            }
        }
        if let Some(change) = self.annotations.draft_history.get(&event.step).cloned() {
            let marks = if event.undo { &change.before } else { &change.after };
            let text = &self.text;
            let marks: Vec<_> = marks
                .iter()
                .map(|(a, r)| (a.clone(), r.clone().filter(|r| text.get(r.clone()).is_some())))
                .collect();
            self.annotations.annotations.restore_draft_marks(&change.ids, &marks);
            changed = true;
        }
        if changed {
            self.annotations_changed(cx);
        }
    }

    /// Put the cursor at an annotation and show its card. Returns whether
    /// it is placed.
    pub fn reveal_annotation(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(range) = self.annotations.annotations.range(id) else { return false };
        self.reveal_annotation_range(range.clone(), window, cx);
        self.show_card(Target::Annotation { range, id: id.to_owned() }, cx);
        true
    }

    pub(crate) fn reveal_annotation_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_card(cx);
        self.set_cursor(range.start, window, cx);
        // Take the new selection now, so that the selection change doesn't
        // hide the card shown next.
        self.update_selection(cx);
        self.flash_arrival(Some(range), cx);
    }

}
