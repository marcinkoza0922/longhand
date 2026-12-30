//! Shared hover feedback for gutter rows and ruler ticks. The tooltip reads
//! the current passage and note only when the pointer rests on a tick.

use std::ops::Range;

use gpui_kit::component::input::{RangeDecoration, RangeDecorationStyle};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Mark, MarkKind, SceneEditor, capitalize, summary};
use crate::editor::annotations::{AnnotationLayer, excerpt};
use crate::editor::links::Target;
use crate::editor::{diagnostics, revision};

#[cfg(test)]
mod tests;

impl super::Marks {
    pub(in crate::editor) fn over_gutter(&self) -> bool {
        matches!(self.hovered, Some(Hover::Gutter(_)))
    }
}

/// Indices in the current ordered marks. A gutter row and a tick can each
/// contain several marks, and the two ways of grouping them can differ.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Hover {
    Gutter(Range<usize>),
    Ruler { group: Range<usize>, primary: usize },
}

impl Hover {
    /// A gutter group highlights the listed passages together.
    fn highlighted(&self) -> Range<usize> {
        match self {
            Self::Gutter(group) => group.clone(),
            Self::Ruler { primary, .. } => *primary..*primary + 1,
        }
    }

    pub(super) fn overlaps(&self, group: &Range<usize>) -> bool {
        let own = self.highlighted();
        own.start < group.end && group.start < own.end
    }

    pub(super) fn tooltip(&self, editor: &WeakEntity<SceneEditor>, window: &mut Window, cx: &mut App) -> AnyView {
        let editor = editor.clone();
        let target = self.clone();
        Tooltip::element(move |_, cx| {
            let Some(handle) = editor.upgrade() else { return div() };
            let editor = handle.read(cx);
            if let Hover::Gutter(group) = &target
                && group.len() > 1
                && let Some(marks) = editor.marks.ordered.get(group.clone())
            {
                return editor.gutter_list(marks, cx);
            }
            let Some(preview) = editor.preview(&target) else {
                return div();
            };
            preview.render(cx)
        })
        .build(window, cx)
    }
}

pub(super) fn hover_listener(editor: WeakEntity<SceneEditor>, target: Hover) -> impl Fn(&bool, &mut Window, &mut App) {
    move |active, _, cx| {
        // The pane may already have closed.
        editor
            .update(cx, |scene, cx| {
                if *active {
                    scene.hover_marks(target.clone(), cx);
                } else if scene.marks.hovered.as_ref() == Some(&target) {
                    scene.clear_mark_hover(cx);
                }
            })
            .ok();
    }
}

impl SceneEditor {
    fn gutter_list(&self, marks: &[Mark], cx: &App) -> Div {
        let theme = cx.theme();
        v_flex()
            .debug_selector(|| "gutter-list".into())
            .w_64()
            .gap_1()
            .children(marks.iter().take(6).map(|mark| {
                let mut title = capitalize(mark.kind.noun(1));
                let detail = self.preview_detail(mark, &mut title).unwrap_or_default();
                let passage = self.quote(mark.range.clone()).unwrap_or_default();
                let text = if passage.is_empty() { &detail } else { &passage };
                h_flex()
                    .gap_2()
                    .child(Icon::new(mark.kind.icon()).small().text_color(mark.kind.color(theme)))
                    .child(div().font_semibold().child(title))
                    .child(div().child(excerpt(text, 40)))
            }))
            .when(marks.len() > 6, |list| list.child(format!("{} more", marks.len() - 6)))
            .child(div().text_xs().text_color(theme.muted_foreground).child("Click to jump to the first mark"))
    }

    fn gutter_card(&self, mark: &Mark) -> Option<Target> {
        match mark.kind {
            MarkKind::Grammar | MarkKind::Spelling => self.diagnostic_target_at(mark.range.start),
            MarkKind::Finding(..) => self.finding_target_at(mark.range.start),
            MarkKind::Closed => None,
            MarkKind::Comment | MarkKind::Suggestion | MarkKind::Reminder | MarkKind::Todo
            | MarkKind::Provisional | MarkKind::Revision(_) => {
                let note = self.mark_annotation(mark)?;
                Some(Target::Annotation { range: mark.range.clone(), id: note.id.clone() })
            }
        }
    }

    pub(super) fn mark_annotation(&self, mark: &Mark) -> Option<&longhand_core::annotation::Annotation> {
        self.annotations.annotations.iter().find_map(|(a, r)| {
            (r == Some(&mark.range)
                && !a.is_reply()
                && self.visibility.annotation(&a.kind)
                && ((matches!(mark.kind, MarkKind::Revision(_)) && a.is_revision())
                    || AnnotationLayer::note_kind(a) == Some(mark.kind)))
                .then_some(a)
        })
    }

    pub(in crate::editor) fn clear_mark_hover(&mut self, cx: &mut Context<Self>) {
        if self.marks.over_gutter() {
            self.pointer_moved(None, cx);
        }
        if self.marks.hovered.take().is_some() {
            self.marks.highlight.clear(cx);
            cx.notify();
        }
    }

    fn hover_marks(&mut self, target: Hover, cx: &mut Context<Self>) {
        let Some(marks) = self.marks.ordered.get(target.highlighted()) else {
            return;
        };
        let highlights = marks
            .iter()
            .filter(|m| !m.range.is_empty())
            .map(|m| {
                RangeDecoration::new(m.range.clone())
                    .with_style(RangeDecorationStyle::Fill)
                    .with_color(m.kind.color(crate::theme::document::theme(cx)).opacity(0.24))
            })
            .collect();
        if matches!(target, Hover::Gutter(_)) {
            let card = match marks {
                [mark] => self.gutter_card(mark),
                _ => None,
            };
            self.pointer_moved(card, cx);
        }
        self.marks.highlight.set(highlights, cx);
        self.marks.hovered = Some(target);
        cx.notify();
    }

    fn preview(&self, target: &Hover) -> Option<Preview> {
        let (marks, mark) = match target {
            Hover::Gutter(group) => {
                let marks = self.marks.ordered.get(group.clone())?;
                (marks, super::leading_mark(marks.iter())?)
            }
            Hover::Ruler { group, primary } => {
                (self.marks.ordered.get(group.clone())?, self.marks.ordered.get(*primary)?)
            }
        };
        let quote = excerpt(&self.quote(mark.range.clone())?, 84);
        let mut title = capitalize(mark.kind.noun(1));
        let detail = self.preview_detail(mark, &mut title).unwrap_or_default();
        Some(Preview {
            kind: mark.kind,
            title,
            counts: (marks.len() > 1).then(|| summary(marks)),
            quote,
            detail,
        })
    }

    /// Match the exact range and kind. A word can have a comment, a
    /// language issue and a linked name all at the same time.
    fn preview_detail(&self, mark: &Mark, title: &mut String) -> Option<String> {
        let range = &mark.range;
        match mark.kind {
            MarkKind::Reminder
            | MarkKind::Todo
            | MarkKind::Provisional
            | MarkKind::Comment
            | MarkKind::Suggestion
            | MarkKind::Closed
            | MarkKind::Revision(_) => {
                let note = self.mark_annotation(mark)?;
                if note.is_revision() {
                    return Some(capitalize(&revision::mark_summary(note, self.text.get(range.clone())?, 100)));
                }
                if mark.kind == MarkKind::Suggestion
                    && let Some(replacement) = &note.replacement
                {
                    return Some(if replacement.is_empty() {
                        "Delete this passage".into()
                    } else {
                        format!("Replace with “{}”", excerpt(replacement, 100))
                    });
                }
                Some(excerpt(&note.body, 120))
            }
            MarkKind::Finding(kind, _) => {
                let (_, _, card) = self.findings.open().find(|(_, r, card)| *r == range && card.kind == kind)?;
                *title = kind.label().to_owned();
                Some(excerpt(&card.summary, 120))
            }
            MarkKind::Spelling | MarkKind::Grammar => {
                let problem = self.diagnostics.diagnostics.iter().find(|d| {
                    d.range == *range
                        && (d.kind == longhand_core::language::DiagnosticKind::Spelling) == (mark.kind == MarkKind::Spelling)
                })?;
                *title = diagnostics::kind_label(problem.kind).to_owned();
                Some(excerpt(&problem.message, 120))
            }
        }
    }
}

struct Preview {
    kind: MarkKind,
    title: String,
    counts: Option<String>,
    quote: String,
    detail: String,
}

impl Preview {
    fn render(self, cx: &App) -> Div {
        let theme = cx.theme();
        v_flex()
            .debug_selector(|| "ruler-preview".into())
            .w_64()
            .py_1()
            .gap_1()
            .line_height(relative(1.35))
            .when_some(self.counts, |this, counts| {
                this.child(div().text_xs().text_color(theme.muted_foreground).child(counts))
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(Icon::new(self.kind.icon()).small().text_color(self.kind.color(theme)))
                    .child(div().font_semibold().child(self.title)),
            )
            .when(!self.quote.is_empty(), |this| {
                this.child(div().italic().child(format!("“{}”", self.quote)))
            })
            .when(!self.detail.is_empty(), |this| this.child(div().child(self.detail)))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Click to jump to this passage"),
            )
    }
}
