//! The corkboard (`docs/design/ui/views/manuscript.md#the-corkboard`): a
//! board of immediate binder children, inline title
//! and synopsis editing, clickable metadata chips, multi-select, right-click
//! menus, grouped lanes, and horizontal folder/Kanban columns.

mod card_parts;
mod columns;
mod dragging;
pub(crate) mod reorder;
mod editing;
mod menus;
mod navigation;
mod options;
mod render;
mod scene_card;
mod section_card;
mod section_heading;
mod scope;

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::num::LossyFrom;
use longhand_core::{Project, Slug};

use self::dragging::{Dragging, LaneTarget};
use self::editing::Editing;
use self::options::{CardSize, ColorBy, GroupBy, LayoutMode};
use super::ItemRef;
use super::dropdown::{Dropdown, Host};
use super::model::{Gap, Line, Manuscript, Pending};
use super::overview::{Choice, Overview, PlanningView};
use crate::binder::BinderRef;
use crate::story::StoryEvent;

pub const CONTEXT: &str = "Corkboard";

const GAP: f32 = 12.;
const PADDING: f32 = 16.;
/// How many rows Page Up and Page Down move by.
const PAGE: isize = 3;
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CardItem {
    Document(usize),
    Section(usize),
}

/// A row of the grid board.
#[derive(Debug, Clone, PartialEq)]
enum Row {
    LaneHeading {
        title: String,
        count: usize,
        words: usize,
        accent: Option<Hsla>,
        target: Option<LaneTarget>,
    },
    Gap(Gap),
    Cards(Vec<CardItem>),
}

pub struct Corkboard {
    arrival: crate::arrival::Arrival<ItemRef>,
    metadata_cue: crate::metadata_feedback::Cue,
    focus: FocusHandle,
    first_filter: FocusHandle,
    dropdown: Option<Dropdown>,
    manuscript: Manuscript,
    unplaced: bool,
    selected: Option<ItemRef>,
    /// Multi-selected document IDs (empty or 1 item during single selection).
    selected_documents: HashSet<Slug>,
    pub(super) returning: Option<ItemRef>,
    pub(super) overview: Overview,
    show_metadata: bool,
    /// How wide it was last drawn, and how many cards that has in a row.
    pub(crate) reflow: crate::page::reflow::Reflow,
    width: Rc<Cell<Pixels>>,
    columns: usize,
    size: CardSize,
    color_by: ColorBy,
    group_by: GroupBy,
    layout: LayoutMode,
    show_opening: bool,
    show_numbers: bool,
    legend: bool,
    /// Navigable card items in reading order.
    visible: Vec<CardItem>,
    rows: Vec<Row>,
    list: ListState,
    editing: Option<Editing>,
    dragging: Dragging,
}

impl EventEmitter<StoryEvent> for Corkboard {}

impl Host for Corkboard {
    fn dropdown(&mut self) -> &mut Option<Dropdown> {
        &mut self.dropdown
    }
}

impl Corkboard {
    pub fn new(
        project: &Project,
        pending: &Pending,
        scope: Option<&Slug>,
        state: &toml::Table,
        cx: &mut Context<Self>,
    ) -> Self {
        let manuscript = Manuscript::in_section(project, pending, scope);
        let mut this = Self {
            arrival: Default::default(),
            metadata_cue: Default::default(),
            focus: cx.focus_handle(),
            first_filter: cx.focus_handle(),
            dropdown: None,
            selected: None,
            selected_documents: HashSet::new(),
            manuscript,
            unplaced: false,
            returning: None,
            overview: Overview::load(state),
            show_metadata: state.get("metadata").and_then(toml::Value::as_bool).unwrap_or(false),
            reflow: Default::default(),
            width: Rc::default(),
            columns: 3,
            size: CardSize::from_state(state),
            color_by: ColorBy::from_state(state),
            group_by: GroupBy::from_state(state),
            layout: LayoutMode::from_state(state),
            show_opening: state.get("show_opening").and_then(toml::Value::as_bool).unwrap_or(true),
            show_numbers: state.get("show_numbers").and_then(toml::Value::as_bool).unwrap_or(true),
            legend: state.get("legend").and_then(toml::Value::as_bool).unwrap_or_default(),
            visible: Vec::new(),
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            editing: None,
            dragging: Dragging::default(),
        };
        this.lay_out(cx);
        this.selected = this.first_visible_item();
        this
    }

    pub(super) fn follow(&mut self, overview: Overview, cx: &mut Context<Self>) {
        self.overview = overview;
        self.list.remeasure();
        self.rebuild(None, true, cx);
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

    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        state.insert("compact".into(), self.size.is_compact().into());
        state.insert("size".into(), self.size.key().into());
        state.insert("color_by".into(), self.color_by.key().into());
        state.insert("group_by".into(), self.group_by.key().into());
        state.insert("layout".into(), self.layout.key().into());
        state.insert("show_opening".into(), self.show_opening.into());
        state.insert("show_numbers".into(), self.show_numbers.into());
        state.insert("legend".into(), self.legend.into());
        self.overview.save(&mut state);
        state.insert("metadata".into(), self.show_metadata.into());
        state
    }

    pub fn project_changed(&mut self, manuscript: Manuscript, cx: &mut Context<Self>) {
        let place = self.selected_visible_index();
        let filtered = self.manuscript.planning.filters != manuscript.planning.filters;
        let scope_changed = self.manuscript.scope_id != manuscript.scope_id;
        if scope_changed {
            self.reset_selection();
        }
        self.unplaced &= !scope_changed && manuscript.has_unplaced();
        self.manuscript = manuscript;
        self.selected_documents.retain(|id| self.manuscript.document(id).is_some());
        if self.editing.as_ref().is_some_and(|editing| !self.item_exists(&editing.target)) {
            self.editing = None;
        }
        self.list.remeasure();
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
        self.dragging.drop = None;
        self.dragging.motion.clear();
        self.lay_out(cx);
        if self.selected_row().is_none() {
            let next = if reset {
                self.visible.first()
            } else {
                self.visible.get(place.unwrap_or_default()).or_else(|| self.visible.last())
            };
            let item = self.selected.as_ref().filter(|_| !self.manuscript.planning.filters.active())
                .and_then(|item| self.visible_ancestor_of(item))
                .or_else(|| next.and_then(|card| self.card_ref(card)))
                .or_else(|| self.first_visible_item());
            self.select(item, cx);
        } else if reset || self.selected_visible_index() != place {
            self.scroll_to_selection();
        }
        cx.notify();
    }

    pub(super) fn can_reflect_peer_metadata(&self) -> bool {
        self.editing.is_none() && self.group_by == GroupBy::Structure && !self.manuscript.planning.filters.active()
    }

    pub(super) fn cue_metadata(&mut self, mut changes: crate::metadata_feedback::Changes, cx: &mut Context<Self>) {
        if self.show_metadata {
            changes.restrict(|id, _| self.manuscript.position(id).is_some_and(|index| {
                self.visible.iter().filter(|item| **item == CardItem::Document(index)).take(2).count() == 1
            }));
            self.metadata_cue.reflect(changes, |view| &mut view.metadata_cue, cx);
        }
    }

    pub fn shows(&self, scene: &Slug) -> bool {
        self.manuscript.position(scene).is_some_and(|ix| self.visible.contains(&CardItem::Document(ix)))
    }

    // ---- Layout -----------------------------------------------------------------

    pub(super) fn lay_out(&mut self, cx: &App) {
        self.dragging.neighbors = None;
        let mut rows: Vec<Row> = Vec::new();
        self.visible.clear();
        if self.group_by != GroupBy::Structure || self.layout == LayoutMode::Columns {
            for lane in self.build_lanes(cx) {
                rows.push(Row::LaneHeading {
                    title: lane.title,
                    count: lane.scenes.len() + lane.folders.len(),
                    words: lane.words,
                    accent: lane.accent,
                    target: lane.target,
                });
                for folder in lane.folders {
                    self.push_card(&mut rows, CardItem::Section(folder));
                }
                for scene_ix in lane.scenes {
                    self.push_card(&mut rows, CardItem::Document(scene_ix));
                }
            }
            self.sync_list(rows);
            return;
        }

        let editing = self.editing.as_ref().map(|edit| &edit.target);
        let lines = if self.unplaced {
            self.manuscript.unplaced_lines(editing)
        } else if self.manuscript.planning.filters.active() {
            self.manuscript.filtered_cards(editing)
        } else {
            self.manuscript.contents.clone()
        };
        for line in lines {
            match line {
                Line::Section(ix) => self.push_card(&mut rows, CardItem::Section(ix)),
                Line::Unplaced(_) => {}
                Line::Gap(gap) => rows.push(Row::Gap(gap)),
                Line::Document(scene) => self.push_card(&mut rows, CardItem::Document(scene)),
            }
        }
        self.sync_list(rows);
    }

    fn sync_list(&mut self, rows: Vec<Row>) {
        if rows == self.rows {
            return;
        }
        let old_count = self.rows.len();
        if old_count == 0 || self.list.item_count() != old_count {
            self.list.reset(rows.len());
            self.rows = rows;
            return;
        }

        let old_top = self.list.logical_scroll_top();
        let prefix = self.rows.iter().zip(&rows).take_while(|(a, b)| a == b).count();
        let max_suffix = (old_count - prefix).min(rows.len() - prefix);
        let suffix = self
            .rows
            .iter()
            .skip(prefix)
            .rev()
            .zip(rows.iter().skip(prefix).rev())
            .take(max_suffix)
            .take_while(|(a, b)| a == b)
            .count();
        let old_end = old_count - suffix;
        let new_count = rows.len() - prefix - suffix;

        // Preserve the viewport anchor when cards wrap into different rows.
        let relocated = (prefix..old_end)
            .contains(&old_top.item_ix)
            .then(|| self.relocate_scroll_top(old_top, &rows))
            .flatten();

        self.list.splice(prefix..old_end, new_count);
        if let Some(target) = relocated {
            self.list.scroll_to(target);
        }
        self.rows = rows;
    }

    fn push_card(&mut self, rows: &mut Vec<Row>, card: CardItem) {
        self.visible.push(card.clone());
        if let Some(Row::Cards(cards)) = rows.last_mut()
            && (self.layout == LayoutMode::Columns || cards.len() < self.columns)
        {
            cards.push(card);
        } else {
            rows.push(Row::Cards(vec![card]));
        }
    }

    /// Recompute columns from pane width and active card size.
    pub(super) fn set_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
        self.list.remeasure();
        let room = width.as_f32() - 2. * PADDING + GAP;
        let min_width = self.size.min_width();
        let columns = usize::lossy_from((room / (min_width + GAP)).floor()).max(1);
        if columns != self.columns {
            self.columns = columns;
            self.lay_out(cx);
            self.scroll_to_selection();
            cx.notify();
        }
    }

    fn set_card_size(&mut self, size: CardSize, cx: &mut Context<Self>) {
        if self.size != size {
            self.size = size;
            self.set_width(self.width.get(), cx);
            self.list.remeasure();
            self.scroll_to_selection();
            cx.emit(StoryEvent::StateChanged);
            cx.notify();
        }
    }
}

impl Focusable for Corkboard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PlanningView for Corkboard {
    fn follow_link(&mut self, from: Slug, to: Slug, cx: &mut Context<Self>) {
        if self.shows(&to) && self.overview.visit(&self.manuscript, from, &to) {
            self.list.remeasure();
            self.reveal(&to, cx);
        } else {
            cx.emit(StoryEvent::Open(BinderRef::Document(to)));
        }
    }
    fn choose(&mut self, choice: Choice, cx: &mut Context<Self>) {
        self.finish(cx);
        match choice {
            Choice::Text(field) => {
                self.overview.choose_text(field);
                self.list.remeasure();
                self.scroll_to_selection();
                cx.emit(StoryEvent::StateChanged);
                cx.notify();
            }
            Choice::Table => {}
        }
    }
}
