//! Session-local Review state and the scrollable, independently folded list.
mod detail;

use super::{
    Colors, Inspector, Subject,
    groups::{self, Fold, Groups, Item},
};
use crate::progress::revision::{FinishSceneReview, NextSceneReview, ReopenSceneReview};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    scroll::Scrollbar,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::{
    review::{Document, ReviewKey},
    stats::revision::ReviewState,
};
use std::{collections::HashMap, rc::Rc};

#[derive(Default)]
pub(super) struct Review {
    pub groups: Rc<Groups>,
    fields: Vec<String>,
    ignored: Vec<Rc<crate::story::issues_view::Row>>,
    show_ignored: bool,
    status: Option<String>,
    problems: Vec<String>,
    folded: HashMap<Fold, bool>,
    expanded: Option<ReviewKey>,
    reveal: Option<ReviewKey>,
    scroll: ScrollHandle,
    handles: HashMap<ReviewKey, FocusHandle>,
    headers: HashMap<Fold, FocusHandle>,
}

impl Review {
    pub fn reset(&mut self) {
        self.expanded = None;
        self.reveal = None;
        self.handles.clear();
        self.groups = Rc::default();
        self.scroll.set_offset(Point::default());
    }

    pub fn open_count(&self) -> usize {
        self.groups
            .iter()
            .filter(|(fold, _)| !matches!(fold, Fold::Resolved | Fold::Cuts))
            .map(|(_, items)| items.len())
            .sum()
    }

    pub fn first_handle(&self) -> Option<&FocusHandle> {
        self.headers.get(self.groups.first_key_value()?.0)
    }

    fn collapsed(&self, fold: Fold) -> bool {
        self.folded.get(&fold).copied().unwrap_or(matches!(
            fold,
            Fold::Spelling | Fold::Grammar | Fold::Previous | Fold::Resolved
        ))
    }

    fn find(&self, key: &ReviewKey) -> Option<Fold> {
        self.groups
            .iter()
            .find_map(|(fold, items)| items.iter().any(|i| &i.key == key).then_some(*fold))
    }
}

impl Inspector {
    pub(crate) fn set_scene_review(&mut self, state: Option<ReviewState>) {
        self.scene_review = state;
    }

    pub(crate) fn set_review_field(&mut self, field: Option<String>, cx: &mut Context<Self>) {
        self.review_field = field;
        self.group_review();
        cx.notify();
    }

    pub(crate) fn set_comparisons(&mut self, comparisons: HashMap<String, longhand_core::diff::Diff>) {
        self.comparisons = comparisons;
    }

    #[cfg(test)]
    pub(crate) fn saved_feedback_rows(&self) -> &[Rc<crate::story::issues_view::Row>] {
        &self.feedback
    }

    pub(crate) fn set_ignored_rows(&mut self, rows: Vec<Rc<crate::story::issues_view::Row>>) {
        self.review.ignored = rows;
    }

    pub(crate) fn set_feedback(
        &mut self,
        rows: Vec<Rc<crate::story::issues_view::Row>>,
        annotations: Option<super::AnnotationList>,
        fields: Vec<String>,
        status: Option<String>,
        problems: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        self.feedback = rows;
        self.annotations = annotations;
        self.review.fields = fields;
        self.review.status = status;
        self.review.problems = problems;
        self.group_review();
        cx.notify();
    }

    pub(super) fn group_review(&mut self) {
        let (doc, passages) = match &self.subject {
            Subject::Scene(info) => (Document::Scene(info.meta.id.clone()), info.findings.as_slice()),
            Subject::Entity(info) => (Document::Entry(info.id.clone()), &[][..]),
            Subject::None | Subject::Section(_) | Subject::Record(_) | Subject::Finding(_) => {
                return;
            }
        };
        self.review.groups = Rc::new(groups::group(
            &doc,
            self.review_field.as_deref(),
            &self.review.fields,
            &self.feedback,
            self.annotations.as_ref(),
            passages,
        ));
        let groups = &self.review.groups;
        self.review
            .handles
            .retain(|key, _| groups.values().flatten().any(|i| &i.key == key));
        if self
            .review
            .expanded
            .as_ref()
            .is_some_and(|key| self.review.find(key).is_none_or(|fold| self.review.collapsed(fold)))
        {
            self.review.expanded = None;
            self.review.reveal = None;
        }
    }

    pub(crate) fn reveal_review(&mut self, key: &ReviewKey, cx: &mut Context<Self>) {
        self.show_review_tab(cx);
        if self.review.find(key).is_none() && self.review_field.is_some() {
            self.set_review_field(None, cx);
        }
        if let Some(fold) = self.review.find(key) {
            self.review.folded.insert(fold, false);
            self.review.expanded = Some(key.clone());
            self.review.reveal = Some(key.clone());
            cx.notify();
        }
    }

    pub(super) fn render_review(&mut self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        if let Some(state) = self.scene_review
            && matches!(self.subject, Subject::Scene(_))
        {
            rows.push(scene_status(state, cx));
        }
        if let Some(field) = &self.review_field {
            rows.push(
                Button::new("all-entry-feedback")
                    .small()
                    .ghost()
                    .label(format!("{} · Show all", longhand_core::entity::humanize(field)))
                    .on_click(cx.listener(|this, _, _, cx| this.set_review_field(None, cx)))
                    .into_any_element(),
            );
        }
        if let Some(status) = &self.review.status {
            rows.push(
                div()
                    .text_xs()
                    .text_color(c.muted)
                    .child(status.clone())
                    .into_any_element(),
            );
        }
        for problem in &self.review.problems {
            rows.push(
                div()
                    .text_sm()
                    .text_color(c.warning)
                    .child(problem.clone())
                    .into_any_element(),
            );
        }
        if self.review.open_count() == 0 && self.review.status.is_none() && self.review.problems.is_empty() {
            rows.push(
                div()
                    .px_1()
                    .text_sm()
                    .text_color(c.muted)
                    .child("No open items")
                    .into_any_element(),
            );
        }
        let groups = self.review.groups.clone();
        for (&fold, items) in groups.iter() {
            rows.push(self.fold_header(fold, items.len(), c, cx));
            if self.review.collapsed(fold) {
                continue;
            }
            for (index, item) in items.iter().enumerate() {
                if self.review.reveal.as_ref() == Some(&item.key) {
                    self.review.scroll.scroll_to_item(rows.len());
                    self.review.reveal = None;
                }
                rows.push(self.review_item(item, index > 0, c, cx));
            }
        }
        if !self.review.ignored.is_empty() {
            rows.push(
                div().mt_2().px_1().py_1().child(
                    Checkbox::new("show-ignored")
                        .small()
                        .checked(self.review.show_ignored)
                        .accessibility_label("Show ignored issues")
                        .child(div().text_color(c.muted).child("Show ignored issues"))
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.review.show_ignored = *checked;
                            cx.notify();
                        })),
                ).into_any_element(),
            );
            if self.review.show_ignored {
                for row in &self.review.ignored {
                    rows.push(v_flex().gap_1().child(row.title.clone())
                        .child(crate::story::issues_view::check_buttons(row, true, true, cx,
                            |_, row, action, cx| cx.emit(super::InspectorEvent::Proofread(row, action))))
                        .into_any_element());
                }
            }
        }
        div()
            .relative()
            .size_full()
            .child(
                v_flex()
                    .id("review-list")
                    .size_full()
                    .px_2()
                    .pt_2()
                    .pb_3()
                    .gap_1()
                    .text_color(c.fg)
                    .overflow_y_scroll()
                    .track_scroll(&self.review.scroll)
                    .children(rows),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(Scrollbar::vertical(&self.review.scroll).viewport_from_layout()),
            )
            .into_any_element()
    }

    fn fold_header(&mut self, fold: Fold, count: usize, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (label, icon, color) = match fold {
            Fold::Comments => ("Comments", IconName::MessageSquareText, theme.blue),
            Fold::Suggestions => (
                "Suggestions",
                IconName::PencilLine,
                crate::theme::semantic_color("thread-4", cx),
            ),
            Fold::Issues => ("Issues", IconName::Flag, crate::theme::semantic_color("thread-6", cx)),
            Fold::Draft => ("Draft marks", IconName::TriangleAlert, theme.warning),
            Fold::Spelling => ("Spelling", IconName::SpellCheck2, theme.danger),
            Fold::Grammar => ("Grammar", IconName::WholeWord, crate::theme::manuscript_color(cx)),
            Fold::Unplaced => ("Unplaced", IconName::Link2Off, theme.warning),
            Fold::Stale => ("Stale records", IconName::Clock, c.muted),
            Fold::Previous => ("Previous edits", IconName::Clock, c.muted),
            Fold::Cuts => ("Scene cuts", IconName::Scissors, c.muted),
            Fold::Resolved => ("Resolved", IconName::CircleCheck, c.muted),
        };
        let closed = self.review.collapsed(fold);
        let id = SharedString::from(format!("review-{fold:?}"));
        let selector = id.clone();
        let handle = self
            .review
            .headers
            .entry(fold)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone();
        Button::new(id)
            .ghost()
            .small()
            .w_full()
            .flex_none()
            .track_focus(&handle)
            .accessibility_label(format!("{label}, {count}"))
            .aria_expanded(!closed)
            .child(
                Icon::new(if closed {
                    IconName::ChevronRight
                } else {
                    IconName::ChevronDown
                })
                .xsmall()
                .text_color(c.muted),
            )
            .child(badge(icon, color).debug_selector(move || selector.to_string()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_semibold()
                    .text_color(c.fg)
                    .child(label),
            )
            .child(div().text_xs().text_color(c.muted).child(count.to_string()))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.review.folded.insert(fold, !closed);
                if !closed
                    && this
                        .review
                        .expanded
                        .as_ref()
                        .is_some_and(|key| this.review.find(key) == Some(fold))
                {
                    this.review.expanded = None;
                }
                cx.notify();
            }))
            .into_any_element()
    }

    fn review_item(&mut self, item: &Item, separated: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let key = item.key.clone();
        let expanded = self.review.expanded.as_ref() == Some(&key);
        let id = SharedString::from(format!("review-{key:?}"));
        let handle = self
            .review
            .handles
            .entry(key.clone())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone();
        let (quote, body, meta) = item.preview();
        let name = format!("{quote} {body} {meta}");
        let body = if expanded
            && item.saved.as_ref().is_some_and(|row| {
                matches!(
                    row.summary.kind,
                    longhand_core::review::Kind::Comment | longhand_core::review::Kind::Issue
                )
            }) {
            String::new()
        } else {
            body
        };
        let selector = match &key {
            ReviewKey::Scene(_, id) | ReviewKey::Entry(_, id) => format!("annotation-{id}"),
            ReviewKey::Issue(id) => format!("issue-{id}"),
            ReviewKey::Record(id) => format!("record-{id}"),
            ReviewKey::Language { range, .. } => format!("check-{}", range.start),
            ReviewKey::Stale(_) => id.to_string(),
        };
        let jump = item.reveal();
        let button = Button::new(id.clone())
            .ghost()
            .small()
            .h_auto()
            .py_1()
            .w_full()
            .track_focus(&handle)
            .accessibility_label(name.trim().to_owned())
            .aria_expanded(expanded)
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .gap_0p5()
                    .when(!quote.is_empty(), |col| {
                        col.child(div().text_sm().text_color(c.fg).truncate().child(quote))
                    })
                    .when(!body.is_empty(), |col| {
                        col.child(
                            div()
                                .text_sm()
                                .text_color(c.fg)
                                .whitespace_normal()
                                .line_clamp(2)
                                .child(body),
                        )
                    })
                    .when(!meta.is_empty(), |col| {
                        col.child(div().text_xs().text_color(c.muted).truncate().child(meta))
                    }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.review.expanded = (!expanded).then(|| key.clone());
                if !expanded && let Some(jump) = &jump {
                    cx.emit(jump.clone());
                }
                cx.notify();
            }));
        v_flex()
            .id(id)
            .debug_selector(move || selector)
            .flex_none()
            .relative()
            .gap_1()
            .pl_3()
            .when(separated, |col| col.border_t_1().border_color(c.border).pt_1())
            .when(expanded, |col| {
                let theme = cx.theme();
                col.child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(theme.primary))
            })
            .child(div().when(expanded, |header| header.bg(cx.theme().list_active)).child(button))
            .when(expanded, |col| {
                col.child(
                    div()
                        .debug_selector(|| "review-detail".into())
                        .child(self.review_detail(item, c, cx)),
                )
            })
            .into_any_element()
    }
}

fn badge(icon: IconName, color: Hsla) -> Div {
    div()
        .flex_none()
        .rounded_sm()
        .p_0p5()
        .bg(color.opacity(0.12))
        .child(Icon::new(icon).xsmall().text_color(color))
}

fn scene_status(state: ReviewState, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (label, icon, color) = match state {
        ReviewState::Pending => ("Pending", IconName::Circle, theme.muted_foreground),
        ReviewState::Reviewed => ("Reviewed", IconName::Check, theme.success),
        ReviewState::Changed => ("Changed since review", IconName::Clock, theme.warning),
    };
    let controls = h_flex()
        .flex_wrap()
        .gap_1()
        .when(state != ReviewState::Reviewed, |row| {
            row.child(
                Button::new("scene-reviewed")
                    .small()
                    .outline()
                    .label("Mark scene reviewed")
                    .on_click(|_, window, cx| window.dispatch_action(FinishSceneReview.boxed_clone(), cx)),
            )
        })
        .when(state != ReviewState::Pending, |row| {
            row.child(
                Button::new("scene-reopen")
                    .small()
                    .ghost()
                    .label("Reopen review")
                    .tooltip(crate::keys::tooltip("Reopen scene review", &ReopenSceneReview, cx))
                    .on_click(|_, window, cx| window.dispatch_action(ReopenSceneReview.boxed_clone(), cx)),
            )
        })
        .child(
            Button::new("scene-next-review")
                .small()
                .ghost()
                .label("Next scene")
                .child(Icon::new(IconName::ArrowRight).xsmall())
                .tooltip(crate::keys::tooltip("Next scene to review", &NextSceneReview, cx))
                .on_click(|_, window, cx| window.dispatch_action(NextSceneReview.boxed_clone(), cx)),
        );
    v_flex()
        .flex_none()
        .gap_1()
        .items_start()
        .child(
            h_flex()
                .gap_1()
                .rounded_full()
                .px_2()
                .py_0p5()
                .bg(color.opacity(0.12))
                .child(Icon::new(icon).xsmall().text_color(color))
                .child(div().text_xs().text_color(theme.foreground).child(label)),
        )
        .child(controls)
        .into_any_element()
}
