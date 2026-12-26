//! Scope, type, author, status and sort choices.

use super::*;
use crate::picker::{Picker, PickerItem};
use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::{issue::IssueKind, review::Kind};

#[derive(Clone)]
enum Choice {
    Scope(Scope),
    Type(Option<Kind>, Option<IssueKind>, Option<Group>),
    Author(Option<String>),
    Status(Status),
    Order(Order),
}

impl IssuesView {
    fn pick(&self, title: &'static str, choices: Vec<(String, Choice)>, window: &mut Window, cx: &mut Context<Self>) {
        let items = choices.iter().map(|(name, _)| PickerItem::new(name.clone())).collect();
        let page = cx.entity().downgrade();
        Picker::open(
            title,
            items,
            move |ix, _, cx| {
                let Some((_, choice)) = choices.get(ix) else { return };
                page.update(cx, |this, cx| {
                    match choice {
                        Choice::Scope(scope) => this.filters.scope = scope.clone(),
                        Choice::Type(kind, issue, group) => {
                            this.filters.kind = *kind;
                            this.filters.issue = *issue;
                            this.filters.group = *group;
                            this.filters.checks = false;
                            this.filters.feedback_only = false;
                            if let Some(group) = group {
                                this.collapsed.retain(|g| g != group);
                                if !this.chosen.contains(group) { this.chosen.push(*group); }
                            }
                        }
                        Choice::Author(author) => this.filters.author = author.clone(),
                        Choice::Status(status) => this.filters.status = *status,
                        Choice::Order(order) => {
                            this.order = *order;

                        }
                    }
                    this.relist(cx);
                    cx.emit(Event::Changed);
                })
                .ok();
            },
            window,
            cx,
        );
    }

    fn scope_name(&self) -> String {
        self.model
            .scopes
            .iter()
            .find(|(scope, _)| scope == &self.filters.scope)
            .map_or_else(|| "Choose scope…".into(), |(_, label)| label.clone())
    }

    fn pick_scope(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick(
            "Choose scope…",
            self.model
                .scopes
                .iter()
                .map(|(scope, label)| (label.clone(), Choice::Scope(scope.clone())))
                .collect(),
            window,
            cx,
        );
    }

    fn types(&self) -> Vec<(String, Choice)> {
        let mut choices = vec![("All types".into(), Choice::Type(None, None, None))];
        for (kind, label) in [
            (Kind::Issue, "Issues"),
            (Kind::Comment, "Comments"),
            (Kind::Suggestion, "Suggestions"),
            (Kind::PreviousEdit, "Previous edits"),
        ] {
            if kind == Kind::PreviousEdit && !self.model.rows.iter().any(|r| r.summary.kind == kind) {
                continue;
            }
            choices.push((label.into(), Choice::Type(Some(kind), None, Some(Group::Feedback))));
        }
        for issue in IssueKind::ALL {
            choices.push((
                issue.label().into(),
                Choice::Type(Some(Kind::Issue), Some(issue), Some(Group::Feedback)),
            ));
        }
        for group in [Group::Spelling, Group::Grammar, Group::Stale] {
            choices.push((group.label().into(), Choice::Type(None, None, Some(group))));
        }
        choices
    }

    pub(super) fn pick_type(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick("Show feedback by type…", self.types(), window, cx);
    }

    fn pick_author(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut names: Vec<_> = self.model.rows.iter().map(|r| r.author.clone()).collect();
        names.sort();
        names.dedup();
        let mut choices = vec![("Everyone".into(), Choice::Author(None))];
        choices.extend(names.into_iter().map(|name| (name.clone(), Choice::Author(Some(name)))));
        self.pick("Choose author…", choices, window, cx);
    }

    fn pick_status(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let statuses = [
            Status::Open,
            Status::Closed,
            Status::All,
            Status::Decided,
            Status::Outcome(Outcome::Resolved),
            Status::Outcome(Outcome::Dismissed),
            Status::Outcome(Outcome::Accepted),
            Status::Outcome(Outcome::Rejected),
        ];
        self.pick(
            "Show by status…",
            statuses
                .into_iter()
                .map(|s| (s.label().into(), Choice::Status(s)))
                .collect(),
            window,
            cx,
        );
    }

    fn pick_order(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick(
            "Order feedback…",
            [Order::Priority, Order::Reading, Order::Newest]
                .into_iter()
                .map(|o| (o.label().into(), Choice::Order(o)))
                .collect(),
            window,
            cx,
        );
    }

    pub(super) fn cycle_status(&mut self, cx: &mut Context<Self>) {
        self.filters.status = match self.filters.status {
            Status::Open => Status::Closed,
            Status::Closed | Status::Decided | Status::Outcome(_) => Status::All,
            Status::All => Status::Open,
        };
        self.relist(cx);
    }

    pub(super) fn toggle_document(&mut self, cx: &mut Context<Self>) {
        cx.emit(Event::Changed);
        self.filters.scope = if self.filters.scope == Scope::Project {
            self.model.previous.clone().map_or(Scope::Project, Scope::Document)
        } else {
            Scope::Project
        };
        self.relist(cx);
    }

    pub(super) fn filter_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let f = &self.filters;
        let type_name = if f.feedback_only && f.kind.is_none() {
            "Feedback".into()
        } else if f.checks {
            "Spelling and grammar".into()
        } else {
            self.types()
                .into_iter()
                .find_map(|(name, choice)| {
                    let Choice::Type(k, i, g) = choice else { return None };
                    (k == f.kind && i == f.issue && g == f.group).then_some(name)
                })
                .unwrap_or_default()
        };
        let count = [
            f.scope != Scope::Project,
            f.group.is_some() || f.checks || f.feedback_only,
            f.author.is_some(),
            f.status != Status::Open,
            f.import.is_some(),
        ]
        .into_iter()
        .filter(|b| *b)
        .count();
        let button = |id: &'static str, label: String, handler: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            Button::new(id)
                .small()
                .outline()
                .label(label)
                .on_click(cx.listener(move |this, _, w, cx| handler(this, w, cx)))
        };
        h_flex()
            .flex_wrap()
            .gap_2()
            .when(self.narrow, |bar| {
                bar.child(
                    Button::new("filters")
                        .outline()
                        .small()
                        .label(format!("Filters · {count}"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_filters = !this.show_filters;
                            cx.notify();
                        })),
                )
            })
            .when(!self.narrow || self.show_filters, |bar| {
                bar.child(button("scope", self.scope_name(), Self::pick_scope).max_w_56())
                    .child(button("kind", type_name, Self::pick_type))
                    .child(button(
                        "author",
                        f.author.clone().unwrap_or_else(|| "Everyone".into()),
                        Self::pick_author,
                    ))
                    .child(button("status", f.status.label().into(), Self::pick_status))
                    .child(button("order", self.order.label().into(), Self::pick_order))
            })
            .when(f.import.is_some(), |bar| {
                bar.child(
                    Button::new("import-filter")
                        .small()
                        .label("This import ×")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.filters.import = None;
                            this.relist(cx);
                        })),
                )
            })
            .when(count > 0 || !self.search.read(cx).value().is_empty(), |bar| {
                bar.child(
                    Button::new("clear-filters")
                        .ghost()
                        .small()
                        .label("Clear filters")
                        .on_click(cx.listener(|this, _, w, cx| this.clear(w, cx))),
                )
            })
    }
}
