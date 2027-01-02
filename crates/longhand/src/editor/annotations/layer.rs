//! The annotation layer: the document's live annotations as the editor holds
//! them (ranges, undo history of status changes), their decorations and
//! gutter marks, and which of them count as notes, threads, suggestions
//! and link overrides.

use std::collections::HashMap;
use std::ops::Range;

use gpui_kit::component::input::{RangeDecoration, RangeDecorationStyle, TextDecoration, TextDecorationCollection};
use gpui_kit::component::theme::Theme;
use gpui_kit::*;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, DraftSnapshot, Kind, DocumentAnnotations, Status};
use longhand_theme::Color as ThemeColor;

use super::super::marks::{Mark, MarkKind};
use super::super::MarkSettings;

#[derive(Default)]
pub(in crate::editor) struct AnnotationLayer {
    pub(in crate::editor) dissolve: Option<super::dissolve::Dissolve>,
    pub(super) dissolve_layer: Option<TextDecorationCollection>,
    pub(in crate::editor) annotations: DocumentAnnotations,
    /// Whether this editor takes annotations (a document's does).
    pub(super) enabled: bool,
    /// Status changes that are steps of the editor's undo history, by the
    /// step's id: undoing the step puts `before` back, redoing it `after`.
    pub(super) history: HashMap<u64, StatusChange>,
    /// TODO/provisional draft mark changes that are steps of the editor's undo
    /// history, by step id.
    pub(in crate::editor) highlights: HashMap<u64, longhand_core::annotation::HighlightChange>,
    pub(super) draft_history: HashMap<u64, DraftChange>,
}

/// Snapshot of draft marks touched by one undo step.
#[derive(Debug, Clone)]
pub(super) struct DraftChange {
    pub(super) ids: Vec<String>,
    pub(super) before: DraftSnapshot,
    pub(super) after: DraftSnapshot,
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
    /// Record the diff between two draft-mark snapshots against an undo step.
    pub(super) fn record_draft_change(&mut self, step: u64, before: DraftSnapshot, after: DraftSnapshot) {
        let mut ids: Vec<String> = before
            .iter()
            .chain(after.iter())
            .filter(|entry| {
                let id = &entry.0.id;
                let in_before = before.iter().find(|(a, _)| &a.id == id);
                let in_after = after.iter().find(|(a, _)| &a.id == id);
                in_before != in_after
            })
            .map(|(a, _)| a.id.clone())
            .collect();
        ids.sort();
        ids.dedup();
        if ids.is_empty() {
            return;
        }
        let before = before.into_iter().filter(|(a, _)| ids.contains(&a.id)).collect();
        let after = after.into_iter().filter(|(a, _)| ids.contains(&a.id)).collect();
        self.draft_history.insert(step, DraftChange { ids, before, after });
    }

    /// `range` (before the edit) was replaced by `new_len` bytes.
    pub(in crate::editor) fn edited(&mut self, range: Range<usize>, new_len: usize) {
        self.annotations.apply_edit(range, new_len);
    }

    /// Whether this editor takes annotations (a document's does).
    pub(in crate::editor) fn enabled(&self) -> bool {
        self.enabled
    }

    /// Backgrounds for comments, underlines for suggestions, and
    /// contrast-checked text color for TODOs and provisional text.
    /// Draft marks are not underlined, so spelling and grammar underlines
    /// show normally inside them.
    pub(in crate::editor) fn decorations(&self, theme: &Theme, visible: MarkSettings) -> Vec<TextDecoration> {
        let comment = comment_style(theme);
        let suggestion = suggestion_style(theme, 1.);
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
                    Kind::Link | Kind::NoLink | Kind::NextTime | Kind::Cut
                    | Kind::SceneVersion | Kind::ReaderHighlight | Kind::Other(_) => None,
                }
            })
            .collect()
    }

    /// Rounded filled box backgrounds and borders for open TODO and provisional
    /// passages so unfinished draft text reads clearly apart from prose,
    /// comments and links.
    pub(in crate::editor) fn range_decorations(&self, cx: &App, visible: MarkSettings) -> Vec<RangeDecoration> {
        let theme = crate::theme::document::theme(cx);
        let todo = draft_box_palette(theme.warning, theme, TODO_FILL_ALPHA, 0.95);
        let provisional = draft_box_palette(theme.cyan, theme, PROVISIONAL_FILL_ALPHA, 0.9);
        let radius = px(4.);
        let padding = px(2.);
        let mut out = Vec::new();
        for (a, range) in self.annotations.iter().filter(|(a, _)| visible.annotation(&a.kind)) {
            let Some(range) = range.filter(|r| !r.is_empty() && a.status.is_open() && !a.is_reply()) else {
                continue;
            };
            let palette = match a.kind {
                Kind::ReaderHighlight => {
                    let fill = super::super::highlight::ink(a.highlight_color(), cx)
                        .opacity(super::super::highlight::OPACITY);
                    out.push(RangeDecoration::new(range.clone()).with_style(RangeDecorationStyle::Overlay).with_color(fill));
                    continue;
                }
                Kind::Todo => todo,
                Kind::Provisional => provisional,
                Kind::Comment | Kind::Suggestion | Kind::Link | Kind::NoLink
                | Kind::NextTime | Kind::Cut | Kind::SceneVersion
                | Kind::Other(_) => continue,
            };
            out.push(
                RangeDecoration::new(range.clone())
                    .with_style(RangeDecorationStyle::Fill)
                    .with_color(palette.fill)
                    .with_corner_radius(radius)
                    .with_padding(padding),
            );
            out.push(
                RangeDecoration::new(range.clone())
                    .with_style(RangeDecorationStyle::Frame)
                    .with_color(palette.border)
                    .with_corner_radius(radius)
                    .with_padding(padding),
            );
        }
        out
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
            (Kind::NextTime, true) => Some(MarkKind::Reminder),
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

pub(super) fn suggestion_style(theme: &Theme, opacity: f32) -> HighlightStyle {
    HighlightStyle {
        underline: Some(UnderlineStyle { thickness: px(2.), color: Some(theme.green.opacity(0.8 * opacity)), wavy: false }),
        ..Default::default()
    }
}

const TODO_FILL_ALPHA: f32 = 0.28;
const PROVISIONAL_FILL_ALPHA: f32 = 0.24;
const MIN_DRAFT_TEXT_CONTRAST: f32 = 4.5;

#[derive(Clone, Copy)]
struct DraftBoxPalette {
    fill: Hsla,
    border: Hsla,
    /// Replacement text color when the theme foreground lacks contrast on the
    /// tinted fill.
    text: Option<Hsla>,
}

fn hsla_to_theme_color(c: Hsla) -> ThemeColor {
    let rgb = c.to_rgb();
    ThemeColor { r: rgb.r, g: rgb.g, b: rgb.b, a: rgb.a }
}

fn theme_color_to_hsla(c: ThemeColor) -> Hsla {
    Rgba { r: c.r, g: c.g, b: c.b, a: c.a }.into()
}

fn draft_box_palette(accent: Hsla, theme: &Theme, fill_alpha: f32, border_alpha: f32) -> DraftBoxPalette {
    let fill = accent.opacity(fill_alpha);
    let border = accent.opacity(border_alpha);
    let bg = hsla_to_theme_color(theme.background);
    let composited = hsla_to_theme_color(fill).over(bg);
    let fg = hsla_to_theme_color(theme.foreground);
    let text = (fg.contrast(composited) < MIN_DRAFT_TEXT_CONTRAST).then(|| {
        let best = composited.best_text(&[fg, bg, ThemeColor::BLACK, ThemeColor::WHITE]);
        theme_color_to_hsla(best)
    });
    DraftBoxPalette { fill, border, text }
}

fn todo_style(theme: &Theme) -> HighlightStyle {
    let palette = draft_box_palette(theme.warning, theme, TODO_FILL_ALPHA, 0.95);
    HighlightStyle { color: palette.text, ..Default::default() }
}

fn provisional_style(theme: &Theme) -> HighlightStyle {
    let palette = draft_box_palette(theme.cyan, theme, PROVISIONAL_FILL_ALPHA, 0.9);
    HighlightStyle { color: palette.text, ..Default::default() }
}
