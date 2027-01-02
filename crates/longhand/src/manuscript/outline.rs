//! The outline (`docs/design/ui/views/manuscript.md#the-outline`) for
//! reading or editing the expanded manuscript tree.

mod columns;

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = manuscript_view, no_register, no_json)]
pub(super) struct ShowTable;
mod editing;
mod dragging;
mod layout;
mod reading;
mod render;
mod tree;
pub(crate) use tree::Expansion;
mod section_row;
mod state;

use std::collections::BTreeMap;

use gpui_kit::*;
use longhand_core::{Project, Slug};

pub use self::columns::Column;
use self::editing::Editing;
use super::dropdown::{Dropdown, Host, Kind};
use super::overview::{Choice, Controls, Overview, PlanningView};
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
    arrival: crate::arrival::Arrival<ItemRef>,
    metadata_cue: crate::metadata_feedback::Cue,
    pub(super) overview: Overview,
    table: bool,
    longest: usize,
    focus: FocusHandle,
    first_filter: FocusHandle,
    manuscript: Manuscript,
    /// Visible rows, with each folder followed by its expanded children.
    rows: Vec<Line>,
    expansion: Expansion,
    unplaced: bool,
    sort: Option<Sort>,
    /// Includes hidden columns, so showing one restores its position.
    order: Vec<Column>,
    hidden: Vec<Column>,
    dropdown: Option<Dropdown>,
    horizontal: ScrollHandle,
    pub(crate) reflow: crate::page::reflow::Reflow,
    viewport: Pixels,
    widths: BTreeMap<String, u16>,
    resize_start: Pixels,
    wrapped: Vec<String>,
    legend: bool,
    selected: Option<ItemRef>,
    column: Column,
    list: ListState,
    editing: Option<Editing>,
    edit_error: Option<SharedString>,
    insertion: Option<dragging::Insertion>,
    insertion_motion: crate::reorder_motion::InsertionMotion<ItemRef>,
}

impl EventEmitter<StoryEvent> for OutlineView {}

impl Host for OutlineView {
    fn dropdown(&mut self) -> &mut Option<Dropdown> {
        &mut self.dropdown
    }
}

impl OutlineView {
    pub(crate) fn new(project: &Project, pending: &Pending, scope: Option<&Slug>, expansion: Expansion, cx: &mut Context<Self>) -> Self {
        let manuscript = Manuscript::in_section(project, pending, scope);
        let mut this = Self {
            arrival: Default::default(),
            metadata_cue: Default::default(),
            overview: Overview::default(),
            table: false,
            longest: 0,
            focus: cx.focus_handle(),
            first_filter: cx.focus_handle(),
            selected: None,
            manuscript,
            rows: Vec::new(),
            expansion,
            unplaced: false,
            sort: None,
            order: Column::ALL.into(),
            hidden: Column::ALL.into_iter().filter(|c| !Column::COMPACT.contains(c)).collect(),
            dropdown: None,
            horizontal: ScrollHandle::new(),
            reflow: Default::default(),
            viewport: px(0.),
            widths: BTreeMap::new(),
            resize_start: px(0.),
            wrapped: Vec::new(),
            legend: false,
            column: Column::Title,
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            editing: None,
            edit_error: None,
            insertion: None,
            insertion_motion: Default::default(),
        };
        this.relist();
        this.ensure_selection();
        this
    }

    pub(super) fn selection(&self) -> Option<ItemRef> {
        self.selected.clone()
    }

    pub fn selected(&self) -> Option<&Slug> {
        match &self.selected {
            Some(ItemRef::Document(id)) => Some(id),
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
        self.expansion.prune(&manuscript);
        self.unplaced &= !scope_changed && manuscript.has_unplaced();
        self.manuscript = manuscript;
        if self.editing.as_ref().is_some_and(|editing| !self.item_exists(&editing.target)) {
            self.editing = None;
        }
        self.rebuild(place, filtered || scope_changed, cx);
    }

    fn item_exists(&self, item: &ItemRef) -> bool {
        match item {
            ItemRef::Document(id) => self.manuscript.document(id).is_some(),
            ItemRef::Section(id) => self.manuscript.section(id).is_some(),
        }
    }

    pub(super) fn rebuild(&mut self, place: Option<usize>, reset: bool, cx: &mut Context<Self>) {
        self.arrival.clear();
        self.metadata_cue.clear();
        self.insertion = None;
        self.insertion_motion.clear();
        self.relist();
        if self.selected_row().is_none() {
            let row = if reset { 0 } else { place.unwrap_or(0).min(self.rows.len().saturating_sub(1)) };
            let mut near = self.rows.iter().skip(row).chain(self.rows.iter().take(row).rev());
            let ancestor = self.selected.as_ref().filter(|_| !self.manuscript.planning.filters.active()).and_then(|item| {
                self.manuscript.ancestors_of(item).into_iter()
                    .map(ItemRef::Section)
                    .find(|parent| self.rows.iter().any(|line| self.item_on(line).as_ref() == Some(parent)))
            });
            let picked = ancestor.or_else(|| {
                near.find_map(|line| {
                    if let Line::Section(ix) = line
                        && let Some(folder) = self.manuscript.sections.get(*ix)
                        && !self.manuscript.planning.filters.matches_folder(folder)
                    {
                        return None;
                    }
                    self.item_on(line)
                })
            });
            self.select(picked, cx);
        } else if reset || self.selected_row() != place {
            self.scroll_to_selection();
        }
        cx.notify();
    }

    pub(super) fn can_reflect_peer_metadata(&self) -> bool {
        self.editing.is_none() && self.sort.is_none() && !self.manuscript.planning.filters.active()
    }

    pub(super) fn cue_metadata(&mut self, mut changes: crate::metadata_feedback::Changes, cx: &mut Context<Self>) {
        if self.table {
            changes.restrict(|id, _| self.shows(id));
            self.metadata_cue.reflect(changes, |view| &mut view.metadata_cue, cx);
        }
    }

    pub fn shows(&self, scene: &Slug) -> bool {
        self.manuscript.position(scene).is_some_and(|ix| self.rows.contains(&Line::Document(ix)))
    }

    pub fn reveal(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        self.reveal_item(ItemRef::Document(scene.clone()), cx);
    }

    pub fn reveal_section(&mut self, section: &Slug, cx: &mut Context<Self>) {
        self.reveal_item(ItemRef::Section(section.clone()), cx);
    }

    fn go_to_parent(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.manuscript.parent_crumb() {
            cx.emit(StoryEvent::ScopeSection(parent.section.clone()));
        }
    }

    // ---- The rows -------------------------------------------------------------------

    fn relist(&mut self) {
        self.rows = self.visible_rows();
        self.longest = self
            .rows
            .iter()
            .filter_map(|line| match line {
                Line::Document(i) => self.manuscript.scenes.get(*i).map(|s| s.words),
                Line::Section(i) => self.manuscript.sections.get(*i).map(|s| s.draft_words),
                Line::Unplaced(_) | Line::Gap(_) => None,
            })
            .max()
            .unwrap_or_default();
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

    pub fn restore_order(&mut self, cx: &mut Context<Self>) {
        if self.sort.is_some() {
            self.set_sort(None, cx);
        }
    }

    fn set_sort(&mut self, sort: Option<Sort>, cx: &mut Context<Self>) {
        self.finish(cx);
        self.sort = sort;
        self.rebuild(None, true, cx);
        self.scroll_to_selection();
        cx.emit(StoryEvent::StateChanged);
        cx.notify();
    }

    // ---- The selection ----------------------------------------------------------------

    fn item_on(&self, line: &Line) -> Option<ItemRef> {
        self.manuscript.line_item(line)
    }

    fn selected_row(&self) -> Option<usize> {
        match self.selected.as_ref()? {
            ItemRef::Document(id) => {
                let ix = self.manuscript.position(id)?;
                self.rows.iter().position(|line| *line == Line::Document(ix))
            }
            ItemRef::Section(id) => {
                let ix = self.manuscript.section_position(id)?;
                self.rows.iter().position(|line| *line == Line::Section(ix))
            }
        }
    }

    fn select(&mut self, item: Option<ItemRef>, cx: &mut Context<Self>) {
        if self.selected != item {
            self.arrival.clear();
            self.finish(cx);
            self.selected = item;
            cx.emit(StoryEvent::Selected(self.selected.as_ref().map(ItemRef::to_binder)));
        }
        self.scroll_to_selection();
        cx.notify();
    }

    pub(super) fn flash_selected(&mut self, item: &ItemRef, cx: &mut Context<Self>) {
        if self.selected.as_ref() == Some(item) && self.selected_row().is_some() {
            self.arrival.flash(item.clone(), |view| &mut view.arrival, cx);
        }
    }

    fn scroll_to_selection(&self) {
        self.reveal_column();
        let Some(row) = self.selected_row() else {
            return;
        };
        let heading = row
            .checked_sub(1)
            .is_some_and(|above| matches!(self.rows.get(above), Some(Line::Section(_) | Line::Unplaced(_))));
        super::show_row(&self.list, row, heading);
    }

    /// Move the selection `by` rows across all visible folders and documents.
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
        let columns: Vec<_> = if self.table { self.columns().collect() } else { vec![Column::Title, Column::Synopsis] };
        let at = columns.iter().position(|column| *column == self.column).unwrap_or(0);
        let at = if right { at + 1 } else { at.saturating_sub(1) };
        if let Some(column) = columns.get(at) {
            self.column = *column;
            self.reveal_column();
            cx.notify();
        }
    }

    fn open(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        match &self.selected {
            Some(ItemRef::Document(scene)) => cx.emit(StoryEvent::Open(BinderRef::Document(scene.clone()))),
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
            .on_action(cx.listener(|this, _: &SortByColumn, _, cx| {
                this.enter_table(cx);
                this.sort_by(this.column, cx);
            }))
            .on_action(cx.listener(|this, _: &GoToParent, _, cx| this.go_to_parent(cx)))
            .on_action(cx.listener(|this, _: &super::ToggleSectionCollapse, _, cx| {
                if let Some(ItemRef::Section(id)) = this.selected.clone() {
                    this.toggle_collapsed(&id, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &super::ShowInFolder, _, cx| {
                if this.can_show_selected() && let Some(item) = this.selected.clone() {
                    this.finish(cx);
                    if this.sort.is_some() {
                        this.set_sort(None, cx);
                    }
                    cx.emit(StoryEvent::ShowInFolder(item));
                }
            }))
            .on_action(cx.listener(|this, _: &ExpandAll, _, cx| this.expand_all(cx)))
            .on_action(cx.listener(|this, _: &ShowTable, _, cx| this.show_table(cx)))
            .on_action(cx.listener(|this, _: &CollapseAll, _, cx| this.collapse_all(cx)))
            .on_action(cx.listener(|this, _: &super::FilterScenes, window, cx| this.first_filter.focus(window, cx)))
            .on_action(cx.listener(|this, _: &super::ToggleUnplaced, _, cx| this.toggle_unplaced(cx)))
            .on_action(
                cx.listener(|_, _: &super::ClearFilters, _, cx| cx.emit(StoryEvent::FilterDocuments(Filters::default()))),
            )
            .on_action(cx.listener(|this, _: &super::ChooseContent, window, cx| this.show(Kind::Content, window, cx)))
            .on_action(cx.listener(|this, _: &super::ChooseColumns, window, cx| {
                this.enter_table(cx);
                this.show(Kind::Columns, window, cx);
            }))
            .on_action(cx.listener(|this, _: &super::ColumnOptions, window, cx| {
                this.enter_table(cx);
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
