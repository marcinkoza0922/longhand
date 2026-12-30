//! Retained previous edits, their inline comparisons and undo snapshots.

use std::collections::HashMap;
use std::ops::Range;

use gpui_base::input::InputHistoryEvent;
use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::{Annotation, MarkSnapshot};

use super::SceneEditor;
use super::annotations::{AcceptSuggestion, RejectSuggestion, excerpt, time_label};
use super::marks::{Mark, MarkKind};

mod caret;
mod commands;
mod passages;
#[cfg(test)]
mod tests;

actions!(
    scene_editor,
    [
        /// Keep the text of the revision mark under the cursor and drop the mark.
        AcceptRevisionMark,
        /// Put back the text the revision mark under the cursor replaced.
        RevertRevisionMark,
    ]
);

/// How thick a mark's underline is.
const UNDERLINE: f32 = 2.;

#[derive(Default)]
pub(super) struct RevisionLayer {
    passages: passages::History,
    /// The undo step the latest edits went to, the marks as they were when
    /// it started, and the marks its edits touched.
    step: Option<u64>,
    step_start: MarkSnapshot,
    decisions: Vec<longhand_core::annotation::Ignored>,
    retired: HashMap<u64, Vec<longhand_core::annotation::Ignored>>,
    touched: Vec<String>,
    /// Mark changes that are undo steps, by the step's id.
    history: HashMap<u64, MarkChange>,
    /// A revert's edit is on its way and drops this mark.
    pending_revert: Option<String>,
}

/// The marks an undo step touched, before and after it.
struct MarkChange {
    ids: Vec<String>,
    before: MarkSnapshot,
    after: MarkSnapshot,
}

/// Whether an annotation is a revision mark (the hover card, the commands).
pub(super) fn is_mark(a: &Annotation) -> bool {
    a.is_revision()
}

impl SceneEditor {
    // ---- Drawing -----------------------------------------------------------

    /// Underlines for the marks with text, in the muted foreground.
    pub(super) fn revision_decorations(&self, cx: &App) -> Vec<TextDecoration> {
        if !self.visibility.revisions() {
            return Vec::new();
        }
        (self.annotations.annotations.iter())
            .filter(|(a, _)| a.is_revision())
            .filter_map(|(_, r)| {
                let range = r.filter(|r| !r.is_empty())?.clone();
                let color = crate::theme::document::theme(cx).muted_foreground;
                let underline =
                    UnderlineStyle { thickness: px(UNDERLINE), color: Some(color.opacity(0.9)), wavy: false };
                Some(TextDecoration::new(range, HighlightStyle { underline: Some(underline), ..Default::default() }))
            })
            .collect()
    }

    /// Gutter and ruler marks for the revision marks, empty ones included.
    pub(super) fn revision_marks(&self, cx: &App) -> Vec<Mark> {
        if !self.visibility.revisions() {
            return Vec::new();
        }
        (self.annotations.annotations.iter())
            .filter(|(a, _)| a.is_revision())
            .filter_map(|(_, r)| Some(Mark { range: r?.clone(), kind: MarkKind::Revision(crate::theme::document::theme(cx).muted_foreground) }))
            .collect()
    }

    /// The hover card for a revision mark: the original struck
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
        let color = cx.theme().muted_foreground;
        let now = self.text.get(range.clone()).unwrap_or_default().to_owned();
        let original = mark.original.clone().unwrap_or_default();
        let what = match (original.is_empty(), now.is_empty()) {
            (true, _) => "added",
            (false, true) => "deleted",
            (false, false) => "changed",
        };
        let change = h_flex()
            .child("Before")
            .when(original.is_empty(), |row| row.child("—"))

            .flex_wrap()
            .gap_x_2()
            .items_baseline()
            .when(!original.is_empty(), |this| {
                this.child(div().line_through().text_color(danger).child(excerpt(&original, 160)))
            })
            .child(div().text_color(muted).child("Current"))
            .when(now.is_empty(), |row| row.child("—"))
            .when(!now.is_empty(), |this| {
                this.child(div().font_medium().text_color(success).child(excerpt(&now, 160)))
            });
        let id = mark.id.clone();
        let reviewed = mark.clone();
        let location = range.clone();
        let buttons = h_flex()
            .pt_1()
            .gap_1()
            .child(self.card_button("revision-accept", "Keep change", &AcceptSuggestion, window, cx, {
                let id = id.clone();
                move |this, _, cx| this.accept_revision_mark(&id, cx)
            }))
            .child(self.card_button("revision-revert", "Revert change", &RejectSuggestion, window, cx, {
                move |this, window, cx| {
                    if this.annotations.annotations.get(&id) == Some(&reviewed) && this.annotations.annotations.range(&id) == Some(location.clone()) {
                        this.revert_revision_mark(&id, window, cx);
                    }
                }
            }));
        super::annotations::glow_card(card, color).child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().flex_none().size(px(8.)).rounded_full().bg(color))
                .child(div().font_semibold().child("Previous edit"))
                .child(div().text_xs().text_color(muted).child(format!("{what} · {} · {}", super::annotations::author_label(&mark.author), time_label(&mark.created)))),
        )
        .child(change)
        .child(buttons)
    }

    // ---- Following edits ---------------------------------------------------

    /// Before a batch of edits: start a new undo step's record if the edits
    /// went to a new one.
    pub(super) fn begin_revision_edits(&mut self, replay: bool, cx: &App) {
        if replay {
            return;
        }
        let step = self.state.read(cx).last_undo_step();
        if step.is_none() || step != self.revision.step {
            self.revision.step = step;
            self.revision.passages.begin(&self.annotations.annotations, &self.findings.passages);
            self.revision.decisions = self.annotations().ignored().to_vec();
            self.revision.step_start = self.annotations.annotations.revision_marks();
            self.revision.touched.clear();
        }
    }

    pub(super) fn follow_edit(&mut self, range: Range<usize>, new_len: usize) {
        let touched = self.annotations.edited(range, new_len);
        self.revision.touched.extend(touched);
    }

    /// After a batch of edits: finish a revert, and record what the undo
    /// step did to the marks.
    pub(super) fn end_revision_edits(&mut self, replay: bool) {
        if !replay && let Some(step) = self.revision.step {
            self.revision.passages.record_losses(step, &self.annotations.annotations, &self.findings.passages);
            let retired: Vec<_> = self.revision.decisions.iter().filter(|i|
                !self.annotations().ignored().iter().any(|current| current.id == i.id)).cloned().collect();
            if !retired.is_empty() { self.revision.retired.insert(step, retired); }
        }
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
        if event.undo && self.revision.passages.restore(
            event.step, &mut self.annotations.annotations, &mut self.findings.passages, &self.text,
        ) {
            self.sync_finding_marks(cx);
            self.annotations_changed(cx);
        }
        if let Some(retired) = self.revision.retired.get(&event.step) {
            let mut current = self.annotations().ignored().to_vec();
            current.retain(|i| !retired.iter().any(|old| old.id == i.id));
            if event.undo { current.extend(retired.iter().cloned()); }
            self.set_ignored(current, cx);
        }
        let Some(change) = self.revision.history.get(&event.step) else { return };
        let marks = if event.undo { &change.before } else { &change.after };
        let text = &self.text;
        let marks: MarkSnapshot =
            (marks.iter()).map(|(a, r)| (a.clone(), r.clone().filter(|r| text.get(r.clone()).is_some()))).collect();
        self.annotations.annotations.restore_revision_marks(&change.ids, &marks);
        self.annotations_changed(cx);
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
