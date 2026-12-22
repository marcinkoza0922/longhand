//! The annotation layer: the scene's live annotations as the editor holds
//! them (ranges, undo history of status changes), their decorations and
//! gutter marks, and which of them count as notes, threads, suggestions
//! and link overrides.

use std::collections::HashMap;
use std::ops::Range;

use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::theme::Theme;
use gpui_kit::*;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind, SceneAnnotations, Status};

use super::super::marks::{Mark, MarkKind};
use super::super::MarkSettings;

#[derive(Default)]
pub(in crate::editor) struct AnnotationLayer {
    pub(in crate::editor) annotations: SceneAnnotations,
    /// Whether this editor takes annotations (a scene's does).
    pub(super) enabled: bool,
    /// Status changes that are steps of the editor's undo history, by the
    /// step's id: undoing the step puts `before` back, redoing it `after`.
    pub(super) history: HashMap<u64, StatusChange>,
}

/// An annotation's status and place before and after a change that undo
/// reverses. Undo and redo restore the text exactly as it was around the
/// step, so the ranges recorded then are right again when it is replayed.
#[derive(Debug, Clone)]
pub(super) struct StatusChange {
    pub(super) id: String,
    pub(super) before: Placed,
    pub(super) after: Placed,
}

#[derive(Debug, Clone)]
pub(super) struct Placed {
    pub(super) status: Status,
    pub(super) range: Option<Range<usize>>,
}

impl AnnotationLayer {
    /// `range` (before the edit) was replaced by `new_len` bytes. Returns
    /// the revision marks it did more to than move.
    pub(in crate::editor) fn edited(&mut self, range: Range<usize>, new_len: usize) -> Vec<String> {
        self.annotations.apply_edit(range, new_len)
    }

    /// Whether this editor takes annotations (a scene's does).
    pub(in crate::editor) fn enabled(&self) -> bool {
        self.enabled
    }

    /// Backgrounds and underlines for comments, suggestions, TODOs and provisional text.
    pub(in crate::editor) fn decorations(&self, theme: &Theme, visible: MarkSettings) -> Vec<TextDecoration> {
        let comment = comment_style(theme);
        let suggestion = suggestion_style(theme);
        let todo = todo_style(theme);
        let provisional = provisional_style(theme);
        self.annotations
            .iter()
            .filter(|(a, _)| visible.annotation(&a.kind))
            .filter_map(|(a, range)| {
                let range = range.filter(|r| !r.is_empty() && a.status.is_open() && !a.is_reply())?;
                match a.kind {
                    Kind::Comment => Some(TextDecoration::new(range.clone(), comment)),
                    Kind::Suggestion => Some(TextDecoration::new(range.clone(), suggestion)),
                    Kind::Todo => Some(TextDecoration::new(range.clone(), todo)),
                    Kind::Provisional => Some(TextDecoration::new(range.clone(), provisional)),
                    Kind::Link | Kind::NoLink | Kind::Revision | Kind::NextTime | Kind::Cut
                    | Kind::SceneVersion | Kind::Bookmark | Kind::ReaderHighlight | Kind::Other(_) => None,
                }
            })
            .collect()
    }

    /// Gutter and ruler marks: open comments and suggestions, and closed ones.
    pub(super) fn marks(&self, visible: MarkSettings) -> Vec<Mark> {
        let mut marks: Vec<Mark> = self
            .annotations
            .iter()
            .filter(|(a, _)| !a.is_reply() && visible.annotation(&a.kind))
            .filter_map(|(a, range)| {
                let kind = Self::note_kind(a)?;
                Some(Mark { range: range?.clone(), kind })
            })
            .collect();
        marks.sort_by_key(|m| (m.range.start, m.range.end));
        marks
    }

    pub(in crate::editor) fn note_kind(a: &Annotation) -> Option<MarkKind> {
        match (&a.kind, a.status.is_open()) {
            (Kind::Todo, true) => Some(MarkKind::Todo),
            (Kind::Provisional, true) => Some(MarkKind::Provisional),
            (Kind::Comment, true) => Some(MarkKind::Comment),
            (Kind::Suggestion, true) => Some(MarkKind::Suggestion),
            (Kind::Comment | Kind::Suggestion, false) => Some(MarkKind::Closed),
            _ => None,
        }
    }

    /// The placed annotations that `want` accepts and whose range holds
    /// `offset` (counting both edges), smallest range first.
    pub(in crate::editor) fn at(&self, offset: usize, want: impl Fn(&Annotation) -> bool) -> Option<(&Annotation, Range<usize>)> {
        self.annotations
            .iter()
            .filter(|(a, _)| !a.is_reply() && want(a))
            .filter_map(|(a, r)| Some((a, r?.clone())))
            .filter(|(_, r)| r.start <= offset && offset <= r.end)
            .min_by_key(|(_, r)| r.len())
    }

    /// Open comments and suggestions that are placed, in text order.
    pub(super) fn navigable(&self) -> Vec<(String, Range<usize>)> {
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

/// An open comment (not a reply), suggestion, TODO or provisional mark.
pub(super) fn is_open_note(a: &Annotation) -> bool {
    a.status.is_open() && !a.is_reply() && matches!(a.kind, Kind::Comment | Kind::Suggestion | Kind::Todo | Kind::Provisional)
}

pub(in crate::editor) fn is_comment_thread(a: &Annotation) -> bool {
    a.kind == Kind::Comment && !a.is_reply() && a.status.is_open()
}

pub(super) fn is_open_suggestion(a: &Annotation) -> bool {
    a.kind == Kind::Suggestion && a.status.is_open()
}

pub(in crate::editor) fn is_link_override(a: &Annotation) -> bool {
    matches!(a.kind, Kind::Link | Kind::NoLink)
}

pub(in crate::editor) fn is_deletable(a: &Annotation) -> bool {
    is_open_note(a) || is_link_override(a)
}

/// Whether the writer made it (the app's own author, or none given).
pub(super) fn is_writers(a: &Annotation) -> bool {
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

fn todo_style(theme: &Theme) -> HighlightStyle {
    HighlightStyle {
        background_color: Some(theme.warning.opacity(0.24)),
        underline: Some(UnderlineStyle { thickness: px(2.), color: Some(theme.warning.opacity(0.95)), wavy: true }),
        ..Default::default()
    }
}

fn provisional_style(theme: &Theme) -> HighlightStyle {
    HighlightStyle {
        background_color: Some(theme.cyan.opacity(0.18)),
        underline: Some(UnderlineStyle { thickness: px(2.), color: Some(theme.cyan.opacity(0.9)), wavy: false }),
        ..Default::default()
    }
}

