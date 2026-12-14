//! Revision passes in the prose editor (`docs/design/revision-tools.md`,
//! "Revision passes in the app"): marking the writer's edits while a pass
//! is active, drawing the marks, and accepting or reverting them.
//!
//! - The workspace tells the editor the project's passes, the active one and
//!   whether marks are shown ([`SceneEditor::set_revision_passes`],
//!   [`SceneEditor::set_revision_pass`], [`SceneEditor::set_revision_marks_shown`]).
//! - Every edit of the scene's prose goes through [`SceneEditor::revision_edited`]:
//!   with a pass active it is marked (`SceneAnnotations::mark_edit`), else
//!   the annotations just follow it. Undo and redo replay edits without
//!   marking them (`InputEditsEvent::is_replay`, a vendored change); the
//!   marks an undo step touched are put back from snapshots instead
//!   ([`SceneEditor::revision_history_replayed`]), so an edit and its mark
//!   are one undo step. Accepting is a step of its own (an undo marker);
//!   reverting is an edit, not marked, that drops the mark with it.
//! - A mark's text is underlined in its pass's color; it gets a gutter icon
//!   and a ruler tick in the annotation lane. An empty mark (deleted text) is
//!   a thin caret-shaped bar ([`CaretMarks`]). Its hover card names the pass
//!   and shows the original struck through, with Accept and Revert, which the
//!   suggestion keys (Apply, Reject) also do on a mark.
//!
//! Only a scene's editor marks edits: an entity sheet's never gets
//! annotations, so it has nothing to mark.

use std::collections::HashMap;
use std::ops::Range;

use gpui_base::input::InputHistoryEvent;
use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::{Annotation, MarkSnapshot};
use longhand_core::format::Edit;

use super::SceneEditor;
use super::annotations::{ApplySuggestion, RejectSuggestion, excerpt, time_label};
use super::links::Target;
use super::marks::{Mark, MarkKind};

#[cfg(test)]
mod tests;

actions!(
    scene_editor,
    [
        /// Move to the next revision mark.
        NextRevisionMark,
        /// Move to the previous revision mark.
        PreviousRevisionMark,
        /// Keep the text of the revision mark under the cursor and drop the mark.
        AcceptRevisionMark,
        /// Put back the text the revision mark under the cursor replaced.
        RevertRevisionMark,
    ]
);

/// How thick a mark's underline is.
const UNDERLINE: f32 = 2.;
/// An empty mark's bar.
const CARET_WIDTH: f32 = 2.;

/// A pass's color: a slot of the semantic palette (`thread-1` …
/// `thread-8`). The one place the editor, the status bar and the inspector
/// turn a slot into a color.
pub fn pass_color(slot: &str, cx: &App) -> Hsla {
    // Until the theme's semantic palette (`crate::theme::semantic_color`)
    // is in, the story views' thread colors use the same slots.
    crate::story::colors::thread_color(Some(slot), 0, cx)
}

/// A revision pass as the editor shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassInfo {
    pub id: String,
    pub name: String,
    /// A palette slot ([`pass_color`]).
    pub color: String,
}

#[derive(Default)]
pub(super) struct RevisionLayer {
    passes: Vec<PassInfo>,
    /// The pass edits are marked with.
    active: Option<String>,
    hidden: bool,
    /// The undo step the latest edits went to, the marks as they were when
    /// it started, and the marks its edits touched.
    step: Option<u64>,
    step_start: MarkSnapshot,
    touched: Vec<String>,
    /// Mark changes that are undo steps, by the step's id.
    history: HashMap<u64, MarkChange>,
    /// A revert's edit is on its way: not marked, and it drops this mark.
    pending_revert: Option<String>,
}

/// The marks an undo step touched, before and after it.
struct MarkChange {
    ids: Vec<String>,
    before: MarkSnapshot,
    after: MarkSnapshot,
}

impl RevisionLayer {
    pub(super) fn pass(&self, id: Option<&str>) -> Option<&PassInfo> {
        self.passes.iter().find(|p| Some(p.id.as_str()) == id)
    }

    /// A mark's color: its pass's, or muted for a pass that's gone.
    fn color(&self, mark: &Annotation, cx: &App) -> Hsla {
        match self.pass(mark.pass.as_deref()) {
            Some(pass) => pass_color(&pass.color, cx),
            None => cx.theme().muted_foreground,
        }
    }

    pub(super) fn shown(&self) -> bool {
        !self.hidden
    }
}

/// Whether an annotation is a revision mark (the hover card, the commands).
pub(super) fn is_mark(a: &Annotation) -> bool {
    a.is_revision()
}

impl SceneEditor {
    // ---- Settings ----------------------------------------------------------

    /// The project's passes, for names and colors.
    pub fn set_revision_passes(&mut self, passes: Vec<PassInfo>, cx: &mut Context<Self>) {
        if self.revision.passes != passes {
            self.revision.passes = passes;
            self.refresh_revision(cx);
        }
    }

    /// The pass edits are marked with from now on; `None` stops marking.
    pub fn set_revision_pass(&mut self, pass: Option<String>, cx: &mut Context<Self>) {
        self.revision.active = pass;
        cx.notify();
    }

    /// Show or hide revision marks (they are still made and kept).
    pub fn set_revision_marks_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.revision.hidden == shown {
            self.revision.hidden = !shown;
            self.hide_card(cx);
            self.refresh_revision(cx);
        }
    }

    fn refresh_revision(&mut self, cx: &mut Context<Self>) {
        self.sync_annotation_marks(cx);
        self.restyle(cx);
        cx.notify();
    }

    // ---- Drawing -----------------------------------------------------------

    /// Underlines for the marks with text, in their passes' colors.
    pub(super) fn revision_decorations(&self, cx: &App) -> Vec<TextDecoration> {
        if self.revision.hidden {
            return Vec::new();
        }
        (self.annotations.annotations.iter())
            .filter(|(a, _)| a.is_revision())
            .filter_map(|(a, r)| {
                let range = r.filter(|r| !r.is_empty())?.clone();
                let color = self.revision.color(a, cx);
                let underline =
                    UnderlineStyle { thickness: px(UNDERLINE), color: Some(color.opacity(0.9)), wavy: false };
                Some(TextDecoration::new(range, HighlightStyle { underline: Some(underline), ..Default::default() }))
            })
            .collect()
    }

    /// Gutter and ruler marks for the revision marks, empty ones included.
    pub(super) fn revision_marks(&self, cx: &App) -> Vec<Mark> {
        if self.revision.hidden {
            return Vec::new();
        }
        (self.annotations.annotations.iter())
            .filter(|(a, _)| a.is_revision())
            .filter_map(|(a, r)| Some(Mark { range: r?.clone(), kind: MarkKind::Revision(self.revision.color(a, cx)) }))
            .collect()
    }

    /// The empty marks' bars, drawn over the text.
    pub(super) fn render_caret_marks(&self, cx: &App) -> CaretMarks {
        let points = if self.revision.hidden {
            Vec::new()
        } else {
            (self.annotations.annotations.iter())
                .filter(|(a, _)| a.is_revision())
                .filter_map(|(a, r)| r.filter(|r| r.is_empty()).map(|r| (r.start, self.revision.color(a, cx))))
                .collect()
        };
        CaretMarks { state: self.state.clone(), points }
    }

    /// The hover card for a revision mark: the pass, the original struck
    /// through and the text now, Accept and Revert.
    pub(super) fn render_revision_card(
        &self,
        mark: &Annotation,
        range: &Range<usize>,
        card: Stateful<Div>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let (muted, danger, success) = (theme.muted_foreground, theme.danger, theme.success);
        let color = self.revision.color(mark, cx);
        let pass = self
            .revision
            .pass(mark.pass.as_deref())
            .map_or_else(|| format!("Pass “{}” (deleted)", mark.pass.as_deref().unwrap_or("?")), |p| p.name.clone());
        let now = self.text.get(range.clone()).unwrap_or_default().to_owned();
        let original = mark.original.clone().unwrap_or_default();
        let what = match (original.is_empty(), now.is_empty()) {
            (true, _) => "added",
            (false, true) => "deleted",
            (false, false) => "changed",
        };
        let change = h_flex()
            .flex_wrap()
            .gap_x_2()
            .items_baseline()
            .when(!original.is_empty(), |this| {
                this.child(div().line_through().text_color(danger).child(excerpt(&original, 160)))
            })
            .when(!original.is_empty() && !now.is_empty(), |this| this.child(div().text_color(muted).child("→")))
            .when(!now.is_empty(), |this| {
                this.child(div().font_medium().text_color(success).child(excerpt(&now, 160)))
            });
        let id = mark.id.clone();
        let buttons = h_flex()
            .pt_1()
            .gap_1()
            .child(self.card_button("revision-accept", "Accept", &ApplySuggestion, window, cx, {
                let id = id.clone();
                move |this, _, cx| this.accept_revision_mark(&id, cx)
            }))
            .child(self.card_button("revision-revert", "Revert", &RejectSuggestion, window, cx, {
                move |this, window, cx| this.revert_revision_mark(&id, window, cx)
            }));
        card.child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().flex_none().size(px(8.)).rounded_full().bg(color))
                .child(div().font_semibold().child(pass))
                .child(div().text_xs().text_color(muted).child(format!("{what} · {}", time_label(&mark.created)))),
        )
        .child(change)
        .child(buttons)
    }

    // ---- Following edits ---------------------------------------------------

    /// Before a batch of edits: start a new undo step's record if the edits
    /// went to a new one. Returns the pass to mark them with: none for
    /// undo and redo, a revert, or an editor without annotations.
    pub(super) fn begin_revision_edits(&mut self, replay: bool, cx: &App) -> Option<String> {
        if replay || !self.annotations.enabled() {
            return None;
        }
        let step = self.state.read(cx).last_undo_step();
        if step.is_none() || step != self.revision.step {
            self.revision.step = step;
            self.revision.step_start = self.annotations.annotations.revision_marks();
            self.revision.touched.clear();
        }
        if self.revision.pending_revert.is_some() {
            return None;
        }
        self.revision.active.clone()
    }

    /// One edit while `pass` is active: `range` of `before` became
    /// `new_text`. The annotations follow it and it is marked.
    pub(super) fn mark_revision_edit(&mut self, before: &str, range: Range<usize>, new_text: &str, pass: &str) {
        let touched = self.annotations.annotations.mark_edit(before, range, new_text, pass);
        self.revision.touched.extend(touched);
    }

    /// One edit, not marked: `range` was replaced by `new_len` bytes. The
    /// annotations follow it.
    pub(super) fn follow_edit(&mut self, range: Range<usize>, new_len: usize) {
        let touched = self.annotations.edited(range, new_len);
        self.revision.touched.extend(touched);
    }

    /// After a batch of edits: finish a revert, and record what the undo
    /// step did to the marks.
    pub(super) fn end_revision_edits(&mut self, replay: bool) {
        if replay || !self.annotations.enabled() {
            return;
        }
        if let Some(id) = self.revision.pending_revert.take()
            && self.annotations.annotations.accept_mark(&id)
        {
            self.revision.touched.push(id);
        }
        let Some(step) = self.revision.step.filter(|_| !self.revision.touched.is_empty()) else { return };
        let mut ids = self.revision.touched.clone();
        ids.sort();
        ids.dedup();
        let pick =
            |marks: MarkSnapshot| marks.into_iter().filter(|(a, _)| ids.contains(&a.id)).collect::<MarkSnapshot>();
        let before = pick(self.revision.step_start.clone());
        let after = pick(self.annotations.annotations.revision_marks());
        self.revision.history.insert(step, MarkChange { ids, before, after });
    }

    /// The editor's history undid or redid a step: put the marks it touched
    /// back as they were before or after it. The text is already as it was.
    pub(super) fn revision_history_replayed(&mut self, event: &InputHistoryEvent, cx: &mut Context<Self>) {
        self.revision.step = None;
        let Some(change) = self.revision.history.get(&event.step) else { return };
        let marks = if event.undo { &change.before } else { &change.after };
        let text = &self.text;
        let marks: MarkSnapshot =
            (marks.iter()).map(|(a, r)| (a.clone(), r.clone().filter(|r| text.get(r.clone()).is_some()))).collect();
        self.annotations.annotations.restore_revision_marks(&change.ids, &marks);
        self.annotations_changed(cx);
    }

    // ---- Commands ----------------------------------------------------------

    /// Accept a mark, as a step of the undo history.
    pub fn accept_revision_mark(&mut self, id: &str, cx: &mut Context<Self>) {
        let before: MarkSnapshot =
            self.annotations.annotations.revision_marks().into_iter().filter(|(a, _)| a.id == id).collect();
        if !self.annotations.annotations.accept_mark(id) {
            return;
        }
        let step = self.state.update(cx, |state, _| state.push_undo_marker());
        self.revision.step = None;
        self.revision.history.insert(step, MarkChange { ids: vec![id.to_owned()], before, after: Vec::new() });
        self.annotations_changed(cx);
    }

    /// Accept every mark of a pass in this scene, as one undo step. Returns
    /// how many.
    pub fn accept_revision_pass(&mut self, pass: &str, cx: &mut Context<Self>) -> usize {
        let before: MarkSnapshot = (self.annotations.annotations.revision_marks().into_iter())
            .filter(|(a, _)| a.pass.as_deref() == Some(pass))
            .collect();
        let ids = self.annotations.annotations.accept_pass(pass);
        if ids.is_empty() {
            return 0;
        }
        let step = self.state.update(cx, |state, _| state.push_undo_marker());
        self.revision.step = None;
        let n = ids.len();
        self.revision.history.insert(step, MarkChange { ids, before, after: Vec::new() });
        self.annotations_changed(cx);
        n
    }

    /// Revert a mark: put its original back, as one undo step with the mark
    /// dropped. The edit isn't marked, even with a pass active.
    pub fn revert_revision_mark(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((range, original)) = self.annotations.annotations.revert_edit(id) else { return };
        if self.text.get(range.clone()) == Some(original.as_str()) {
            return self.accept_revision_mark(id, cx);
        }
        self.revision.pending_revert = Some(id.to_owned());
        let end = range.start + original.len();
        self.apply(Edit { range, text: original, selection: end..end }, window, cx);
    }

    /// The marks in text order, for moving between them.
    fn navigable_marks(&self) -> Vec<(String, Range<usize>)> {
        let mut marks: Vec<_> = (self.annotations.annotations.iter())
            .filter(|(a, _)| a.is_revision())
            .filter_map(|(a, r)| Some((a.id.clone(), r?.clone())))
            .collect();
        marks.sort_by_key(|(_, r)| (r.start, r.end));
        marks
    }

    /// Move to the next or previous mark, wrapping around, and show its card.
    fn step_revision_mark(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.revision.hidden {
            return;
        }
        let all = self.navigable_marks();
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

    /// The mark a command acts on: the one whose card is shown, else the
    /// smallest under the cursor.
    pub(super) fn mark_for_command(&self, cx: &App) -> Option<String> {
        if !self.revision.shown() {
            return None;
        }
        if let Some(Target::Annotation { id, .. }) = self.shown_card()
            && self.annotations.annotations.get(id).is_some_and(is_mark)
        {
            return Some(id.clone());
        }
        let offset = self.selection(cx).start;
        self.annotations.at(offset, is_mark).map(|(a, _)| a.id.clone())
    }

    fn on_next_revision_mark(&mut self, _: &NextRevisionMark, window: &mut Window, cx: &mut Context<Self>) {
        self.step_revision_mark(true, window, cx);
    }

    fn on_previous_revision_mark(&mut self, _: &PreviousRevisionMark, window: &mut Window, cx: &mut Context<Self>) {
        self.step_revision_mark(false, window, cx);
    }

    fn on_accept_revision_mark(&mut self, _: &AcceptRevisionMark, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.mark_for_command(cx) {
            self.accept_revision_mark(&id, cx);
        }
    }

    fn on_revert_revision_mark(&mut self, _: &RevertRevisionMark, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.mark_for_command(cx) {
            self.revert_revision_mark(&id, window, cx);
        }
    }

    /// Register the revision commands on the editor's root element.
    pub(super) fn revision_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(Self::on_next_revision_mark))
            .on_action(cx.listener(Self::on_previous_revision_mark))
            .on_action(cx.listener(Self::on_accept_revision_mark))
            .on_action(cx.listener(Self::on_revert_revision_mark))
    }
}

/// Empty marks, drawn over the text as thin bars where text was deleted,
/// with a short foot so they don't read as the cursor. Laid out in
/// prepaint, after the editor's, from its text positions in the same frame.
pub(super) struct CaretMarks {
    state: Entity<gpui_kit::component::input::EditorState>,
    /// Offsets, with their colors.
    points: Vec<(usize, Hsla)>,
}

impl Element for CaretMarks {
    type RequestLayoutState = ();
    type PrepaintState = Vec<(Bounds<Pixels>, Hsla)>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let state = self.state.read(cx);
        (self.points.iter()).filter_map(|(at, color)| Some((state.range_to_bounds(&(*at..*at))?, *color))).collect()
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        carets: &mut Self::PrepaintState,
        window: &mut Window,
        _: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for (at, color) in carets.iter() {
                let height = at.size.height;
                let bar = Bounds::new(
                    point(at.left() - px(CARET_WIDTH / 2.), at.top() + height * 0.12),
                    size(px(CARET_WIDTH), height * 0.76),
                );
                let foot = Bounds::new(
                    point(at.left() - px(3.), bar.bottom() - px(CARET_WIDTH)),
                    size(px(6.), px(CARET_WIDTH)),
                );
                window.paint_quad(fill(bar, *color));
                window.paint_quad(fill(foot, *color));
            }
        });
    }
}

/// Excerpts for lists, which quote the text now above it: what a mark
/// changed, on one line.
pub fn mark_summary(mark: &Annotation, now: &str, max: usize) -> String {
    let original = mark.original.as_deref().unwrap_or_default();
    match (original.is_empty(), now.is_empty()) {
        (true, _) => "added".to_owned(),
        (false, true) => format!("deleted “{}”", excerpt(original, max)),
        (false, false) => format!("was “{}”", excerpt(original, max)),
    }
}
