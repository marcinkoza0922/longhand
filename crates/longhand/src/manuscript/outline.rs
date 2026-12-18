//! The outline (`docs/design/ui/views/manuscript.md#the-outline`): a
//! multi-level tree table with selectable, editable section rows (Acts,
//! Chapters…) and scene rows underneath. Lower levels can be expanded or
//! collapsed, scoped via parent/drill-down links, and items can be added or
//! deleted directly from the board.

mod columns;
mod editing;
mod layout;
mod render;
mod section_row;

use std::collections::{BTreeMap, HashSet};

use gpui_kit::*;
use longhand_core::{Project, Slug};

pub use self::columns::Column;
use self::editing::Editing;
use super::dropdown::{Dropdown, Host, Kind};
use super::model::{Filters, Line, Manuscript, Pending};
use super::{
    CollapseAll, EditSelected, ExpandAll, GoToParent, ItemRef, MoveDown, MoveFirst, MoveLast, MoveLeft, MovePageDown,
    MovePageUp, MoveRight, MoveUp, OpenSelected, SortByColumn, StopEditing,
};
use crate::binder::BinderRef;
use crate::story::StoryEvent;

pub const CONTEXT: &str = "Outline";

/// How many rows Page Up and Page Down move by.
const PAGE: isize = 12;

/// Which column the rows are sorted by, and whether the other way round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sort {
    column: Column,
    descending: bool,
}

pub struct OutlineView {
    focus: FocusHandle,
    manuscript: Manuscript,
    /// What is listed: the manuscript's visible lines, or its scenes sorted.
    rows: Vec<Line>,
    /// Container section IDs whose children are currently collapsed.
    collapsed: HashSet<Slug>,
    sort: Option<Sort>,
    /// Includes hidden columns, so showing one restores its position.
    order: Vec<Column>,
    hidden: Vec<Column>,
    dropdown: Option<Dropdown>,
    horizontal: ScrollHandle,
    viewport: Pixels,
    widths: BTreeMap<String, u16>,
    wrapped: Vec<String>,
    legend: bool,
    selected: Option<ItemRef>,
    column: Column,
    list: ListState,
    editing: Option<Editing>,
    edit_error: Option<SharedString>,
}

impl EventEmitter<StoryEvent> for OutlineView {}

impl Host for OutlineView {
    fn dropdown(&mut self) -> &mut Option<Dropdown> {
        &mut self.dropdown
    }
}

impl OutlineView {
    pub fn new(project: &Project, pending: &Pending, scope: Option<&Slug>, cx: &mut Context<Self>) -> Self {
        let manuscript = Manuscript::in_section(project, pending, scope);
        let initial = manuscript
            .scenes
            .first()
            .map(|scene| ItemRef::Scene(scene.id().clone()))
            .or_else(|| manuscript.sections.first().map(|sec| ItemRef::Section(sec.id.clone())));
        let mut this = Self {
            focus: cx.focus_handle(),
            selected: initial,
            manuscript,
            rows: Vec::new(),
            collapsed: HashSet::new(),
            sort: None,
            order: Column::ALL.into(),
            hidden: Vec::new(),
            dropdown: None,
            horizontal: ScrollHandle::new(),
            viewport: px(0.),
            widths: BTreeMap::new(),
            wrapped: Vec::new(),
            legend: false,
            column: Column::Title,
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            editing: None,
            edit_error: None,
        };
        this.relist();
        this
    }

    pub fn selected(&self) -> Option<&Slug> {
        match &self.selected {
            Some(ItemRef::Scene(id)) => Some(id),
            Some(ItemRef::Section(_)) | None => None,
        }
    }

    pub fn selected_item(&self) -> Option<BinderRef> {
        self.selected.as_ref().map(ItemRef::to_binder)
    }

    pub fn project_changed(&mut self, manuscript: Manuscript, cx: &mut Context<Self>) {
        let place = self.selected_row();
        let filtered = self.manuscript.planning.filters != manuscript.planning.filters;
        let scope_changed = self.manuscript.scope_id != manuscript.scope_id;
        // The schema may have been reordered or had a field removed.
        // Rebind visible columns and sort keys by their durable IDs.
        let state = (self.manuscript.fields != manuscript.fields).then(|| self.view_state());
        self.manuscript = manuscript;
        if let Some(state) = state {
            self.dropdown = None;
            self.restore_view_state(&state, cx);
        }
        if self.editing.as_ref().is_some_and(|editing| !self.item_exists(&editing.target)) {
            self.editing = None;
        }
        self.rebuild(place, filtered || scope_changed, cx);
    }

    fn item_exists(&self, item: &ItemRef) -> bool {
        match item {
            ItemRef::Scene(id) => self.manuscript.scene(id).is_some(),
            ItemRef::Section(id) => self.manuscript.section(id).is_some(),
        }
    }

    pub(super) fn rebuild(&mut self, place: Option<usize>, reset: bool, cx: &mut Context<Self>) {
        self.relist();
        if self.selected_row().is_none() {
            let row = if reset { 0 } else { place.unwrap_or(0).min(self.rows.len().saturating_sub(1)) };
            let near = self.rows.iter().skip(row).chain(self.rows.iter().take(row).rev());
            // When resetting onto a fresh scope/filter, prefer the first scene if any,
            // otherwise the nearest visible section or scene.
            let picked = if reset {
                near.clone()
                    .find_map(|line| match line {
                        Line::Scene(ix) => self.manuscript.scenes.get(*ix).map(|s| ItemRef::Scene(s.id().clone())),
                        Line::Section(_) | Line::Unplaced(_) | Line::Gap(_) => None,
                    })
                    .or_else(|| near.clone().find_map(|line| self.item_on(line)))
            } else {
                near.clone().find_map(|line| self.item_on(line))
            };
            self.select(picked, cx);
        } else if reset || self.selected_row() != place {
            self.scroll_to_selection();
        }
        cx.notify();
    }

    pub fn shows(&self, scene: &Slug) -> bool {
        self.manuscript.position(scene).is_some_and(|ix| self.rows.contains(&Line::Scene(ix)))
    }

    /// Select a scene and bring its row into view, expanding collapsed ancestors if needed.
    pub fn reveal(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        let target = ItemRef::Scene(scene.clone());
        let ancestors = self.manuscript.ancestors_of(&target);
        if ancestors.iter().any(|id| self.collapsed.remove(id)) {
            self.relist();
        }
        if self.shows(scene) {
            self.select(Some(target), cx);
        }
    }

    /// Select a section and bring its row into view, expanding collapsed ancestors if needed.
    pub fn reveal_section(&mut self, section: &Slug, cx: &mut Context<Self>) {
        let target = ItemRef::Section(section.clone());
        let ancestors = self.manuscript.ancestors_of(&target);
        if ancestors.iter().any(|id| self.collapsed.remove(id)) {
            self.relist();
        }
        if self.manuscript.section_position(section).is_some_and(|ix| self.rows.contains(&Line::Section(ix))) {
            self.select(Some(target), cx);
        }
    }

    // ---- Expanding & navigating levels --------------------------------------------

    pub(super) fn is_collapsed(&self, id: &Slug) -> bool {
        self.collapsed.contains(id)
    }

    pub(super) fn toggle_collapsed(&mut self, id: &Slug, cx: &mut Context<Self>) {
        self.finish(cx);
        if !self.collapsed.remove(id) {
            self.collapsed.insert(id.clone());
        }
        let place = self.selected_row();
        self.rebuild(place, false, cx);
        cx.emit(StoryEvent::StateChanged);
    }

    fn expand_all(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        let mut changed = false;
        for sec in &self.manuscript.sections {
            changed |= self.collapsed.remove(&sec.id);
        }
        if changed {
            let place = self.selected_row();
            self.rebuild(place, false, cx);
            cx.emit(StoryEvent::StateChanged);
        }
    }

    fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        let mut changed = false;
        for sec in &self.manuscript.sections {
            changed |= self.collapsed.insert(sec.id.clone());
        }
        if changed {
            let place = self.selected_row();
            self.rebuild(place, false, cx);
            cx.emit(StoryEvent::StateChanged);
        }
    }

    fn go_to_parent(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.manuscript.parent_crumb() {
            cx.emit(StoryEvent::ScopeSection(parent.section.clone()));
        }
    }

    // ---- What it remembers --------------------------------------------------------

    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        state.insert("column".into(), self.column.key(&self.manuscript).into());
        state.insert("legend".into(), self.legend.into());
        let order = self.columns().map(|c| c.key(&self.manuscript).into()).collect();
        state.insert("columns".into(), toml::Value::Array(order));
        let all = self.order.iter().map(|c| c.key(&self.manuscript).into()).collect();
        state.insert("order".into(), toml::Value::Array(all));
        let widths = self.widths.iter().map(|(k, v)| (k.clone(), i64::from(*v).into())).collect();
        state.insert("widths".into(), toml::Value::Table(widths));
        state.insert("wrap".into(), toml::Value::Array(self.wrapped.iter().cloned().map(Into::into).collect()));
        if !self.collapsed.is_empty() {
            let mut ids: Vec<String> = self.collapsed.iter().map(ToString::to_string).collect();
            ids.sort();
            state.insert("collapsed".into(), toml::Value::Array(ids.into_iter().map(Into::into).collect()));
        }
        if let Some(sort) = self.sort {
            state.insert("sort".into(), sort.column.key(&self.manuscript).into());
            state.insert("descending".into(), sort.descending.into());
        }
        state
    }

    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        let from_key = |key: &str| Column::from_key(key, &self.manuscript);
        let column = |key: &str| state.get(key).and_then(|v| v.as_str()).and_then(from_key);
        self.column = column("column").unwrap_or(Column::Title);
        let descending = state.get("descending").and_then(toml::Value::as_bool).unwrap_or(false);
        self.sort = column("sort").map(|column| Sort { column, descending });
        self.legend = state.get("legend").and_then(toml::Value::as_bool).unwrap_or_default();
        self.collapsed = state
            .get("collapsed")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| Slug::new(v.as_str()?).ok())
            .collect();
        let mut visible = Vec::new();
        if let Some(columns) = state.get("columns").and_then(toml::Value::as_array) {
            visible.extend(columns.iter().filter_map(|key| from_key(key.as_str()?)));
        } else {
            let hidden = state.get("hidden").and_then(toml::Value::as_array);
            visible.extend(Column::ALL.into_iter().filter(|c| {
                !hidden.is_some_and(|keys| keys.iter().any(|key| key.as_str() == Some(c.key(&self.manuscript))))
            }));
        }
        let stored = state.get("order").and_then(toml::Value::as_array);
        let mut order = vec![Column::Title];
        let known = stored.into_iter().flatten().filter_map(|key| from_key(key.as_str()?));
        for column in known.chain(visible.iter().copied()).chain(self.all_columns()) {
            if !order.contains(&column) {
                order.push(column);
            }
        }
        self.hidden = order.iter().copied().filter(|c| *c != Column::Title && !visible.contains(c)).collect();
        self.order = order;
        self.widths = state
            .get("widths")
            .and_then(toml::Value::as_table)
            .into_iter()
            .flatten()
            .filter_map(|(key, width)| Some((key.clone(), u16::try_from(width.as_integer()?).ok()?.clamp(56, 960))))
            .collect();
        self.wrapped = state
            .get("wrap")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        self.check_columns();
        self.relist();
        self.reveal_column();
        cx.notify();
    }

    // ---- The rows -------------------------------------------------------------------

    fn relist(&mut self) {
        let editing_scene = self.editing.as_ref().and_then(|edit| match &edit.target {
            ItemRef::Scene(id) => Some(id),
            ItemRef::Section(_) => None,
        });
        self.rows = match self.sort {
            None => self.manuscript.visible_lines(editing_scene, &self.collapsed),
            Some(sort) => {
                let mut order = columns::sorted(&self.manuscript, sort.column, sort.descending);
                order.retain(|ix| self.manuscript.scenes.get(*ix).is_some_and(|s| self.manuscript.visible(s, editing_scene)));
                if let Some(id) = editing_scene
                    && let Some(index) = self.manuscript.position(id)
                    && let Some(old) = self.rows.iter().position(|row| row == &Line::Scene(index))
                    && let Some(new) = order.iter().position(|ix| *ix == index)
                {
                    order.remove(new);
                    order.insert(old.min(order.len()), index);
                }
                order.into_iter().map(Line::Scene).collect()
            }
        };
        if self.list.item_count() != self.rows.len() {
            let mut top = self.list.logical_scroll_top();
            top.item_ix = top.item_ix.min(self.rows.len().saturating_sub(1));
            self.list.reset(self.rows.len());
            self.list.scroll_to(top);
        } else {
            self.list.remeasure();
        }
    }

    /// A click on a column's title, or its key: ascending, then descending,
    /// then the manuscript's own order.
    fn sort_by(&mut self, column: Column, cx: &mut Context<Self>) {
        let sort = match self.sort {
            Some(Sort { column: by, descending: false }) if by == column => Some(Sort { column, descending: true }),
            Some(Sort { column: by, descending: true }) if by == column => None,
            Some(_) | None => Some(Sort { column, descending: false }),
        };
        self.column = column;
        self.set_sort(sort, cx);
    }

    fn set_sort(&mut self, sort: Option<Sort>, cx: &mut Context<Self>) {
        self.finish(cx);
        self.sort = sort;
        self.relist();
        self.scroll_to_selection();
        cx.emit(StoryEvent::StateChanged);
        cx.notify();
    }

    // ---- The selection ----------------------------------------------------------------

    fn item_on(&self, line: &Line) -> Option<ItemRef> {
        match line {
            Line::Scene(ix) => self.manuscript.scenes.get(*ix).map(|s| ItemRef::Scene(s.id().clone())),
            Line::Section(ix) => self.manuscript.sections.get(*ix).map(|s| ItemRef::Section(s.id.clone())),
            Line::Unplaced(_) | Line::Gap(_) => None,
        }
    }

    fn selected_row(&self) -> Option<usize> {
        match self.selected.as_ref()? {
            ItemRef::Scene(id) => {
                let ix = self.manuscript.position(id)?;
                self.rows.iter().position(|line| *line == Line::Scene(ix))
            }
            ItemRef::Section(id) => {
                let ix = self.manuscript.section_position(id)?;
                self.rows.iter().position(|line| *line == Line::Section(ix))
            }
        }
    }

    fn select(&mut self, item: Option<ItemRef>, cx: &mut Context<Self>) {
        if self.selected != item {
            self.finish(cx);
            self.selected = item;
            cx.emit(StoryEvent::Selected(self.selected.as_ref().map(ItemRef::to_binder)));
        }
        self.scroll_to_selection();
        cx.notify();
    }

    fn scroll_to_selection(&self) {
        self.reveal_column();
        let Some(row) = self.selected_row() else { return };
        let heading =
            row.checked_sub(1).is_some_and(|above| matches!(self.rows.get(above), Some(Line::Section(_) | Line::Unplaced(_))));
        super::show_row(&self.list, row, heading);
    }

    /// Move the selection `by` rows across all visible sections and scenes.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let items: Vec<ItemRef> = self.rows.iter().filter_map(|line| self.item_on(line)).collect();
        let at = self.selected.as_ref().and_then(|id| items.iter().position(|item| item == id));
        let ix = at.map_or(0, |at| at.saturating_add_signed(by).min(items.len().saturating_sub(1)));
        if let Some(item) = items.get(ix) {
            self.select(Some(item.clone()), cx);
        }
    }

    fn step_column(&mut self, right: bool, cx: &mut Context<Self>) {
        self.finish(cx);
        let columns: Vec<_> = self.columns().collect();
        let at = columns.iter().position(|column| *column == self.column).unwrap_or(0);
        let at = if right { at + 1 } else { at.saturating_sub(1) };
        if let Some(column) = columns.get(at) {
            self.column = *column;
            self.reveal_column();
            cx.notify();
        }
    }

    fn open(&self, cx: &mut Context<Self>) {
        match &self.selected {
            Some(ItemRef::Scene(scene)) => cx.emit(StoryEvent::Open(BinderRef::Scene(scene.clone()))),
            Some(ItemRef::Section(section)) => cx.emit(StoryEvent::ScopeSection(Some(section.clone()))),
            None => {}
        }
    }

    // ---- Actions ------------------------------------------------------------------------

    fn actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let end = isize::MAX;
        root.on_action(cx.listener(|this, _: &MoveUp, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.step_column(false, cx)))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.step_column(true, cx)))
            .on_action(cx.listener(|this, _: &MovePageUp, _, cx| this.step(-PAGE, cx)))
            .on_action(cx.listener(|this, _: &MovePageDown, _, cx| this.step(PAGE, cx)))
            .on_action(cx.listener(move |this, _: &MoveFirst, _, cx| this.step(-end, cx)))
            .on_action(cx.listener(move |this, _: &MoveLast, _, cx| this.step(end, cx)))
            .on_action(cx.listener(|this, _: &OpenSelected, _, cx| this.open(cx)))
            .on_action(cx.listener(|this, _: &EditSelected, window, cx| this.edit_cell(window, cx)))
            .on_action(cx.listener(|this, _: &StopEditing, window, cx| this.stop_editing(window, cx)))
            .on_action(cx.listener(|this, _: &SortByColumn, _, cx| this.sort_by(this.column, cx)))
            .on_action(cx.listener(|this, _: &GoToParent, _, cx| this.go_to_parent(cx)))
            .on_action(cx.listener(|this, _: &ExpandAll, _, cx| this.expand_all(cx)))
            .on_action(cx.listener(|this, _: &CollapseAll, _, cx| this.collapse_all(cx)))
            .on_action(cx.listener(|this, _: &super::FilterScenes, window, cx| this.show(Kind::Filters, window, cx)))
            .on_action(
                cx.listener(|_, _: &super::ClearFilters, _, cx| cx.emit(StoryEvent::FilterScenes(Filters::default()))),
            )
            .on_action(cx.listener(|this, _: &super::ChooseColumns, window, cx| this.show(Kind::Columns, window, cx)))
            .on_action(cx.listener(|this, _: &super::ColumnOptions, window, cx| {
                this.reveal_column();
                this.show(Kind::Heading(this.column), window, cx);
            }))
            .on_action(cx.listener(|this, _: &super::ToggleThreadLegend, _, cx| {
                this.legend = !this.legend;
                cx.emit(StoryEvent::StateChanged);
                cx.notify();
            }))
    }
}

impl Focusable for OutlineView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
