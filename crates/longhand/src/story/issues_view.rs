//! Issues document. The workspace supplies snapshots and handles all writes.

mod detail;
pub(crate) use detail::{decision_buttons, text_preview};
mod checks;
pub(crate) use checks::{Proofread,check_buttons};
mod filters;
mod model;
mod render;
mod layout;
mod preview;
pub(crate) use preview::Preview;
use crate::binder::BinderRef;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use longhand_core::{
    Slug,
    review::{Document, Outcome, ReviewKey},
};
use model::{Filters, Order, Status};
pub(crate) use model::outcome_label;
pub use model::{Checking,Group, Model, RecordSuggestionItem, Row, Scope, StaleItem};
use std::rc::Rc;

pub const CONTEXT: &str = "IssuesView";
actions!(
    issues_view,
    [
        SelectNext,
        SelectPrevious,
        SelectFirst,
        SelectLast,
        SelectPageDown,
        SelectPageUp,
        OpenSelected,
        CycleStatus,
        FilterKind,
        ToggleInScene,
        ClearFilters
    ]
);

pub enum Event {
    Preview(ReviewKey),
    Jump(Rc<Row>, Option<usize>, bool),
    Decide(Rc<Row>, bool),
    Reply(ReviewKey),
    AddLocation(Slug),
    SuggestFor(Rc<Row>),
    Dismiss(Slug),
    Delete(Slug),
    Link(ReviewKey),
    MarkCurrent(Rc<Row>),
    Retry,
    Check(bool),
    Proofread(Rc<Row>,Proofread),
    Compare(longhand_core::story::RecordRef),
    Back,
    Changed,
}

pub struct IssuesView {
    model: Rc<Model>,
    rows: Vec<Rc<Row>>,
    visible: Vec<usize>,
    filters: Filters,
    order: Order,
    collapsed: Vec<Group>,
    chosen: Vec<Group>,
    selected: Option<ReviewKey>,
    arrival: crate::arrival::Arrival<ReviewKey>,
    comparison: Option<Rc<longhand_core::diff::Diff>>,
    focus: FocusHandle,
    detail_focus: FocusHandle,
    search: Entity<InputState>,
    _input: Subscription,
    scroll: UniformListScrollHandle,
    detail_scroll: ScrollHandle,
    layout: layout::Layout,
    preferences: layout::Preferences,
    divider_drag: Option<layout::DividerDrag>,
    preview: preview::State,
    pub(crate) reflow: crate::page::reflow::Reflow,
    width: Pixels,
    narrow: bool,
    showing_detail: bool,
    show_filters: bool,
    fields: [filters::Field;5],
    shortcut: Option<Subscription>,
    stepped: bool,
}

impl EventEmitter<Event> for IssuesView {}
impl Focusable for IssuesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl IssuesView {
    pub fn new(model: Rc<Model>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search feedback…"));
        let input = cx.subscribe(&search, |this: &mut Self, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.relist(cx);
            }
        });
        let mut page = Self {
            model,
            rows: Vec::new(),
            visible: Vec::new(),
            filters: Default::default(),
            order: Default::default(),
            collapsed: Vec::new(),
            chosen: Vec::new(),
            selected: None,
            arrival: Default::default(),
            comparison: None,
            focus: cx.focus_handle().tab_stop(true),
            detail_focus: cx.focus_handle().tab_stop(true),
            search,
            _input: input,
            scroll: UniformListScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            layout: Default::default(),
            preferences: Default::default(),
            divider_drag: None,
            preview: Default::default(),
            reflow: Default::default(),
            width: px(0.),
            narrow: false,
            showing_detail: false,
            show_filters: false,
            fields: Self::fields(window,cx),
            shortcut: None,
            stepped: false,
        };
        page.relist(cx);
        page
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        if self.narrow && self.showing_detail {
            self.detail_focus.focus(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
    }

    pub fn focused_preview(&self, window: &Window, cx: &App) -> bool {
        (self.detail_focus.contains_focused(window, cx) || self.focus.is_focused(window))
            && (!self.narrow || self.showing_detail)
    }

    pub fn selected(&self) -> Option<BinderRef> {
        match self.selected.as_ref()? {
            ReviewKey::Issue(id) => Some(BinderRef::Issue(id.clone())),
            ReviewKey::Scene(..) | ReviewKey::Entry(..) | ReviewKey::Record(_) | ReviewKey::Language { .. } | ReviewKey::Stale(_) => None,
        }
    }

    pub fn scope(&self) -> &Scope { &self.filters.scope }

    pub(crate) fn shows_open_project_issues(&self, cx: &App) -> bool {
        let f = &self.filters;
        f.scope == Scope::Project && f.status == Status::Open && f.kind.is_none()
            && f.issue.is_none() && f.group.is_none() && f.author.is_none() && f.import.is_none()
            && !f.checks && !f.feedback_only && self.search.read(cx).value().is_empty()
    }

    #[cfg(test)]
    pub fn first_kind(&self) -> Option<longhand_core::review::Kind> {
        self.rows.first().map(|row| row.summary.kind)
    }

    pub fn row(&self) -> Option<&Rc<Row>> {
        self.rows
            .iter()
            .find(|row| Some(&row.summary.key) == self.selected.as_ref())
    }

    pub fn set_comparison(&mut self, key: &ReviewKey, diff: longhand_core::diff::Diff, cx: &mut Context<Self>) {
        if self.selected.as_ref() == Some(key) {
            self.comparison = Some(Rc::new(diff));
            cx.notify();
        }
    }

    pub fn update_model(&mut self, model: Rc<Model>, cx: &mut Context<Self>) {
        self.model = model;
        self.comparison = None;
        self.relist(cx);
    }

    pub fn show_progress(&mut self, book: Option<Slug>, kind: Option<longhand_core::review::Kind>,
        outcome: Option<Outcome>, checks: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.filters = Filters {
            scope: book.map_or(Scope::Project, Scope::Section),
            kind,
            status: if kind == Some(longhand_core::review::Kind::Suggestion) && outcome.is_none() {
                Status::Decided
            } else {
                outcome.map_or(Status::All, Status::Outcome)
            },
            feedback_only: !checks,
            checks,
            ..Default::default()
        };
        self.search.update(cx, |input, cx| input.set_value("", window, cx));
        self.collapsed.clear();
        self.chosen = Group::ALL.to_vec();
        self.relist(cx);
        self.focus(window, cx);
        cx.emit(Event::Changed);
    }

    fn relist(&mut self, cx: &mut Context<Self>) {
        self.arrival.clear();
        let proof = self.model.stage(&self.filters.scope) == longhand_core::levels::Stage::Proofreading;
        for group in Group::ALL {
            if self.chosen.contains(&group) {
                continue;
            }
            self.collapsed.retain(|g| *g != group);
            if group == Group::Stale || !proof && group != Group::Feedback {
                self.collapsed.push(group);
            }
        }
        if let Some(row) = self.rows.iter().find(|r| Some(&r.summary.key) == self.selected.as_ref())
            && !self.chosen.contains(&row.group)
        {
            self.collapsed.retain(|g| *g != row.group);
        }
        let old = std::mem::take(&mut self.rows);
        self.rows = model::filtered(&self.model, &self.filters, self.order, &self.search.read(cx).value());
        // With no feedback, let the writer reach the first result without
        // overriding a deliberate choice to collapse its group.
        if let Some(row) = self.rows.first()
            && !self.chosen.contains(&row.group)
            && self.rows.iter().all(|r| self.collapsed.contains(&r.group))
        {
            self.collapsed.retain(|group| *group != row.group);
        }
        self.visible = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| (!self.collapsed.contains(&r.group)).then_some(i))
            .collect();
        let keys: std::collections::HashSet<_> = self
            .visible
            .iter()
            .filter_map(|i| self.rows.get(*i))
            .map(|r| &r.summary.key)
            .collect();
        let present = |key: &ReviewKey| keys.contains(key);
        let next = self
            .selected
            .as_ref()
            .filter(|key| present(key))
            .cloned()
            .or_else(|| {
                let pos = old
                    .iter()
                    .position(|r| Some(&r.summary.key) == self.selected.as_ref())?;
                old.iter()
                    .skip(pos + 1)
                    .chain(old.iter().take(pos).rev())
                    .find(|r| present(&r.summary.key))
                    .map(|r| r.summary.key.clone())
            })
            .or_else(|| {
                self.visible
                    .first()
                    .and_then(|i| self.rows.get(*i))
                    .map(|r| r.summary.key.clone())
            });
        self.select(next, cx);
    }

    fn select(&mut self, key: Option<ReviewKey>, cx: &mut Context<Self>) {
        if self.selected != key {
            self.arrival.clear();
            self.selected = key;
            self.comparison = None;
            self.preview.clear();
            self.detail_scroll.set_offset(point(px(0.), px(0.)));
            if let Some(pos) = self.position() {
                self.scroll.scroll_to_item(pos, ScrollStrategy::Nearest);
            }
        }
        self.request_preview(cx);
        if self.selected.is_none() {
            self.showing_detail = false;
        }
        cx.notify();
    }

    fn position(&self) -> Option<usize> {
        self.visible.iter().position(|i| {
            self.rows
                .get(*i)
                .is_some_and(|r| Some(&r.summary.key) == self.selected.as_ref())
        })
    }

    fn select_index(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.visible.get(index).and_then(|i| self.rows.get(*i)) else {
            return;
        };
        self.stepped = true;
        self.select(Some(row.summary.key.clone()), cx);
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let next = self
            .position()
            .unwrap_or_default()
            .saturating_add_signed(by)
            .min(self.visible.len().saturating_sub(1));
        self.select_index(next, cx);
    }

    pub fn step_open(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let open: Vec<_> = self.visible.iter()
            .filter_map(|index| self.rows.get(*index))
            .filter(|r| r.summary.outcome == Outcome::Open)
            .map(|r| r.summary.key.clone())
            .collect();
        let len = open.len();
        if len == 0 {
            if !matches!(self.filters.status, Status::Open) { self.show_filters=true; cx.notify(); }
            return;
        }
        let pos = open.iter().position(|k| Some(k) == self.selected.as_ref());
        let index = match (pos, self.stepped, forward) {
            (Some(i), true, true) => (i + 1) % len,
            (Some(i), true, false) => (i + len - 1) % len,
            (_, _, true) => 0,
            (_, _, false) => len - 1,
        };
        self.stepped = true;
        self.select(open.get(index).cloned(), cx);
        if let Some(row) = self.row().cloned() {
            if row.proposal.is_some() {
                self.show_detail(window, cx);
            } else {
                self.jump(row, false, cx);
            }
        }
    }

    fn jump(&self, row: Rc<Row>, side: bool, cx: &mut Context<Self>) {
        let location = if row.stale.is_some() {
            None
        } else {
            row.first_location(&self.filters.scope)
        };
        cx.emit(Event::Jump(row, location, side));
    }

    fn show_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.showing_detail = true;
        self.detail_focus.focus(window, cx);
        cx.notify();
    }

    fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.row().cloned() {
            if self.narrow && !self.showing_detail {
                self.show_detail(window, cx);
            } else {
                self.jump(row, false, cx);
            }
        }
    }

    pub fn select_reopened(&mut self, id: &Slug, cx: &mut Context<Self>) {
        if !matches!(self.filters.status,Status::All) {self.filters.status = Status::Open;}
        self.relist(cx);
        if self.rows.iter().any(|row|row.summary.key==ReviewKey::Issue(id.clone())){self.select(Some(ReviewKey::Issue(id.clone())), cx);}
    }

    pub fn reveal(&mut self, id: &Slug, window: &mut Window, cx: &mut Context<Self>) {
        self.reveal_key(&ReviewKey::Issue(id.clone()), window, cx);
    }

    pub fn reveal_key(&mut self, key: &ReviewKey, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_key(key, window, cx) {
            self.arrival.flash(key.clone(), |view| &mut view.arrival, cx);
        }
    }

    fn show_key(&mut self, key: &ReviewKey, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(row) = self.model.rows.iter().find(|r| &r.summary.key == key).cloned() else {
            return false;
        };
        if !self
            .visible
            .iter()
            .any(|i| self.rows.get(*i).is_some_and(|r| &r.summary.key == key))
        {
            self.clear(window, cx);
            if row.summary.outcome != Outcome::Open {
                self.filters.status = Status::Closed;
            }
            self.collapsed.retain(|g| *g != row.group);
            if !self.chosen.contains(&row.group) { self.chosen.push(row.group); }
            self.relist(cx);
        }
        self.select(Some(key.clone()), cx);
        self.show_detail(window, cx);
        true
    }

    pub fn diagnostics(&mut self, doc: Document, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
        self.filters.scope = Scope::Document(doc);
        cx.emit(Event::Changed);
        self.filters.checks = true;
        self.chosen.extend([Group::Spelling, Group::Grammar]);
        self.collapsed
            .retain(|g| !matches!(g, Group::Spelling | Group::Grammar));
        self.relist(cx);
        self.focus(window, cx);
    }

    pub fn imported(&mut self, id: String, key: &ReviewKey, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
        self.filters.import = Some(id);
        self.collapsed.retain(|g| *g != Group::Feedback);
        self.relist(cx);
        self.show_key(key, window, cx);
    }

    pub(crate) fn show_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear(window, cx);
        self.showing_detail = false;
        self.focus(window, cx);
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filters = Filters::default();
        cx.emit(Event::Changed);
        self.search.update(cx, |input, cx| input.set_value("", window, cx));
        self.relist(cx);
    }

    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        state.insert("order".into(), self.order.label().into());
        state.insert("chosen".into(), toml::Value::Array(self.chosen.iter().map(|g| g.label().into()).collect()));
        state.insert(
            "collapsed".into(),
            toml::Value::Array(self.collapsed.iter().map(|g| g.label().into()).collect()),
        );
        state
    }

    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        self.order = [Order::Priority, Order::Reading, Order::Newest]
            .into_iter()
            .find(|o| Some(o.label()) == state.get("order").and_then(toml::Value::as_str))
            .unwrap_or_default();
        if let Some(groups) = state.get("collapsed").and_then(toml::Value::as_array) {
            self.chosen = state.get("chosen").and_then(toml::Value::as_array).map_or_else(
                || Group::ALL.to_vec(),
                |chosen| Group::ALL.into_iter().filter(|g| chosen.iter().any(|v| v.as_str() == Some(g.label()))).collect(),
            );
            self.collapsed = Group::ALL
                .into_iter()
                .filter(|g| groups.iter().any(|v| v.as_str() == Some(g.label())))
                .collect();
        }
        self.relist(cx);
    }
}
