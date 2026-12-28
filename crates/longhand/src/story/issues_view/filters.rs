//! Scope, type, author, status and sort choices.
use super::*;
use crate::choice_select::{ChoiceDelegate, ChoiceItem, ChoiceValue};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    select::{Select, SelectEvent, SelectState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::{issue::IssueKind, review::Kind};

#[derive(Clone, PartialEq)]
enum Choice {
    Scope(Scope),
    Type(Option<Kind>, Option<IssueKind>, Option<Group>),
    Author(Option<String>),
    Status(Status),
    Order(Order),
}

type Delegate = ChoiceDelegate<Choice>;
pub(super) struct Field {
    state: Entity<SelectState<Delegate>>,
    source: Delegate,
    selected: Option<ChoiceValue<Choice>>,
}

impl Field {
    fn new(searchable: bool, window: &mut Window, cx: &mut Context<IssuesView>) -> Self {
        let source = Delegate::new(vec![], None);
        let state =
            cx.new(|cx| SelectState::new(source.clone(), None, window, cx).searchable(searchable));
        cx.subscribe(&state, |page, _, event: &SelectEvent<Delegate>, cx| {
            if let SelectEvent::Confirm(Some(ChoiceValue::Item(choice))) = event {
                page.apply(choice, cx);
            }
        })
        .detach();
        Self {
            state,
            source,
            selected: None,
        }
    }
    fn sync(
        &mut self,
        details: Option<&std::collections::HashMap<Scope, String>>,
        items: Vec<(String, Choice)>,
        selected: Choice,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.state.read(cx).is_open() {
            return;
        }
        let source = Delegate::new(
            items
                .into_iter()
                .map(|(label, value)| {
                    let detail = match &value {
                        Choice::Scope(scope) => details
                            .and_then(|map| map.get(scope))
                            .cloned()
                            .map(Into::into),
                        Choice::Status(Status::Decided) => Some("Accepted or rejected".into()),
                        Choice::Type(_, Some(_), _) => Some("Issues".into()),
                        Choice::Order(Order::Priority) => Some(label.clone().into()),
                        Choice::Type(..)
                        | Choice::Author(_)
                        | Choice::Status(_)
                        | Choice::Order(_) => None,
                    };
                    let label = if matches!(value, Choice::Order(Order::Priority)) {
                        Order::Priority.label().to_owned()
                    } else {
                        label
                    };
                    ChoiceItem::item(label, detail, value)
                })
                .collect(),
            None,
        );
        let changed = !source.same_source(&self.source);
        let selected = ChoiceValue::Item(selected);
        if changed
            || self.selected.as_ref() != Some(&selected)
            || self
                .state
                .read(cx)
                .selected_value()
                .is_some_and(|value| value != &selected)
        {
            self.state.update(cx, |state, cx| {
                if changed {
                    state.set_items(source.clone(), window, cx);
                }
                state.set_selected_value(&selected, window, cx);
            });
            self.source = source;
            self.selected = Some(selected);
        }
    }
    fn select(&self, label: &'static str, placeholder: String) -> Select<Delegate> {
        Select::new(&self.state)
            .small()
            .accessibility_label(label)
            .placeholder(placeholder)
            .menu_width(rems(22.))
            .menu_max_h(rems(16.))
    }

    fn render(&self, label: &'static str, placeholder: String, cx: &App) -> Div {
        v_flex()
            .gap_1()
            .min_w_0()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .child(self.select(label, placeholder))
    }
}

impl IssuesView {
    pub(super) fn fields(window: &mut Window, cx: &mut Context<Self>) -> [Field; 5] {
        [true, false, true, false, false].map(|searchable| Field::new(searchable, window, cx))
    }
    fn apply(&mut self, choice: &Choice, cx: &mut Context<Self>) {
        match choice {
            Choice::Scope(scope) => self.filters.scope = scope.clone(),
            Choice::Type(kind, issue, group) => {
                self.filters.kind = *kind;
                self.filters.issue = *issue;
                self.filters.group = *group;
                self.filters.checks = false;
                self.filters.feedback_only = false;
                if let Some(group) = group {
                    self.collapsed.retain(|g| g != group);
                    if !self.chosen.contains(group) {
                        self.chosen.push(*group);
                    }
                }
            }
            Choice::Author(author) => self.filters.author = author.clone(),
            Choice::Status(status) => self.filters.status = *status,
            Choice::Order(order) => {
                self.order = *order;
            }
        }
        self.relist(cx);
        cx.emit(Event::Changed);
    }
    pub(super) fn dropdown_open(&self, cx: &App) -> bool {
        self.fields
            .iter()
            .any(|field| field.state.read(cx).is_open())
    }
    pub(super) fn pick_type(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_filters = true;
        let [_, kind, ..] = &self.fields;
        let state = kind.state.clone();
        let focus = self.focus.clone();
        let subscription = cx.observe_in(&state, window, move |page, state, w, cx| {
            if !state.read(cx).is_open() {
                page.shortcut = None;
                focus.focus(w, cx);
            }
        });
        self.shortcut = Some(subscription);
        state.update(cx, |state, cx| state.open(window, cx));
        cx.notify();
    }
    fn scope_name(&self) -> String {
        self.model
            .scopes
            .iter()
            .find(|(scope, _)| scope == &self.filters.scope)
            .map_or_else(|| "Choose scope…".into(), |(_, label)| label.clone())
    }

    fn types(&self) -> Vec<(String, Choice)> {
        let mut choices = vec![("All types".into(), Choice::Type(None, None, None))];
        for (kind, label) in [
            (Kind::Issue, "Issues"),
            (Kind::Comment, "Comments"),
            (Kind::Suggestion, "Suggestions"),
            (Kind::PreviousEdit, "Previous edits"),
        ] {
            if kind == Kind::PreviousEdit && !self.model.rows.iter().any(|r| r.summary.kind == kind)
            {
                continue;
            }
            choices.push((
                label.into(),
                Choice::Type(Some(kind), None, Some(Group::Feedback)),
            ));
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

    pub(super) fn cycle_status(&mut self, cx: &mut Context<Self>) {
        self.filters.status = match self.filters.status {
            Status::Open => Status::Closed,
            Status::Closed | Status::Decided | Status::Outcome(_) => Status::All,
            Status::All => Status::Open,
        };
        self.relist(cx);
        cx.emit(Event::Changed);
    }

    pub(super) fn toggle_document(&mut self, cx: &mut Context<Self>) {
        self.filters.scope = if self.filters.scope == Scope::Project {
            self.model
                .previous
                .clone()
                .map_or(Scope::Project, Scope::Document)
        } else {
            Scope::Project
        };
        self.relist(cx);
        cx.emit(Event::Changed);
    }

    pub(super) fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let types = self.types();
        let [scope, kind, author, status, order] = &mut self.fields;
        let f = &self.filters;
        scope.sync(
            Some(&self.model.scope_details),
            self.model
                .scopes
                .iter()
                .map(|(s, name)| (name.clone(), Choice::Scope(s.clone())))
                .collect(),
            Choice::Scope(f.scope.clone()),
            window,
            cx,
        );
        kind.sync(
            None,
            types,
            if f.checks || f.feedback_only && f.kind.is_none() {
                Choice::Type(None, None, Some(Group::Feedback))
            } else {
                Choice::Type(
                    f.kind,
                    f.issue,
                    f.group.or_else(|| f.kind.map(|_| Group::Feedback)),
                )
            },
            window,
            cx,
        );
        let mut names: Vec<_> = self.model.rows.iter().map(|r| r.author.clone()).collect();
        names.sort();
        names.dedup();
        let mut choices = vec![("Everyone".into(), Choice::Author(None))];
        choices.extend(
            names
                .into_iter()
                .map(|name| (name.clone(), Choice::Author(Some(name)))),
        );
        author.sync(None, choices, Choice::Author(f.author.clone()), window, cx);
        status.sync(
            None,
            [
                Status::Open,
                Status::Closed,
                Status::All,
                Status::Decided,
                Status::Outcome(Outcome::Resolved),
                Status::Outcome(Outcome::Dismissed),
                Status::Outcome(Outcome::Accepted),
                Status::Outcome(Outcome::Rejected),
            ]
            .into_iter()
            .map(|s| (s.label().into(), Choice::Status(s)))
            .collect(),
            Choice::Status(f.status),
            window,
            cx,
        );
        let groups = self.model.groups(&f.scope, Order::Priority);
        let priority = if groups.first() == Some(&Group::Feedback) {
            "Feedback first"
        } else {
            "Spelling and grammar first"
        };
        order.sync(
            None,
            vec![
                (priority.into(), Choice::Order(Order::Priority)),
                (Order::Reading.label().into(), Choice::Order(Order::Reading)),
                (Order::Newest.label().into(), Choice::Order(Order::Newest)),
            ],
            Choice::Order(self.order),
            window,
            cx,
        );
    }
    pub(super) fn order_field(&self, cx: &App) -> Div {
        let [.., order] = &self.fields;
        h_flex()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Order"),
            )
            .child(
                div()
                    .w(rems(11.))
                    .child(order.select("Order", self.order.label().into())),
            )
    }
    pub(super) fn filter_bar(
        &self,
        compact: bool,
        one_column: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let f = &self.filters;
        let type_name = if f.feedback_only && f.kind.is_none() {
            "Feedback".into()
        } else if f.checks {
            "Spelling and grammar".into()
        } else {
            self.types()
                .into_iter()
                .find_map(|(name, choice)| {
                    let Choice::Type(k, i, g) = choice else {
                        return None;
                    };
                    (k == f.kind && i == f.issue && (g == f.group || f.kind.is_some()))
                        .then_some(name)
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
        let [scope, kind, author, status, _] = &self.fields;
        let expanded = !compact || self.show_filters;
        let mut summary = vec![self.scope_name()];
        if type_name != "All types" {
            summary.push(type_name.clone());
        }
        if let Some(name) = &f.author {
            summary.push(name.clone());
        }
        summary.push(f.status.label().into());
        let fields = [
            scope.render("Scope", self.scope_name(), cx),
            kind.render("Type", type_name, cx),
            author.render("Author", "Everyone".into(), cx),
            status.render("Status", "Open".into(), cx),
        ];
        let width = if one_column {
            relative(1.)
        } else if compact {
            relative(0.48)
        } else {
            relative(0.19)
        };
        h_flex()
            .flex_wrap()
            .gap_2()
            .items_end()
            .when(compact, |bar| {
                bar.child(
                    Button::new("filters")
                        .small()
                        .ghost()
                        .label(format!(
                            "{} Filters{}",
                            if expanded { "▾" } else { "▸" },
                            if count == 0 {
                                String::new()
                            } else {
                                format!(" · {count}")
                            }
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_filters = !this.show_filters;
                            cx.notify();
                        })),
                )
            })
            .when(!compact, |bar| {
                bar.child(div().text_sm().pb_1().child("Filter by"))
            })
            .when(expanded, |bar| {
                bar.children(fields.into_iter().map(|field| field.w(width)))
            })
            .when(!expanded, |bar| {
                bar.child(
                    div()
                        .text_sm()
                        .flex_1()
                        .min_w_0()
                        .child(summary.join(" · ")),
                )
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
            .when(
                count > 0 || !self.search.read(cx).value().is_empty(),
                |bar| {
                    bar.child(
                        Button::new("clear-filters")
                            .ghost()
                            .small()
                            .label("Clear filters")
                            .on_click(cx.listener(|this, _, w, cx| this.clear(w, cx))),
                    )
                },
            )
    }
}
