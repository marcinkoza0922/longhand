//! The inspector's annotation snapshot for a scene
//! (`docs/design/file-formats/annotations.md`, "In the app"): open
//! comments and suggestions in text order, previous edits
//! (`docs/design/revision-tools.md`), orphans with "Place at selection",
//! and closed ones (collapsed).
//!
//! The workspace builds an [`AnnotationList`] from the open editor's live
//! annotations, so the list follows the writer's edits.

#[cfg(test)]
use gpui_kit::*;
use longhand_core::annotation::{Annotation, Kind, SceneAnnotations, Status};

#[cfg(test)]
use super::Inspector;
use crate::editor::annotations::{author_label, excerpt, time_label};
use crate::editor::revision::mark_summary;

/// How much of the annotated text a row shows.
const EXCERPT_CHARS: usize = 60;

/// What the writer asked for about an annotation, by id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnotationRequest {
    /// Show it in the editor.
    Jump(String),
    /// Re-anchor it to the editor's selection.
    Place(String),
    Delete(String),
    /// Open the comparison dialog for a scene cut or named version.
    PreviewCut(String),
    /// Permanently delete a scene cut or named version after confirmation.
    DeleteCut(String),
}

/// One annotation as the inspector lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationRow {
    pub id: String,
    pub(super) offset: Option<usize>,
    pub(super) body: String,
    pub kind: Kind,
    pub status: Status,
    /// The annotated text, on one line, shortened.
    pub excerpt: String,
    /// "You", "Harper", "claude (agent)".
    pub author: String,
    /// The body's first line; for a suggestion, its replacement; for a link,
    /// its target.
    pub summary: String,
    pub replies: usize,
}

/// A scene's annotations, sorted into the inspector's sections.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnnotationList {
    /// Open comments and suggestions, in text order.
    pub open: Vec<AnnotationRow>,
    /// Open annotations of any kind that have no place in the prose.
    pub orphaned: Vec<AnnotationRow>,
    /// Resolved comments and applied or rejected suggestions.
    pub closed: Vec<AnnotationRow>,
    /// Previous edits in text order.
    pub revisions: Vec<AnnotationRow>,
    /// Scene cuts and named versions, newest first.
    pub cuts: Vec<AnnotationRow>,
}

impl AnnotationList {
    /// Sort `annotations` (ranges into `text`) into sections.
    pub fn new(annotations: &SceneAnnotations, text: &str) -> Self {
        let row = |a: &Annotation, range: Option<&std::ops::Range<usize>>| {
            let quoted = range.and_then(|r| text.get(r.clone())).map(str::to_owned);
            let quoted = quoted
                .or_else(|| a.anchor.as_ref().map(|q| q.quote.clone()))
                .unwrap_or_default();
            let summary = match a.kind {
                Kind::Revision => mark_summary(a, &quoted, EXCERPT_CHARS),
                Kind::Suggestion => match a.replacement.as_deref() {
                    Some("") | None => "→ (delete)".to_owned(),
                    Some(r) => format!("→ {}", excerpt(r, EXCERPT_CHARS)),
                },
                Kind::Link => format!("Link to {}", a.target.as_ref().map_or("?", |t| t.as_str())),
                Kind::NoLink => "Not linked here".to_owned(),
                Kind::Comment
                | Kind::Todo
                | Kind::Provisional
                | Kind::NextTime
                | Kind::Cut
                | Kind::SceneVersion
                | Kind::ReaderHighlight
                | Kind::Other(_) => excerpt(a.body.lines().next().unwrap_or_default(), EXCERPT_CHARS),
            };
            AnnotationRow {
                id: a.id.clone(),
                body: a.body.clone(),
                offset: range.map(|r| r.start),
                kind: a.kind.clone(),
                status: a.status,
                excerpt: excerpt(&quoted, EXCERPT_CHARS),
                author: author_label(&a.author),
                summary,
                replies: annotations.replies(&a.id).count(),
            }
        };
        let notes = |a: &Annotation| {
            !a.is_reply()
                && matches!(
                    a.kind,
                    Kind::Comment | Kind::Suggestion | Kind::Todo | Kind::Provisional
                )
        };
        let mut open: Vec<(usize, AnnotationRow)> = Vec::new();
        let mut closed: Vec<(usize, AnnotationRow)> = Vec::new();
        let mut orphaned = Vec::new();
        let mut revisions: Vec<AnnotationRow> = Vec::new();
        let mut cuts = Vec::new();
        for (a, range) in annotations.iter() {
            if a.is_cut() {
                let kind_word = if a.kind == Kind::Cut {
                    "Passage"
                } else {
                    "Scene version"
                };
                let lost = if range.is_none() { " · Place lost" } else { "" };
                cuts.push(AnnotationRow {
                    id: a.id.clone(),
                    body: a.body.clone(),
                    offset: range.map(|r| r.start),
                    kind: a.kind.clone(),
                    status: a.status,
                    excerpt: String::new(),
                    author: format!("{kind_word} · {}{lost}", time_label(&a.created)),
                    summary: excerpt(&a.body, EXCERPT_CHARS),
                    replies: 0,
                });
                continue;
            }
            if a.is_reply() || a.is_writing_aid() || a.anchor.is_none() && range.is_none() {
                continue;
            }
            let at = range.map_or(usize::MAX, |r| r.start);
            if !a.status.is_open() {
                if notes(a) {
                    closed.push((at, row(a, range)));
                }
            } else if range.is_none() {
                orphaned.push(row(a, range));
            } else if notes(a) {
                open.push((at, row(a, range)));
            } else if a.is_revision() {
                revisions.push(row(a, range));
            }
        }
        open.sort_by_key(|(at, _)| *at);
        closed.sort_by_key(|(at, _)| *at);
        revisions.sort_by_cached_key(|r| annotations.range(&r.id).map_or(usize::MAX, |r| r.start));
        cuts.reverse();
        Self {
            open: open.into_iter().map(|(_, r)| r).collect(),
            orphaned,
            closed: closed.into_iter().map(|(_, r)| r).collect(),
            revisions,
            cuts,
        }
    }
}

pub(super) fn kind_label(row: &AnnotationRow) -> &'static str {
    match (&row.kind, row.status) {
        (Kind::Comment, Status::Open) => "Comment",
        (Kind::Comment, _) => "Resolved comment",
        (Kind::Suggestion, Status::Applied) => "Applied suggestion",
        (Kind::Suggestion, Status::Rejected) => "Rejected suggestion",
        (Kind::Suggestion, _) => "Suggestion",
        (Kind::Link, _) => "Link",
        (Kind::NoLink, _) => "No link",
        (Kind::Revision, _) => "Previous edit",
        (Kind::NextTime, _) => "Reminder",
        (Kind::Cut, _) => "Cut",
        (Kind::SceneVersion, _) => "Scene version",
        (Kind::ReaderHighlight, _) => "Review highlight",
        (Kind::Todo, _) => "TODO",
        (Kind::Provisional, _) => "Provisional",
        (Kind::Other(_), _) => "Annotation",
    }
}

#[cfg(test)]
impl Inspector {
    /// Show a scene's annotations below its other sections; `None` hides them.
    pub fn set_annotations(&mut self, annotations: Option<AnnotationList>, cx: &mut Context<Self>) {
        if self.annotations != annotations {
            self.annotations = annotations;
            self.group_review();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests;
