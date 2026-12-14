//! Annotations in the prose editor (`docs/design/file-formats/annotations.md`,
//! "In the app"): comments, suggestions and link overrides on the open scene.
//!
//! The editor owns the scene's live [`SceneAnnotations`]: their ranges
//! follow every edit exactly ([`AnnotationLayer::edited`]), and the
//! workspace saves them with the prose.
//!
//! - A comment's range gets a faint background, a suggestion's an underline
//!   in the suggestion color; both get a gutter mark ([`MarkLayer::Annotations`]).
//! - Hovering one shows its card: a comment thread with Reply, Resolve and
//!   Delete; a suggestion, its quote struck through beside the replacement,
//!   with Apply and Reject; a `no-link` override with Remove. A name linked
//!   by a `link` override shows the entity's card with "Remove link".
//! - The commands act on the annotation whose card is shown, else the one
//!   under the cursor. Those that need text (a comment, a reply, a
//!   replacement) are asked for by the workspace (`workspace/annotations.rs`).
//! - `link` and `no-link` overrides feed the editor's entity links
//!   (`LinkState::refresh`).
//! - Applying, rejecting and resolving are steps of the editor's undo
//!   history: an apply goes with its text edit, a reject or resolve is a
//!   marker step without text (`EditorState::push_undo_marker`, a vendored
//!   change). Undo puts the annotation's status and place back; redo makes
//!   the change again ([`SceneEditor::history_replayed`]).
//! - Deleting a comment with replies, or someone else's note, asks first
//!   ([`SceneEditor::delete_annotation`]); deletes aren't undo steps.
//!
//! Annotations are for scenes: an editor takes them once
//! [`SceneEditor::set_annotations`] is called (an entity sheet's never is).

use std::collections::HashMap;
use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_base::input::InputHistoryEvent;
use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::theme::Theme;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, ApplyError, Kind, SceneAnnotations, Status};
use longhand_core::format::Edit;
use longhand_core::mentions::LinkOverride;
use longhand_core::motion::{self, Object};

use super::SceneEditor;
use super::SceneEditorEvent;
use super::links::Target;
use super::marks::{Mark, MarkKind, MarkLayer};
use super::revision::is_mark;
use crate::picker::{Picker, PickerItem};

#[cfg(test)]
mod tests;

actions!(
    scene_editor,
    [
        /// Comment on the selection, or the word under the cursor.
        AddComment,
        /// Suggest a replacement for the selection, or the word under the cursor.
        AddSuggestion,
        /// Reply to the comment under the cursor.
        ReplyToComment,
        /// Resolve the comment thread under the cursor.
        ResolveComment,
        /// Apply the suggestion under the cursor.
        ApplySuggestion,
        /// Turn down the suggestion under the cursor.
        RejectSuggestion,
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
    ]
);

#[derive(Default)]
pub(super) struct AnnotationLayer {
    pub(super) annotations: SceneAnnotations,
    /// Whether this editor takes annotations (a scene's does).
    enabled: bool,
    /// Status changes that are steps of the editor's undo history, by the
    /// step's id: undoing the step puts `before` back, redoing it `after`.
    history: HashMap<u64, StatusChange>,
}

/// An annotation's status and place before and after a change that undo
/// reverses. Undo and redo restore the text exactly as it was around the
/// step, so the ranges recorded then are right again when it is replayed.
#[derive(Debug, Clone)]
struct StatusChange {
    id: String,
    before: Placed,
    after: Placed,
}

#[derive(Debug, Clone)]
struct Placed {
    status: Status,
    range: Option<Range<usize>>,
}

impl AnnotationLayer {
    /// `range` (before the edit) was replaced by `new_len` bytes. Returns
    /// the revision marks it did more to than move.
    pub(super) fn edited(&mut self, range: Range<usize>, new_len: usize) -> Vec<String> {
        self.annotations.apply_edit(range, new_len)
    }

    /// Whether this editor takes annotations (a scene's does).
    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    /// Backgrounds for comment ranges, underlines for suggestions.
    pub(super) fn decorations(&self, theme: &Theme) -> Vec<TextDecoration> {
        let comment = comment_style(theme);
        let suggestion = suggestion_style(theme);
        self.annotations
            .iter()
            .filter_map(|(a, range)| {
                let range = range.filter(|r| !r.is_empty() && a.status.is_open() && !a.is_reply())?;
                match a.kind {
                    Kind::Comment => Some(TextDecoration::new(range.clone(), comment)),
                    Kind::Suggestion => Some(TextDecoration::new(range.clone(), suggestion)),
                    _ => None,
                }
            })
            .collect()
    }

    /// Gutter and ruler marks: open comments and suggestions, and closed ones.
    fn marks(&self) -> Vec<Mark> {
        let mut marks: Vec<Mark> = self
            .annotations
            .iter()
            .filter(|(a, _)| !a.is_reply())
            .filter_map(|(a, range)| {
                let kind = match (&a.kind, a.status.is_open()) {
                    (Kind::Comment, true) => MarkKind::Comment,
                    (Kind::Suggestion, true) => MarkKind::Suggestion,
                    (Kind::Comment | Kind::Suggestion, false) => MarkKind::Closed,
                    _ => return None,
                };
                Some(Mark { range: range?.clone(), kind })
            })
            .collect();
        marks.sort_by_key(|m| (m.range.start, m.range.end));
        marks
    }

    /// The placed annotations that `want` accepts and whose range holds
    /// `offset` (counting both edges), smallest range first.
    pub(super) fn at(&self, offset: usize, want: impl Fn(&Annotation) -> bool) -> Option<(&Annotation, Range<usize>)> {
        self.annotations
            .iter()
            .filter(|(a, _)| !a.is_reply() && want(a))
            .filter_map(|(a, r)| Some((a, r?.clone())))
            .filter(|(_, r)| r.start <= offset && offset <= r.end)
            .min_by_key(|(_, r)| r.len())
    }

    /// Open comments and suggestions that are placed, in text order.
    fn navigable(&self) -> Vec<(String, Range<usize>)> {
        let mut found: Vec<_> = self
            .annotations
            .iter()
            .filter(|(a, _)| is_open_note(a))
            .filter_map(|(a, r)| Some((a.id.clone(), r?.clone())))
            .collect();
        found.sort_by_key(|(_, r)| (r.start, r.end));
        found
    }
}

/// An open comment (not a reply) or suggestion: what has a card and a mark.
fn is_open_note(a: &Annotation) -> bool {
    a.status.is_open() && !a.is_reply() && matches!(a.kind, Kind::Comment | Kind::Suggestion)
}

fn is_comment_thread(a: &Annotation) -> bool {
    a.kind == Kind::Comment && !a.is_reply() && a.status.is_open()
}

fn is_open_suggestion(a: &Annotation) -> bool {
    a.kind == Kind::Suggestion && a.status.is_open()
}

fn is_link_override(a: &Annotation) -> bool {
    matches!(a.kind, Kind::Link | Kind::NoLink)
}

fn is_deletable(a: &Annotation) -> bool {
    is_open_note(a) || is_link_override(a)
}

/// Whether the writer made it (the app's own author, or none given).
fn is_writers(a: &Annotation) -> bool {
    a.author.is_empty() || a.author == AUTHOR_HUMAN
}

fn comment_style(theme: &Theme) -> HighlightStyle {
    HighlightStyle { background_color: Some(theme.yellow.opacity(0.18)), ..Default::default() }
}

fn suggestion_style(theme: &Theme) -> HighlightStyle {
    HighlightStyle {
        underline: Some(UnderlineStyle { thickness: px(2.), color: Some(theme.green.opacity(0.8)), wavy: false }),
        ..Default::default()
    }
}

/// How an author is shown: "You", "Harper", "claude (agent)".
pub fn author_label(author: &str) -> String {
    match author {
        "" | AUTHOR_HUMAN => "You".into(),
        "harper" => "Harper".into(),
        a => match a.strip_prefix("agent:") {
            Some(name) => format!("{name} (agent)"),
            None => a.into(),
        },
    }
}

/// A note's body on a card: each line as written, a blank line a gap.
fn body_text(body: &str) -> Div {
    v_flex().line_height(relative(1.4)).children(body.trim_end().split('\n').map(|line| match line.trim() {
        "" => div().h(px(6.)),
        _ => div().child(line.trim_end().to_owned()),
    }))
}

/// `2026-12-13T10:02:00Z` → `2026-12-13 10:02`.
pub fn time_label(created: &str) -> String {
    created.get(..16).map_or_else(|| created.to_owned(), |t| t.replacen('T', " ", 1))
}

/// Text on one line, at most `max` characters, with an ellipsis if cut.
pub fn excerpt(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

impl SceneEditor {
    // ---- State -------------------------------------------------------------

    /// Show these annotations; their ranges must refer to the current text.
    /// From now on the editor takes new annotations.
    pub fn set_annotations(&mut self, annotations: SceneAnnotations, cx: &mut Context<Self>) {
        self.annotations.annotations = annotations;
        self.annotations.enabled = true;
        self.refresh_annotations(cx);
    }

    /// The scene's annotations, with ranges into the current text.
    pub fn annotations(&self) -> &SceneAnnotations {
        &self.annotations.annotations
    }

    /// Take in a change to the scene's annotations made elsewhere (an
    /// agent's comment, merged into the file on save), keeping the ones
    /// here, unsaved changes included, with their exact ranges: a
    /// three-way merge ([`SceneAnnotations::merge`]) with `base` the
    /// annotations as the project held them before and `theirs` after,
    /// both attached to `saved`, the scene's prose as last saved. No prompt,
    /// and nothing to save: the workspace saves if there were changes here.
    pub fn merge_annotations(
        &mut self,
        base: &SceneAnnotations,
        theirs: &SceneAnnotations,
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
        self.hide_card(cx);
        self.refresh_annotations(cx);
    }

    /// The `link` and `no-link` overrides, for linking names.
    pub(super) fn link_overrides(&self) -> Vec<LinkOverride> {
        self.annotations.annotations.link_overrides()
    }

    /// After the text changed (the ranges moved already): new marks,
    /// revision marks included.
    pub(super) fn sync_annotation_marks(&mut self, cx: &mut Context<Self>) {
        let mut marks = self.annotations.marks();
        marks.extend(self.revision_marks(cx));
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
        cx.emit(SceneEditorEvent::AnnotationsChanged);
    }

    /// The selection, as a byte range into the Markdown source.
    pub fn selection(&self, cx: &App) -> Range<usize> {
        self.state.read(cx).selected_range()
    }

    /// What a new annotation attaches to: the selection, or else the word
    /// under the cursor. `None` on blank space.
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
    fn annotation_for_command(&self, want: impl Fn(&Annotation) -> bool, cx: &App) -> Option<String> {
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
        let id = self.annotations.annotations.add(annotation, range, &self.text);
        self.annotations_changed(cx);
        Some(id)
    }

    /// Put an annotation (an orphan, usually) at `range` of the current text.
    pub fn place_annotation(&mut self, id: &str, range: Range<usize>, cx: &mut Context<Self>) {
        if self.text.get(range.clone()).is_none() {
            return;
        }
        self.annotations.annotations.place(id, range, &self.text);
        self.annotations_changed(cx);
    }

    /// Delete an annotation and, for a comment, its replies, without asking
    /// (see [`Self::delete_annotation`]).
    pub fn remove_annotation(&mut self, id: &str, cx: &mut Context<Self>) {
        self.annotations.annotations.remove(id);
        self.annotations_changed(cx);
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
        let after = Placed { status, range: before.range.clone() };
        self.annotations.annotations.set_status(id, status);
        let step = self.state.update(cx, |state, _| state.push_undo_marker());
        self.annotations.history.insert(step, StatusChange { id: id.to_owned(), before, after });
        self.annotations_changed(cx);
    }

    /// The editor's history undid or redid a step: put back, or make again,
    /// the status change that went with it. The text is already as it was.
    pub(super) fn history_replayed(&mut self, event: &InputHistoryEvent, cx: &mut Context<Self>) {
        let Some(change) = self.annotations.history.get(&event.step).cloned() else { return };
        let to = if event.undo { change.before } else { change.after };
        let all = &mut self.annotations.annotations;
        if all.get(&change.id).is_none() {
            return; // Deleted since.
        }
        all.set_status(&change.id, to.status);
        // Placing it rewrites its quote from the text, so that a suggestion
        // undone is on its original text and can be applied again.
        if let Some(range) = to.range.filter(|r| self.text.get(r.clone()).is_some()) {
            all.place(&change.id, range, &self.text);
        }
        self.annotations_changed(cx);
    }

    /// Put the cursor at an annotation and show its card. Returns whether
    /// it is placed.
    pub fn reveal_annotation(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(range) = self.annotations.annotations.range(id) else { return false };
        self.set_cursor(range.start, window, cx);
        // Take the new selection now, so that the selection change doesn't
        // hide the card shown next.
        self.update_selection(cx);
        self.show_card(Target::Annotation { range, id: id.to_owned() }, cx);
        true
    }

    // ---- Hover cards -------------------------------------------------------

    /// The annotation a hover card can show at `offset` (see
    /// `links::Target`): an open comment or suggestion, a `no-link`
    /// override or a revision mark (while they are shown), whose range
    /// holds it.
    pub(super) fn annotation_target_at(&self, offset: usize) -> Option<Target> {
        let marks = self.revision.shown();
        let want = |a: &Annotation| is_open_note(a) || a.kind == Kind::NoLink || marks && is_mark(a);
        let (a, range) = self.annotations.at(offset, want)?;
        Some(Target::Annotation { range, id: a.id.clone() })
    }

    /// The key bound to `action` where the writer types, for hints.
    fn key_for(&self, action: &dyn Action, window: &Window, cx: &App) -> Option<SharedString> {
        let focus = self.state.read(cx).focus_handle(cx);
        window.highest_precedence_binding_for_action_in(action, &focus).map(|b| crate::picker::format_binding(&b))
    }

    /// A small button on a card, with its key in the tooltip.
    pub(super) fn card_button(
        &self,
        id: &'static str,
        label: &'static str,
        action: &dyn Action,
        window: &Window,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let tooltip: SharedString = match self.key_for(action, window, cx) {
            Some(keys) => format!("{label} ({keys})").into(),
            None => label.into(),
        };
        div()
            .debug_selector(move || id.into())
            .child(
                Button::new(id)
                    .xsmall()
                    .ghost()
                    .label(label)
                    .tooltip(tooltip)
                    .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx))),
            )
            .into_any_element()
    }

    /// The hover card for an annotation: a comment thread, a suggestion
    /// with Apply and Reject, or a `no-link` override with Remove.
    pub(super) fn render_annotation_card(&self, id: &str, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let a = self.annotations.annotations.get(id)?.clone();
        let range = self.annotations.annotations.range(id)?;
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let (danger, success) = (theme.danger, theme.success);
        let byline = |a: &Annotation| {
            h_flex()
                .gap_2()
                .items_baseline()
                .child(div().font_semibold().child(author_label(&a.author)))
                .child(div().text_xs().text_color(muted).child(time_label(&a.created)))
        };
        let card = self.card_frame("annotation-card", cx);
        let id = a.id.clone();
        let card = match a.kind {
            Kind::Comment => {
                let replies: Vec<Annotation> = self.annotations.annotations.replies(&id).cloned().collect();
                let buttons = h_flex()
                    .pt_1()
                    .gap_1()
                    .child(self.card_button("annotation-reply", "Reply", &ReplyToComment, window, cx, |_, window, cx| {
                        window.dispatch_action(Box::new(ReplyToComment), cx)
                    }))
                    .child(self.card_button("annotation-resolve", "Resolve", &ResolveComment, window, cx, {
                        let id = id.clone();
                        move |this, _, cx| this.set_annotation_status(&id, Status::Resolved, cx)
                    }))
                    .child(self.card_button("annotation-delete", "Delete", &DeleteAnnotation, window, cx, {
                        let id = id.clone();
                        move |this, window, cx| this.delete_annotation(&id, window, cx)
                    }));
                card.child(byline(&a))
                    .child(body_text(&a.body))
                    .children(replies.iter().map(|reply| {
                        v_flex()
                            .mt_1()
                            .pl_2()
                            .border_l_2()
                            .border_color(border)
                            .child(byline(reply))
                            .child(body_text(&reply.body))
                    }))
                    .child(buttons)
            }
            Kind::Suggestion => {
                let quote = self.text.get(range.clone()).unwrap_or_default().to_owned();
                let replacement = a.replacement.clone().unwrap_or_default();
                let change = h_flex()
                    .flex_wrap()
                    .gap_x_2()
                    .items_baseline()
                    .child(div().line_through().text_color(danger).child(excerpt(&quote, 120)))
                    .child(div().text_color(muted).child("→"))
                    .child(div().font_medium().text_color(success).child(if replacement.is_empty() {
                        "(delete)".to_owned()
                    } else {
                        excerpt(&replacement, 120)
                    }));
                let buttons = h_flex()
                    .pt_1()
                    .gap_1()
                    .child(self.card_button("annotation-apply", "Apply", &ApplySuggestion, window, cx, {
                        let id = id.clone();
                        move |this, window, cx| this.apply_suggestion(&id, window, cx)
                    }))
                    .child(self.card_button("annotation-reject", "Reject", &RejectSuggestion, window, cx, {
                        let id = id.clone();
                        move |this, _, cx| this.set_annotation_status(&id, Status::Rejected, cx)
                    }));
                card.child(byline(&a).child(div().text_xs().text_color(muted).child("suggests")))
                    .child(change)
                    .when(!a.body.is_empty(), |card| {
                        card.child(body_text(&a.body).text_xs().text_color(muted))
                    })
                    .child(buttons)
            }
            Kind::Revision => self.render_revision_card(&a, &range, card, window, cx),
            Kind::NoLink => card
                .child(div().font_semibold().child("Not linked here"))
                .child(div().text_xs().text_color(muted).child("Entity names in this text aren't linked."))
                .child(h_flex().pt_1().child(self.card_button(
                    "annotation-remove-link",
                    "Link again",
                    &RemoveLinkOverride,
                    window,
                    cx,
                    move |this, _, cx| this.remove_annotation(&id, cx),
                ))),
            _ => return None,
        };
        Some(card.into_any_element())
    }

    /// For an entity's card: "Linked by hand" and a way to remove the link,
    /// if a `link` override made this link.
    pub(super) fn render_link_override_footer(
        &self,
        range: &Range<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (a, _) = self.annotations.at(range.start, |a| a.kind == Kind::Link)?;
        if self.annotations.annotations.range(&a.id).as_ref() != Some(range) {
            return None;
        }
        let id = a.id.clone();
        let muted = cx.theme().muted_foreground;
        let remove = self.card_button("annotation-remove-link", "Remove link", &RemoveLinkOverride, window, cx, {
            move |this, _, cx| this.remove_annotation(&id, cx)
        });
        Some(
            h_flex()
                .pt_1()
                .gap_2()
                .items_center()
                .child(div().flex_1().text_xs().text_color(muted).child("Linked by hand"))
                .child(remove)
                .into_any_element(),
        )
    }

    // ---- Commands ----------------------------------------------------------

    /// Apply a suggestion as one undo step, which undo reverses for the
    /// suggestion too. If the text there changed since it was made, ask
    /// first, showing what's there now.
    pub fn apply_suggestion(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.annotations.annotations.suggestion_edit(id, &self.text) {
            Ok((range, replacement)) => self.apply_suggestion_edit(id, range, replacement, window, cx),
            Err(ApplyError::Changed { now }) => {
                let Some(a) = self.annotations.annotations.get(id) else { return };
                let quote = a.anchor.as_ref().map(|q| q.quote.clone()).unwrap_or_default();
                let replacement = a.replacement.clone().unwrap_or_default();
                let this = cx.entity().downgrade();
                let id = id.to_owned();
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, id) = (this.clone(), id.clone());
                    alert
                        .confirm()
                        .title("The text has changed since this suggestion")
                        .description(format!(
                            "It was made for “{}”; the text there is now “{}”. Replace it with “{}”?",
                            excerpt(&quote, 80),
                            excerpt(&now, 80),
                            excerpt(&replacement, 80),
                        ))
                        .ok_text("Apply anyway")
                        .on_ok(move |_, window, cx| {
                            this.update(cx, |this, cx| {
                                let a = this.annotations.annotations.get(&id);
                                let replacement = a.and_then(|a| a.replacement.clone());
                                let range = this.annotations.annotations.range(&id);
                                if let (Some(range), Some(replacement)) = (range, replacement) {
                                    this.apply_suggestion_edit(&id, range, replacement, window, cx);
                                }
                            })
                            .ok();
                            true
                        })
                });
            }
            Err(ApplyError::Orphaned | ApplyError::NotASuggestion) => {}
        }
    }

    fn apply_suggestion_edit(
        &mut self,
        id: &str,
        range: Range<usize>,
        replacement: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new = range.start..range.start + replacement.len();
        let before = Placed { status: self.placed(id).map_or(Status::Open, |p| p.status), range: Some(range.clone()) };
        let last = self.state.read(cx).last_undo_step();
        self.apply(Edit { range, text: replacement, selection: new.end..new.end }, window, cx);
        // The edit is an undo step of its own (an atomic one); the change of
        // status goes with it. No new step: the text didn't change.
        let step = self.state.read(cx).last_undo_step();
        if let Some(step) = step.filter(|_| step != last) {
            let after = Placed { status: Status::Applied, range: Some(new.clone()) };
            self.annotations.history.insert(step, StatusChange { id: id.to_owned(), before, after });
        }
        self.annotations.annotations.set_status(id, Status::Applied);
        // The edit reaches the annotations with the input's events, after
        // this; then the suggestion is put on its replacement.
        let id = id.to_owned();
        cx.defer_in(window, move |this, _, cx| {
            if this.text.get(new.clone()).is_some() {
                this.annotations.annotations.place(&id, new, &this.text);
            }
            this.annotations_changed(cx);
        });
    }

    fn on_resolve_comment(&mut self, _: &ResolveComment, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.annotation_for_command(is_comment_thread, cx) {
            self.set_annotation_status(&id, Status::Resolved, cx);
        }
    }

    /// The suggestion or revision mark Apply and Reject (Accept and Revert
    /// on a mark) act on.
    fn suggestion_or_mark(&self, cx: &App) -> Option<(String, bool)> {
        let marks = self.revision.shown();
        let id = self.annotation_for_command(|a| is_open_suggestion(a) || marks && is_mark(a), cx)?;
        let mark = self.annotations.annotations.get(&id).is_some_and(is_mark);
        Some((id, mark))
    }

    fn on_apply_suggestion(&mut self, _: &ApplySuggestion, window: &mut Window, cx: &mut Context<Self>) {
        match self.suggestion_or_mark(cx) {
            Some((id, true)) => self.accept_revision_mark(&id, cx),
            Some((id, false)) => self.apply_suggestion(&id, window, cx),
            None => {}
        }
    }

    fn on_reject_suggestion(&mut self, _: &RejectSuggestion, window: &mut Window, cx: &mut Context<Self>) {
        match self.suggestion_or_mark(cx) {
            Some((id, true)) => self.revert_revision_mark(&id, window, cx),
            Some((id, false)) => self.set_annotation_status(&id, Status::Rejected, cx),
            None => {}
        }
    }

    fn on_delete_annotation(&mut self, _: &DeleteAnnotation, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.annotation_for_command(is_deletable, cx) {
            self.delete_annotation(&id, window, cx);
        }
    }

    fn on_remove_link_override(&mut self, _: &RemoveLinkOverride, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.annotation_for_command(is_link_override, cx) {
            self.remove_annotation(&id, cx);
        }
    }

    fn on_next_annotation(&mut self, _: &NextAnnotation, window: &mut Window, cx: &mut Context<Self>) {
        self.step_annotation(true, window, cx);
    }

    fn on_previous_annotation(&mut self, _: &PreviousAnnotation, window: &mut Window, cx: &mut Context<Self>) {
        self.step_annotation(false, window, cx);
    }

    /// Move to the next or previous open comment or suggestion, wrapping
    /// around, and show its card.
    fn step_annotation(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.annotations.navigable();
        let at = self.selection(cx).start;
        let found = if forward {
            all.iter().find(|(_, r)| r.start > at).or_else(|| all.first())
        } else {
            all.iter().rev().find(|(_, r)| r.start < at).or_else(|| all.last())
        };
        if let Some((id, _)) = found.cloned() {
            self.reveal_annotation(&id, window, cx);
        }
    }

    /// The range a link override goes on, and what's linked there now: the
    /// selection, or else the name under the cursor.
    fn link_override_range(&self, cx: &App) -> Option<(Range<usize>, Option<Target>)> {
        let selection = self.selection(cx);
        if !selection.is_empty() {
            return Some((selection, None));
        }
        let at = selection.start;
        let name = self
            .links
            .as_ref()
            .and_then(|_| self.target_at(at))
            .filter(|t| matches!(t, Target::Entity { .. } | Target::Ambiguous { .. }));
        match name {
            Some(target) => Some((target.range().clone(), Some(target))),
            None => self.annotation_range(cx).map(|r| (r, None)),
        }
    }

    /// Replace the link overrides that overlap `range` with `annotation`.
    fn set_link_override(&mut self, range: Range<usize>, annotation: Annotation, cx: &mut Context<Self>) {
        let overlapping: Vec<String> = self
            .annotations
            .annotations
            .iter()
            .filter(|(a, r)| is_link_override(a) && r.is_some_and(|r| r.start < range.end && range.start < r.end))
            .map(|(a, _)| a.id.clone())
            .collect();
        for id in overlapping {
            self.annotations.annotations.remove(&id);
        }
        self.add_annotation(annotation, Some(range), cx);
    }

    fn on_dont_link_here(&mut self, _: &DontLinkHere, _: &mut Window, cx: &mut Context<Self>) {
        if !self.annotations.enabled {
            return;
        }
        let Some((range, _)) = self.link_override_range(cx) else { return };
        self.set_link_override(range, Annotation::new(Kind::NoLink, AUTHOR_HUMAN), cx);
    }

    /// `LinkSelectionToEntity`: pick an entity (an ambiguous name's
    /// candidates first) and link the selection or name to it.
    fn on_link_selection(&mut self, _: &LinkSelectionToEntity, window: &mut Window, cx: &mut Context<Self>) {
        if !self.annotations.enabled {
            return;
        }
        let Some(cards) = self.entity_cards() else { return };
        let Some((range, name)) = self.link_override_range(cx) else { return };
        let (current, candidates) = match &name {
            Some(Target::Entity { id, .. }) => (Some(id.clone()), Vec::new()),
            Some(Target::Ambiguous { name, .. }) => (None, self.ambiguous_entities(*name)),
            _ => (None, Vec::new()),
        };
        let mut entities: Vec<_> = cards.values().collect();
        entities.sort_by_cached_key(|c| (!candidates.contains(&c.id), c.name.to_lowercase()));
        let targets: Vec<Slug> = entities.iter().map(|c| c.id.clone()).collect();
        let items = entities
            .iter()
            .map(|c| {
                let mut detail = c.type_name.clone();
                if candidates.contains(&c.id) {
                    detail.push_str(" · uses this name");
                } else if current.as_ref() == Some(&c.id) {
                    detail.push_str(" · linked now");
                }
                PickerItem::new(c.name.clone()).detail(detail)
            })
            .collect();
        let quote = excerpt(self.text.get(range.clone()).unwrap_or_default(), 40);
        let this = cx.entity().downgrade();
        Picker::open(
            format!("Link “{quote}” to…"),
            items,
            move |ix, _, cx| {
                let target = targets[ix].clone();
                this.update(cx, |this, cx| {
                    let mut link = Annotation::new(Kind::Link, AUTHOR_HUMAN);
                    link.target = Some(target);
                    this.set_link_override(range, link, cx);
                })
                .ok();
            },
            window,
            cx,
        );
    }

    /// Register the annotation commands on the editor's root element.
    pub(super) fn annotation_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(Self::on_resolve_comment))
            .on_action(cx.listener(Self::on_apply_suggestion))
            .on_action(cx.listener(Self::on_reject_suggestion))
            .on_action(cx.listener(Self::on_delete_annotation))
            .on_action(cx.listener(Self::on_remove_link_override))
            .on_action(cx.listener(Self::on_next_annotation))
            .on_action(cx.listener(Self::on_previous_annotation))
            .on_action(cx.listener(Self::on_dont_link_here))
            .on_action(cx.listener(Self::on_link_selection))
    }
}
