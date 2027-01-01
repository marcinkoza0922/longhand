//! Issue passages in the open document
//! (`docs/design/ui/views/findings.md#in-the-prose`).
//!
//! The workspace supplies passages for every issue ([`ProseEditor::set_issues`]).
//! Their ranges follow edits even after the issue closes. The workspace
//! saves them after the prose. Open issues get a gutter icon, a faint
//! underline and a tick on the overview ruler. Hovering shows the issue,
//! this passage's note, the other passages and the Dismiss and Resolve
//! actions, which the workspace handles.

use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::issue::{IssueKind, DocumentPassage};

use super::links::Target;
use super::marks::{Mark, MarkKind, MarkLayer};
use super::{ProseEditor, ProseEditorEvent};
use crate::story::colors::{issue_color, issue_icon};
use crate::workspace::{DismissFinding, ResolveFinding};

#[cfg(test)]
mod tests;

/// What the editor shows of an open issue.
#[derive(Debug, Clone, PartialEq)]
pub struct IssueCard {
    pub kind: IssueKind,
    pub summary: String,
    /// Its passages, in this document and others, in the record's order.
    pub passages: Vec<CardPassage>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardPassage {
    /// The document's title.
    pub scene: String,
    pub note: String,
}

/// The open issues with a passage in the document, by id.
pub type IssueCards = Rc<BTreeMap<Slug, IssueCard>>;

/// What the writer asked for on an issue's card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IssueRequest {
    Dismiss(Slug),
    Resolve(Slug),
    /// Go to one of its passages, by its place among them.
    OpenPassage(Slug, usize),
}

#[derive(Default)]
pub(super) struct IssueLayer {
    pub(super) passages: Vec<DocumentPassage>,
    cards: IssueCards,
}

impl IssueLayer {
    /// `range` (before the edit) was replaced by `new_len` bytes.
    pub(super) fn edited(&mut self, range: &Range<usize>, new_len: usize) {
        for passage in &mut self.passages {
            passage.apply_edit(range, new_len);
        }
    }

    /// The open issues' passages that have a place.
    pub(super) fn open(&self) -> impl Iterator<Item = (&DocumentPassage, &Range<usize>, &IssueCard)> {
        self.passages.iter().filter_map(|p| Some((p, p.range.as_ref()?, self.cards.get(&p.finding)?)))
    }

    /// The smallest open passage at `offset`, counting both edges.
    fn at(&self, offset: usize) -> Option<(&DocumentPassage, &Range<usize>)> {
        self.open()
            .filter(|(_, r, _)| r.start <= offset && offset <= r.end)
            .min_by_key(|(_, r, _)| r.len())
            .map(|(p, r, _)| (p, r))
    }
}

impl ProseEditor {
    /// Supply all passages with ranges in the current text and cards for
    /// open issues only.
    pub fn set_issues(&mut self, passages: Vec<DocumentPassage>, cards: IssueCards, cx: &mut Context<Self>) {
        if self.findings.passages == passages && self.findings.cards == cards {
            return;
        }
        let shown = matches!(self.shown_card(), Some(Target::Issue { .. }));
        self.findings.passages = passages;
        self.findings.cards = cards;
        if self.defer_sync {
            return;
        }
        if shown {
            self.hide_card(cx);
        }
        self.refresh_issues(cx);
    }

    /// Every issue's passages in the document, with ranges into the current
    /// text.
    pub fn issue_passages(&self) -> &[DocumentPassage] {
        &self.findings.passages
    }

    fn refresh_issues(&mut self, cx: &mut Context<Self>) {
        self.sync_issue_marks(cx);
        self.restyle(cx);
        cx.notify();
    }

    /// After the text changed (the ranges moved already): new marks.
    pub(super) fn sync_issue_marks(&mut self, cx: &mut Context<Self>) {
        if !self.visibility.issues() {
            return self.set_marks(MarkLayer::Findings, Vec::new(), cx);
        }
        let color = issue_color(cx);
        let mut marks: Vec<Mark> = (self.findings.open())
            .map(|(_, range, card)| Mark { range: range.clone(), kind: MarkKind::Issue(card.kind, color) })
            .collect();
        marks.sort_by_key(|m| (m.range.start, m.range.end));
        self.set_marks(MarkLayer::Findings, marks, cx);
    }

    /// Faint underlines under the passages.
    pub(super) fn issue_decorations(&self, cx: &App) -> Vec<TextDecoration> {
        if !self.visibility.issues() {
            return Vec::new();
        }
        let style = HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: Some(issue_color(cx).opacity(0.55)),
                wavy: false,
            }),
            ..Default::default()
        };
        self.findings
            .open()
            .filter(|(_, range, _)| !range.is_empty())
            .map(|(_, range, _)| TextDecoration::new(range.clone(), style))
            .collect()
    }

    /// The passage a hover card can show at `offset`.
    pub(super) fn issue_target_at(&self, offset: usize) -> Option<Target> {
        if !self.visibility.issues() {
            return None;
        }
        let (passage, range) = self.findings.at(offset)?;
        Some(Target::Issue { range: range.clone(), id: passage.finding.clone(), passage: passage.passage })
    }

    /// The open issue a command acts on: the one whose card is shown,
    /// else the smallest passage under the cursor. With its passage's place.
    pub fn issue_for_command(&self, cx: &App) -> Option<(Slug, usize)> {
        if let Some(Target::Issue { id, passage, .. }) = self.shown_card() {
            return Some((id.clone(), *passage));
        }
        self.findings.at(self.selection(cx).start).map(|(p, _)| (p.finding.clone(), p.passage))
    }

    /// Select an issue's passage and scroll to it, with its card if it has
    /// one. Returns whether the passage has a place in the text.
    pub fn reveal_passage(&mut self, id: &Slug, passage: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(range) = self.select_passage(id, passage, window, cx) else { return false };
        if self.visibility.issues() && self.findings.cards.contains_key(id) {
            self.show_card(Target::Issue { range, id: id.clone(), passage }, cx);
        }
        true
    }

    pub(crate) fn select_passage(
        &mut self, id: &Slug, passage: usize, window: &mut Window, cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let found = self.findings.passages.iter().find(|p| &p.finding == id && p.passage == passage)?;
        let range = found.range.clone()?;
        self.hide_card(cx);
        self.select_range(range.clone(), window, cx);
        Some(range)
    }

    /// The card over a passage.
    pub(super) fn render_issue_card(
        &self,
        id: &Slug,
        passage: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let issue = self.findings.cards.get(id)?.clone();
        let note = issue.passages.get(passage).map(|p| p.note.clone()).unwrap_or_default();
        let frame = self.card_frame("finding-card", cx);
        let theme = cx.theme();
        let (muted, link, hover) = (theme.muted_foreground, theme.link, theme.accent);
        let count = issue.passages.len();
        let others = issue.passages.iter().enumerate().filter(|(ix, _)| *ix != passage).map(|(ix, other)| {
            let target = id.clone();
            let mut label = format!("Passage {}: {}", ix + 1, other.scene);
            if !other.note.is_empty() {
                label.push_str(&format!(" — {}", other.note));
            }
            div()
                .id(("finding-passage", ix))
                .debug_selector(move || format!("finding-passage-{ix}"))
                .px_1()
                .rounded_sm()
                .truncate()
                .text_xs()
                .text_color(link)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.hide_card(cx);
                    cx.emit(ProseEditorEvent::Issue(IssueRequest::OpenPassage(target.clone(), ix)));
                }))
        });
        let others = others.collect::<Vec<_>>();
        let (dismiss, resolve) = (id.clone(), id.clone());
        let buttons = h_flex()
            .pt_1()
            .gap_1()
            .child(self.card_button("finding-resolve", "Resolve", &ResolveFinding, window, cx, move |_, _, cx| {
                cx.emit(ProseEditorEvent::Issue(IssueRequest::Resolve(resolve.clone())));
            }))
            .child(self.card_button("finding-dismiss", "Dismiss…", &DismissFinding, window, cx, move |_, _, cx| {
                cx.emit(ProseEditorEvent::Issue(IssueRequest::Dismiss(dismiss.clone())));
            }));
        let accent = issue_color(cx);
        let card = super::annotations::glow_card(frame, accent)
            .child(
                h_flex()
                    .gap_1p5()
                    .child(Icon::new(issue_icon(issue.kind)).small().text_color(accent))
                    .child(div().font_semibold().child(issue.kind.label()))
                    .child(div().flex_1())
                    .when(count > 1, |this| {
                        this.child(
                            div().text_xs().text_color(muted).child(format!("Passage {} of {count}", passage + 1)),
                        )
                    }),
            )
            .child(div().line_height(relative(1.4)).child(issue.summary))
            .when(!note.is_empty(), |this| this.child(div().text_xs().text_color(muted).child(format!("Here: {note}"))))
            .when(!others.is_empty(), |this| this.child(v_flex().pt_1().children(others)))
            .child(buttons);
        Some(card.into_any_element())
    }
}
