//! Session-local Review state and the scrollable, independently folded list.
mod detail;
mod preview;
use preview::Row;

use super::{
    Colors, Inspector, Subject,
    groups::{self, Fold, Groups, Item},
};
mod status;
use status::document_status;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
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

// The small header button has 0.5 rem padding, a 0.75 rem chevron and
// 0.25 rem gaps on either side of the 1 rem badge.
const BADGE_RIGHT: Rems = rems(2.5);
const BADGE_TO_LABEL: Rems = rems(0.25);
const CONTENT_START: Rems = rems(BADGE_RIGHT.0 + BADGE_TO_LABEL.0);

#[derive(Default)]
pub(super) struct Review {
    pub groups: Rc<Groups>,
    fields: Vec<String>,
    ignored: Vec<Rc<crate::story::issues_view::Row>>,
    show_ignored: bool,
    status: Option<String>,
    problems: Vec<String>,
    folded: HashMap<Fold, bool>,
    preview: Option<(ReviewKey, preview::Source)>,
    pointer: Option<Point<Pixels>>,
    blur: Option<Subscription>,
    hovered: Option<ReviewKey>,
    expanded: Option<ReviewKey>,
    reveal: Option<ReviewKey>,
    scroll: ScrollHandle,
    handles: HashMap<ReviewKey, Row>,
    headers: HashMap<Fold, FocusHandle>,
    pub(super) motion: std::collections::BTreeMap<Fold, crate::disclosure::Disclosure>,
}

impl Review {
    pub(super) fn sample_motion(&mut self, window: &mut Window, cx: &mut App) {
        for group in self.motion.values_mut() {
            group.sample(window, cx);
        }
    }
    pub fn reset(&mut self) {
        self.motion.clear();
        self.hovered = None;
        self.preview = None;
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
            Fold::Spelling | Fold::Grammar | Fold::Resolved
        ))
    }

    fn find(&self, key: &ReviewKey) -> Option<Fold> {
        self.groups
            .iter()
            .find_map(|(fold, items)| items.iter().any(|i| &i.key == key).then_some(*fold))
    }
}

impl Inspector {
    pub(crate) fn set_document_review(&mut self, state: Option<ReviewState>) {
        self.document_review = state;
    }

    pub(crate) fn set_review_field(&mut self, field: Option<String>, cx: &mut Context<Self>) {
        self.end_preview(cx);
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
        if self.review.expanded.is_none() {
            cx.emit(super::InspectorEvent::ReviewSelection(None));
        }
        if self.review.preview.as_ref().is_some_and(|(key, _)| self.review.find(key).is_none()) {
            self.end_preview(cx);
        }
        cx.notify();
    }

    pub(super) fn group_review(&mut self) {
        self.review.motion.clear();
        let (doc, passages) = match &self.subject {
            Subject::Document(info) => (Document::Scene(info.meta.id.clone()), info.findings.as_slice()),
            Subject::Entity(info) => (Document::Entry(info.id.clone()), &[][..]),
            Subject::None | Subject::Section(_) | Subject::Record(_) | Subject::Issue(_) => {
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
        self.review.motion.clear();
        self.end_preview(cx);
        self.show_review_tab(cx);
        if self.review.find(key).is_none() && self.review_field.is_some() {
            self.set_review_field(None, cx);
        }
        if let Some(fold) = self.review.find(key) {
            if self.review.expanded.as_ref() != Some(key) {
                cx.emit(super::InspectorEvent::ReviewSelection(None));
            }
            self.review.folded.insert(fold, false);
            self.review.expanded = Some(key.clone());
            self.review.reveal = Some(key.clone());
            cx.notify();
        }
    }

    pub(super) fn render_review(&mut self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        if let Some(state) = self.document_review
            && matches!(self.subject, Subject::Document(_))
        {
            rows.push(document_status(state, cx));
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
            let (header, accent) = self.fold_header(fold, items.len(), c, cx);
            rows.push(div().pt_1().child(header).into_any_element());
            let content = (!self.review.collapsed(fold)).then(|| {
                let mut group = v_flex();
                for (index, item) in items.iter().enumerate() {
                    let mut row = div().pt_1().child(self.review_item(item, index > 0, accent, c, cx));
                    if self.review.reveal.as_ref() == Some(&item.key) {
                        self.review.reveal = None;
                        row = row.relative().child(preview::reveal_target(self.review.scroll.clone()));
                    }
                    group = group.child(row);
                }
                group.into_any_element()
            });
            let motion = self.review.motion.entry(fold).or_default();
            if let Some(body) = motion.body(content, format!("review-reveal-{fold:?}"), false) {
                rows.push(body);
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
                    .pt_1()
                    .pb_3()
                    .gap(px(0.))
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

    fn fold_header(&mut self, fold: Fold, count: usize, c: Colors, cx: &mut Context<Self>) -> (AnyElement, Hsla) {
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
        #[cfg(test)]
        self.shot_headers.insert(selector.to_string(), (handle.clone(), !closed));
        let header = Button::new(id)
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
                    .debug_selector(move || format!("review-{fold:?}-label"))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_semibold()
                    .text_color(c.fg)
                    .child(label),
            )
            .child(div().text_xs().text_color(c.muted).child(count.to_string()))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.review.motion.entry(fold).or_default().toggle(closed, window, cx);
                this.end_preview(cx);
                this.review.folded.insert(fold, !closed);
                if !closed
                    && this
                        .review
                        .expanded
                        .as_ref()
                        .is_some_and(|key| this.review.find(key) == Some(fold))
                {
                    this.review.expanded = None;
                    cx.emit(super::InspectorEvent::ReviewSelection(None));
                }
                cx.notify();
            }))
            .into_any_element();
        (header, color)
    }

    fn review_item(
        &mut self,
        item: &Item,
        separated: bool,
        accent: Hsla,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = item.key.clone();
        let expanded = self.review.expanded.as_ref() == Some(&key);
        let id = SharedString::from(format!("review-{key:?}"));
        let row = self
            .review
            .handles
            .entry(key.clone())
            .or_insert_with(|| Row::new(cx))
            .clone();
        let (quote, body, meta) = item.preview();
        let name = format!("{quote} {body} {meta}");
        let show_passage = expanded && item.has_text_preview();
        let quote = if show_passage { String::new() } else { quote };
        let body = if show_passage || expanded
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
        let selection = (!expanded).then(|| item.hover_target()).flatten();
        let origin = row.measure(accent).into_any_element();
        let button = Button::new(id.clone())
            .ghost()
            .small()
            .h_auto()
            .py_1()
            .pl_0()
            .w_full()
            .track_focus(&row.handle)
            .accessibility_label(name.trim().to_owned())
            .aria_expanded(expanded)
            .child(detail::preview_column(&selector, quote, body, meta, (!expanded).then_some(accent), c, origin))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.review.pointer = Some(window.mouse_position());
                this.end_preview(cx);
                this.review.expanded = (!expanded).then(|| key.clone());
                cx.emit(super::InspectorEvent::ReviewSelection(selection.clone()));
                if !expanded && let Some(jump) = &jump {
                    cx.emit(jump.clone());
                }
                cx.notify();
            }));
        v_flex()
            .id(id)
            .on_hover(item.hover_listener(cx))
            .debug_selector(move || selector)
            .flex_none()
            .relative()
            .gap_1()
            .when(separated, |col| {
                col.child(
                    div().ml(BADGE_RIGHT).h(px(1.)).bg(c.border.opacity(0.55))
                        .debug_selector(|| "review-separator".into()),
                )
            })
            .child(div().when(expanded, |header| header.bg(cx.theme().list_active)).child(button))
            .when(expanded, |col| {
                // Paint the selection line over the button's hover fill.
                col.child(div().pl(CONTENT_START).child(self.review_detail(item, c, cx)))
                    .child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(cx.theme().primary))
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
