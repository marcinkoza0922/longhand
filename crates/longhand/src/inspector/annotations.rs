//! The inspector's annotation sections for a scene
//! (`docs/design/file-formats/annotations.md`, "In the app"): open
//! comments and suggestions in text order, revision marks by pass
//! (`docs/design/revision-tools.md`), orphans with "Place at selection",
//! and closed ones (collapsed).
//!
//! The workspace builds an [`AnnotationList`] from the open editor's live
//! annotations, so the list follows the writer's edits.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::{Annotation, Kind, SceneAnnotations, Status};

use super::render::SectionOpts;
use super::{Colors, Inspector, InspectorEvent, Section};
use crate::editor::annotations::{author_label, excerpt, time_label};
use crate::editor::revision::{PassInfo, mark_summary, pass_color};
use crate::empty_state::{Empty, Room};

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
    /// Revision marks that are placed, by pass (in the order passes were
    /// made, unknown ones last), each in text order.
    pub revisions: Vec<PassMarks>,
    /// Scene cuts and named versions, newest first.
    pub cuts: Vec<AnnotationRow>,
}

/// One pass's marks in a scene.
#[derive(Debug, Clone, PartialEq)]
pub struct PassMarks {
    pub pass: String,
    /// The pass's name, or its id if the project has no such pass.
    pub name: String,
    /// Its palette slot.
    pub color: Option<String>,
    pub rows: Vec<AnnotationRow>,
}

impl AnnotationList {
    /// Sort `annotations` (ranges into `text`) into sections.
    pub fn new(annotations: &SceneAnnotations, text: &str) -> Self {
        let row = |a: &Annotation, range: Option<&std::ops::Range<usize>>| {
            let quoted = range.and_then(|r| text.get(r.clone())).map(str::to_owned);
            let quoted = quoted.or_else(|| a.anchor.as_ref().map(|q| q.quote.clone())).unwrap_or_default();
            let summary = match a.kind {
                Kind::Revision => mark_summary(a, &quoted, EXCERPT_CHARS),
                Kind::Suggestion => match a.replacement.as_deref() {
                    Some("") | None => "→ (delete)".to_owned(),
                    Some(r) => format!("→ {}", excerpt(r, EXCERPT_CHARS)),
                },
                Kind::Link => format!("Link to {}", a.target.as_ref().map_or("?", |t| t.as_str())),
                Kind::NoLink => "Not linked here".to_owned(),
                Kind::Comment | Kind::Todo | Kind::Provisional | Kind::NextTime | Kind::Cut | Kind::SceneVersion
                | Kind::Bookmark | Kind::ReaderHighlight | Kind::Other(_) => {
                    excerpt(a.body.lines().next().unwrap_or_default(), EXCERPT_CHARS)
                }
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
        let notes = |a: &Annotation| {
            !a.is_reply() && matches!(a.kind, Kind::Comment | Kind::Suggestion | Kind::Todo | Kind::Provisional)
        };
        let mut open: Vec<(usize, AnnotationRow)> = Vec::new();
        let mut closed: Vec<(usize, AnnotationRow)> = Vec::new();
        let mut orphaned = Vec::new();
        let mut revisions: Vec<PassMarks> = Vec::new();
        let mut cuts = Vec::new();
        for (a, range) in annotations.iter() {
            if a.is_cut() {
                let kind_word = if a.kind == Kind::Cut { "Passage" } else { "Scene version" };
                let lost = if range.is_none() { " · Place lost" } else { "" };
                cuts.push(AnnotationRow {
                    id: a.id.clone(),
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
                let pass = a.pass.clone().unwrap_or_default();
                let marked = row(a, range);
                if let Some(group) = revisions.iter_mut().find(|g| g.pass == pass) {
                    group.rows.push(marked);
                } else {
                    revisions.push(PassMarks { name: pass.clone(), pass, color: None, rows: vec![marked] });
                }
            }
        }
        open.sort_by_key(|(at, _)| *at);
        closed.sort_by_key(|(at, _)| *at);
        for group in &mut revisions {
            let start = |r: &AnnotationRow| annotations.range(&r.id).map_or(usize::MAX, |r| r.start);
            group.rows.sort_by_cached_key(start);
        }
        cuts.reverse();
        Self {
            open: open.into_iter().map(|(_, r)| r).collect(),
            orphaned,
            closed: closed.into_iter().map(|(_, r)| r).collect(),
            revisions,
            cuts,
        }
    }

    /// Name the revision passes, and put them in the project's order.
    pub fn with_passes(mut self, passes: &[PassInfo]) -> Self {
        for group in &mut self.revisions {
            if let Some(pass) = passes.iter().find(|p| p.id == group.pass) {
                group.name = pass.name.clone();
                group.color = Some(pass.color.clone());
            }
        }
        let order = |g: &PassMarks| passes.iter().position(|p| p.id == g.pass).unwrap_or(usize::MAX);
        self.revisions.sort_by_key(order);
        self
    }

    /// How many revision marks there are, placed.
    pub fn revision_count(&self) -> usize {
        self.revisions.iter().map(|g| g.rows.len()).sum()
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
        (Kind::NextTime, _) => "Reminder",
        (Kind::Cut, _) => "Cut",
        (Kind::SceneVersion, _) => "Scene version",
        (Kind::Bookmark, _) => "Bookmark",
        (Kind::ReaderHighlight, _) => "Reader highlight",
        (Kind::Todo, _) => "TODO",
        (Kind::Provisional, _) => "Provisional",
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

    /// Open comments and suggestions for the scene's Notes tab.
    pub(super) fn render_open_annotations(&mut self, c: Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let list = self.annotations.clone()?;
        let detail = (!list.open.is_empty()).then(|| list.open.len().to_string());
        Some(self.section(Section::Annotations, detail, c, cx, |this, cx| {
            if list.open.is_empty() {
                return Empty::Comments.render(Room::Section, cx);
            }
            let rows: Vec<_> = list.open.iter().map(|row| this.annotation_row(row, c, cx)).collect();
            v_flex().children(rows).into_any_element()
        }))
    }

    /// Orphaned annotations needing re-anchoring, surfaced at the top of Notes.
    pub(super) fn render_orphaned_annotations(&mut self, c: Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let list = self.annotations.clone()?;
        if list.orphaned.is_empty() {
            return None;
        }
        let opts = SectionOpts {
            detail: Some(list.orphaned.len().to_string()),
            tooltip: Some("The text these were attached to is gone. Select where each belongs and place it, or delete it."),
            alert: true,
            expand_when_alert: true,
        };
        Some(self.section_with(Section::Orphaned, opts, c, cx, |this, cx| {
            let rows: Vec<_> = list.orphaned.iter().map(|row| this.orphan_row(row, c, cx)).collect();
            v_flex().gap_1p5().children(rows).into_any_element()
        }))
    }

    /// Placed revision marks grouped by pass (collapsed by default).
    pub(super) fn render_revision_annotations(&mut self, c: Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let list = self.annotations.clone()?;
        if list.revisions.is_empty() {
            return None;
        }
        let total = list.revision_count();
        Some(self.section(Section::Revisions, Some(total.to_string()), c, cx, |this, cx| {
            let groups: Vec<_> = list
                .revisions
                .iter()
                .map(|group| {
                    let color = group.color.as_deref().map_or(c.muted, |slot| pass_color(slot, cx));
                    let header = h_flex()
                        .px_1()
                        .pt_1()
                        .gap_1p5()
                        .items_center()
                        .text_xs()
                        .debug_selector({
                            let pass = group.pass.clone();
                            move || format!("revision-pass-{pass}")
                        })
                        .child(div().flex_none().size(px(8.)).rounded_full().bg(color))
                        .child(div().flex_1().min_w_0().truncate().text_color(c.fg).child(group.name.clone()))
                        .child(div().flex_none().text_color(c.muted).child(group.rows.len().to_string()));
                    let rows: Vec<_> = group.rows.iter().map(|row| this.annotation_row(row, c, cx)).collect();
                    v_flex().child(header).children(rows).into_any_element()
                })
                .collect();
            v_flex().gap_1().children(groups).into_any_element()
        }))
    }

    /// Saved scene cuts and named versions (shown only when at least one exists).
    pub(super) fn render_scene_cuts(&mut self, c: Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let list = self.annotations.clone()?;
        if list.cuts.is_empty() {
            return None;
        }
        let opts = SectionOpts {
            detail: Some(list.cuts.len().to_string()),
            tooltip: Some("Saved passages and scene versions, outside exports and word counts"),
            alert: false,
            expand_when_alert: false,
        };
        Some(self.section_with(Section::Cuts, opts, c, cx, |this, cx| {
            let rows: Vec<_> = list.cuts.iter().map(|row| this.cut_row(row, c, cx)).collect();
            v_flex().gap_0p5().children(rows).into_any_element()
        }))
    }

    /// A row for a scene cut: click to compare/restore, or delete permanently.
    fn cut_row(&mut self, row: &AnnotationRow, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let handle = self.next_stop(cx);
        let ix = self.next_stop;
        let preview_id = row.id.clone();
        let delete_id = row.id.clone();
        let selector = format!("cut-row-{}", row.id);
        let delete_selector = format!("delete-cut-{}", row.id);
        h_flex()
            .id(("inspector-cut", ix))
            .debug_selector(move || selector)
            .track_focus(&handle)
            .gap_1()
            .px_1()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .items_center()
            .cursor_pointer()
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().truncate().child(row.summary.clone()))
                    .child(div().text_xs().text_color(c.muted).truncate().child(row.author.clone())),
            )
            .child(
                div().debug_selector(move || delete_selector).flex_none().child(
                    Button::new(SharedString::from(format!("inspector-delete-cut-{}", row.id)))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Delete)
                        .tooltip("Permanently delete this scene cut")
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.stop_propagation();
                            cx.emit(InspectorEvent::Annotation(AnnotationRequest::DeleteCut(delete_id.clone())));
                        })),
                ),
            )
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                cx.emit(InspectorEvent::Annotation(AnnotationRequest::PreviewCut(preview_id.clone())));
            }))
            .into_any_element()
    }

    /// Resolved comments and closed suggestions (collapsed by default).
    pub(super) fn render_closed_annotations(&mut self, c: Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let list = self.annotations.clone()?;
        if list.closed.is_empty() {
            return None;
        }
        Some(self.section(Section::Closed, Some(list.closed.len().to_string()), c, cx, |this, cx| {
            let rows: Vec<_> = list.closed.iter().map(|row| this.annotation_row(row, c, cx)).collect();
            v_flex().children(rows).into_any_element()
        }))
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
        let is_draft = row.status.is_open() && matches!(row.kind, Kind::Todo | Kind::Provisional);
        let clear_id = row.id.clone();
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
            // A deleted passage's mark has no text; its summary says what was there.
            .when(!row.excerpt.is_empty() || row.kind != Kind::Revision, |this| {
                this.child(div().text_sm().truncate().child(format!("“{}”", row.excerpt)))
            })
            .when(!row.summary.is_empty(), |this| this.child(div().text_sm().truncate().child(row.summary.clone())))
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(div().flex_1().min_w_0().text_xs().text_color(c.muted).truncate().child(byline))
                    .when(is_draft, |this| {
                        this.child(
                            Button::new(SharedString::from(format!("draft-clear-{}", clear_id)))
                                .xsmall()
                                .ghost()
                                .label("Clear mark")
                                .tooltip("Keep the text and remove this draft mark")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.emit(InspectorEvent::Annotation(AnnotationRequest::Delete(clear_id.clone())))
                                })),
                        )
                    }),
            )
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
