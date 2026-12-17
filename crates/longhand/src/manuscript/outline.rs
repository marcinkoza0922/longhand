//! The outline (`docs/design/ui/views/manuscript.md#the-outline`): a table
//! with a row per scene under its chapter's heading. A cell is edited in
//! place ([`editing`]); sorting by a column ([`columns`]) lists the scenes
//! without their headings and never changes the manuscript.

mod columns;
mod editing;
mod layout;
mod render;

use std::collections::BTreeMap;

use gpui_kit::*;
use longhand_core::{Project, Slug};

pub use self::columns::Column;
use self::editing::Editing;
use super::dropdown::{Dropdown, Host, Kind};
use super::model::{Filters, Line, Manuscript, Pending};
use super::{
    EditSelected, MoveDown, MoveFirst, MoveLast, MoveLeft, MovePageDown, MovePageUp, MoveRight, MoveUp, OpenSelected,
    SortByColumn, StopEditing,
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
    /// What is listed: the manuscript's lines, or its scenes sorted.
    rows: Vec<Line>,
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
    selected: Option<Slug>,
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
    pub fn new(project: &Project, pending: &Pending, cx: &mut Context<Self>) -> Self {
        let manuscript = Manuscript::of(project, pending);
        let mut this = Self {
            focus: cx.focus_handle(),
            selected: manuscript.scenes.first().map(|scene| scene.id().clone()),
            manuscript,
            rows: Vec::new(),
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
        self.selected.as_ref()
    }

    pub fn project_changed(&mut self, manuscript: Manuscript, cx: &mut Context<Self>) {
        let place = self.selected_row();
        let filtered = self.manuscript.planning.filters != manuscript.planning.filters;
        // The schema may have been reordered or had a field removed.
        // Rebind visible columns and sort keys by their durable IDs.
        let state = (self.manuscript.fields != manuscript.fields).then(|| self.view_state());
        self.manuscript = manuscript;
        if let Some(state) = state {
            self.dropdown = None;
            self.restore_view_state(&state, cx);
        }
        if self.editing.as_ref().is_some_and(|editing| self.manuscript.scene(&editing.scene).is_none()) {
            self.editing = None;
        }
        self.rebuild(place, filtered, cx);
    }

    pub(super) fn rebuild(&mut self, place: Option<usize>, filtered: bool, cx: &mut Context<Self>) {
        self.relist();
        if self.selected_row().is_none() {
            let row = if filtered { 0 } else { place.unwrap_or(0).min(self.rows.len().saturating_sub(1)) };
            let near = self.rows.iter().skip(row).chain(self.rows.iter().take(row).rev());
            let scene = near.clone().find_map(|line| self.scene_on(line));
            self.select(scene, cx);
        } else if filtered || self.selected_row() != place {
            self.scroll_to_selection();
        }
        cx.notify();
    }

    pub fn shows(&self, scene: &Slug) -> bool {
        self.manuscript.position(scene).is_some_and(|ix| self.rows.contains(&Line::Scene(ix)))
    }

    /// Select a scene and bring its row into view.
    pub fn reveal(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        if self.shows(scene) {
            self.select(Some(scene.clone()), cx);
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
        let mut visible = Vec::new();
        if let Some(columns) = state.get("columns").and_then(toml::Value::as_array) {
            visible.extend(columns.iter().filter_map(|key| from_key(key.as_str()?)));
        } else {
            // Earlier versions stored the built-in columns to hide.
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
        let editing = self.editing.as_ref().map(|edit| &edit.scene);
        self.rows = match self.sort {
            None => self.manuscript.visible_lines(editing),
            Some(sort) => {
                let mut order = columns::sorted(&self.manuscript, sort.column, sort.descending);
                order.retain(|ix| self.manuscript.scenes.get(*ix).is_some_and(|s| self.manuscript.visible(s, editing)));
                // Keep the edited row in place until the field is left, even
                // when its sort key changes.
                if let Some(id) = editing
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
            // Headings and scenes aren't as tall, and may have traded places.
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

    fn scene_on(&self, line: &Line) -> Option<Slug> {
        match line {
            Line::Scene(ix) => self.manuscript.scenes.get(*ix).map(|scene| scene.id().clone()),
            Line::Heading(_) | Line::Gap(_) => None,
        }
    }

    fn selected_row(&self) -> Option<usize> {
        let selected = self.manuscript.position(self.selected.as_ref()?)?;
        self.rows.iter().position(|line| *line == Line::Scene(selected))
    }

    fn select(&mut self, scene: Option<Slug>, cx: &mut Context<Self>) {
        if self.selected != scene {
            self.finish(cx);
            self.selected = scene;
            cx.emit(StoryEvent::Selected(self.selected.clone().map(BinderRef::Scene)));
        }
        self.scroll_to_selection();
        cx.notify();
    }

    fn scroll_to_selection(&self) {
        self.reveal_column();
        let Some(row) = self.selected_row() else { return };
        let heading = row.checked_sub(1).is_some_and(|above| matches!(self.rows.get(above), Some(Line::Heading(_))));
        super::show_row(&self.list, row, heading);
    }

    /// Move the selection `by` scenes, past the headings.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let scenes: Vec<Slug> = self.rows.iter().filter_map(|line| self.scene_on(line)).collect();
        let at = self.selected.as_ref().and_then(|id| scenes.iter().position(|scene| scene == id));
        let ix = at.map_or(0, |at| at.saturating_add_signed(by).min(scenes.len().saturating_sub(1)));
        if let Some(scene) = scenes.get(ix) {
            self.select(Some(scene.clone()), cx);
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
        if let Some(scene) = &self.selected {
            cx.emit(StoryEvent::Open(BinderRef::Scene(scene.clone())));
        }
    }

    // ---- Actions ------------------------------------------------------------------------

    fn actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        // As far as it goes.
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
