//! The inspector's annotation sections for a scene (`docs/design.md` §3,
//! Annotations, "In the app"): open comments and suggestions in text order,
//! orphans with "Place at selection", and closed ones (collapsed).
//!
//! The workspace builds an [`AnnotationList`] from the open editor's live
//! annotations, so the list follows the writer's edits.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::{Annotation, Kind, SceneAnnotations, Status};

use super::{Colors, Inspector, InspectorEvent, Section, empty_note};
use crate::editor::annotations::{author_label, excerpt};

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
}

/// One annotation as the inspector lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationRow {
    pub id: String,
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
}

impl AnnotationList {
    /// Sort `annotations` (ranges into `text`) into sections.
    pub fn new(annotations: &SceneAnnotations, text: &str) -> Self {
        let row = |a: &Annotation, range: Option<&std::ops::Range<usize>>| {
            let quoted = range.and_then(|r| text.get(r.clone())).map(str::to_owned);
            let quoted = quoted.or_else(|| a.anchor.as_ref().map(|q| q.quote.clone())).unwrap_or_default();
            let summary = match a.kind {
                Kind::Suggestion => match a.replacement.as_deref() {
                    Some("") | None => "→ (delete)".to_owned(),
                    Some(r) => format!("→ {}", excerpt(r, EXCERPT_CHARS)),
                },
                Kind::Link => format!("Link to {}", a.target.as_ref().map_or("?", |t| t.as_str())),
                Kind::NoLink => "Not linked here".to_owned(),
                _ => excerpt(a.body.lines().next().unwrap_or_default(), EXCERPT_CHARS),
            };
            AnnotationRow {
                id: a.id.clone(),
                kind: a.kind.clone(),
                status: a.status,
                excerpt: excerpt(&quoted, EXCERPT_CHARS),
                author: author_label(&a.author),
                summary,
                replies: annotations.replies(&a.id).count(),
            }
        };
        let notes = |a: &Annotation| !a.is_reply() && matches!(a.kind, Kind::Comment | Kind::Suggestion);
        let mut open: Vec<(usize, AnnotationRow)> = Vec::new();
        let mut closed: Vec<(usize, AnnotationRow)> = Vec::new();
        let mut orphaned = Vec::new();
        for (a, range) in annotations.iter() {
            if a.is_reply() || a.anchor.is_none() && range.is_none() {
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
            }
        }
        open.sort_by_key(|(at, _)| *at);
        closed.sort_by_key(|(at, _)| *at);
        Self {
            open: open.into_iter().map(|(_, r)| r).collect(),
            orphaned,
            closed: closed.into_iter().map(|(_, r)| r).collect(),
        }
    }
}

fn kind_label(row: &AnnotationRow) -> &'static str {
    match (&row.kind, row.status) {
        (Kind::Comment, Status::Open) => "Comment",
        (Kind::Comment, _) => "Resolved comment",
        (Kind::Suggestion, Status::Applied) => "Applied suggestion",
        (Kind::Suggestion, Status::Rejected) => "Rejected suggestion",
        (Kind::Suggestion, _) => "Suggestion",
        (Kind::Link, _) => "Link",
        (Kind::NoLink, _) => "No link",
        (Kind::Revision, _) => "Revision mark",
        (Kind::Other(_), _) => "Annotation",
    }
}

impl Inspector {
    /// Show a scene's annotations below its other sections; `None` hides them.
    pub fn set_annotations(&mut self, annotations: Option<AnnotationList>, cx: &mut Context<Self>) {
        if self.annotations != annotations {
            self.annotations = annotations;
            cx.notify();
        }
    }

    /// The annotation sections, for a scene with annotations.
    pub(super) fn render_annotations(&mut self, c: Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(list) = self.annotations.clone() else { return Vec::new() };
        let mut sections = Vec::new();
        let count = |n: usize| (n > 0).then(|| n.to_string());
        sections.push(self.section(Section::Annotations, count(list.open.len()), c, cx, |this, cx| {
            if list.open.is_empty() {
                return empty_note("No open comments or suggestions.", c);
            }
            let rows: Vec<_> = list.open.iter().map(|row| this.annotation_row(row, c, cx)).collect();
            v_flex().children(rows).into_any_element()
        }));
        if !list.orphaned.is_empty() {
            sections.push(self.section(Section::Orphaned, count(list.orphaned.len()), c, cx, |this, cx| {
                let note = div()
                    .px_1()
                    .text_xs()
                    .text_color(c.muted)
                    .child("The text these were attached to is gone. Select where each belongs and place it, or delete it.");
                let rows: Vec<_> = list.orphaned.iter().map(|row| this.orphan_row(row, c, cx)).collect();
                v_flex().gap_1p5().child(note).children(rows).into_any_element()
            }));
        }
        if !list.closed.is_empty() {
            sections.push(self.section(Section::Closed, count(list.closed.len()), c, cx, |this, cx| {
                let rows: Vec<_> = list.closed.iter().map(|row| this.annotation_row(row, c, cx)).collect();
                v_flex().children(rows).into_any_element()
            }));
        }
        sections
    }

    /// A row that shows the annotation in the editor: click, Enter or Space.
    fn annotation_row(&mut self, row: &AnnotationRow, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let handle = self.next_stop(cx);
        let ix = self.next_stop;
        let id = row.id.clone();
        let selector = format!("annotation-{id}");
        let byline = match row.replies {
            0 => format!("{} · {}", kind_label(row), row.author),
            1 => format!("{} · {} · 1 reply", kind_label(row), row.author),
            n => format!("{} · {} · {n} replies", kind_label(row), row.author),
        };
        v_flex()
            .id(("inspector-row", ix))
            .debug_selector(move || selector)
            .track_focus(&handle)
            .px_1()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(div().text_sm().truncate().child(format!("“{}”", row.excerpt)))
            .when(!row.summary.is_empty(), |this| this.child(div().text_sm().truncate().child(row.summary.clone())))
            .child(div().text_xs().text_color(c.muted).truncate().child(byline))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                cx.emit(InspectorEvent::Annotation(AnnotationRequest::Jump(id.clone())))
            }))
            .into_any_element()
    }

    /// An orphan: what it said and where it was, with Place and Delete.
    fn orphan_row(&mut self, row: &AnnotationRow, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let (place_id, delete_id) = (row.id.clone(), row.id.clone());
        let id = row.id.clone();
        v_flex()
            .px_1()
            .gap_0p5()
            .child(div().text_sm().truncate().child(format!("“{}”", row.excerpt)))
            .when(!row.summary.is_empty(), |this| this.child(div().text_sm().truncate().child(row.summary.clone())))
            .child(div().text_xs().text_color(c.muted).child(format!("{} · {}", kind_label(row), row.author)))
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        div().debug_selector(move || format!("place-{id}")).child(
                            Button::new(SharedString::from(format!("orphan-place-{}", row.id)))
                                .xsmall()
                                .outline()
                                .label("Place at selection")
                                .tooltip("Attach it to the text selected in the editor")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(InspectorEvent::Annotation(AnnotationRequest::Place(place_id.clone())))
                                })),
                        ),
                    )
                    .child(
                        Button::new(SharedString::from(format!("orphan-delete-{}", row.id)))
                            .xsmall()
                            .ghost()
                            .label("Delete")
                            .tooltip("Delete the comment or suggestion")
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(InspectorEvent::Annotation(AnnotationRequest::Delete(delete_id.clone())))
                            })),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind, SceneAnnotations, Status};

    use super::AnnotationList;

    #[test]
    fn annotations_sort_into_sections() {
        let text = "Mara walked to Dockside. Her hands were cold.";
        let mut all = SceneAnnotations::default();
        let comment = |body: &str| {
            let mut a = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
            a.body = body.into();
            a
        };
        let late = all.add(comment("Second\nmore"), Some(25..28), text);
        let early = all.add(comment("First"), Some(0..4), text);
        let mut reply = comment("A reply");
        reply.reply_to = Some(early.clone());
        all.add(reply, None, text);
        let mut suggestion = Annotation::new(Kind::Suggestion, "harper");
        suggestion.replacement = Some("strode".into());
        let suggested = all.add(suggestion, Some(5..11), text);
        let done = all.add(comment("Done"), Some(15..23), text);
        all.set_status(&done, Status::Resolved);
        let gone = all.add(comment("Gone"), Some(29..34), text);
        // An edit that removes the whole of its text orphans it.
        all.apply_edit(29..35, 0);

        let list = AnnotationList::new(&all, text);
        let ids = |rows: &[super::AnnotationRow]| rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&list.open), vec![early.clone(), suggested.clone(), late.clone()], "text order, no replies");
        assert_eq!(ids(&list.orphaned), vec![gone]);
        assert_eq!(ids(&list.closed), vec![done]);
        let first = &list.open[0];
        assert_eq!((first.excerpt.as_str(), first.summary.as_str(), first.replies), ("Mara", "First", 1));
        assert_eq!(first.author, "You");
        assert_eq!(list.open[1].summary, "→ strode");
        assert_eq!(list.open[1].author, "Harper");
        assert_eq!(list.open[2].summary, "Second", "the first line");
    }
}
