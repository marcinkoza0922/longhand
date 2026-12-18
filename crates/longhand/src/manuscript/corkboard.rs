//! The corkboard (`docs/design/ui/views/manuscript.md#the-corkboard`): a
//! multi-level card board where collapsed sections appear as index cards and
//! expanded sections show their headings and children underneath. Synopses are
//! edited directly on cards; items can be expanded/collapsed, drilled into,
//! added, dragged, or deleted right on the board.

mod details;
mod dragging;
mod render;
mod section_card;

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::*;
use longhand_core::num::LossyFrom;
use longhand_core::{Project, Slug};

use self::dragging::Dragging;
use super::dropdown::{Dropdown, Host};
use super::{ItemRef, edited};
use super::model::{Gap, Heading, Line, Manuscript, Pending};
use crate::binder::BinderRef;
use crate::story::StoryEvent;

pub const CONTEXT: &str = "Corkboard";

/// The narrowest a card gets: the cards share the width of their row.
const MIN_CARD_W: f32 = 210.;
const COMPACT_W: f32 = 170.;
const GAP: f32 = 12.;
const PADDING: f32 = 16.;
/// How many rows Page Up and Page Down move by.
const PAGE: isize = 3;

/// One card slot in a grid row: either a scene or a collapsed container section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardItem {
    Scene(usize),
    Section(usize),
}

/// A row of the board.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Row {
    SectionHeading(usize),
    Unplaced(Heading),
    Gap(Gap),
    Cards(Vec<CardItem>),
    /// An expanded chapter with no scenes yet, where one can be dropped or added.
    Empty(Slug),
}

/// The synopsis being edited, and on which scene or section.
pub(super) struct Editing {
    pub(super) target: ItemRef,
    pub(super) input: Entity<TextareaState>,
    _subscription: Subscription,
}

pub struct Corkboard {
    focus: FocusHandle,
    dropdown: Option<Dropdown>,
    manuscript: Manuscript,
    selected: Option<ItemRef>,
    /// Container section IDs currently collapsed into section cards.
    collapsed: HashSet<Slug>,
    /// How wide it was last drawn, and how many cards that has in a row.
    width: Rc<Cell<Pixels>>,
    columns: usize,
    compact: bool,
    details: Vec<String>,
    compact_details: Vec<String>,
    legend: bool,
    /// Card items in reading order, for Left/Right stepping.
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
        let initial = manuscript
            .scenes
            .first()
            .map(|scene| ItemRef::Scene(scene.id().clone()))
            .or_else(|| manuscript.sections.first().map(|sec| ItemRef::Section(sec.id.clone())));
        let collapsed = state
            .get("collapsed")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| Slug::new(v.as_str()?).ok())
            .collect();
        let mut this = Self {
            focus: cx.focus_handle(),
            dropdown: None,
            selected: initial,
            manuscript,
            collapsed,
            width: Rc::default(),
            columns: 3,
            compact: state.get("compact").and_then(toml::Value::as_bool).unwrap_or_default(),
            details: details::stored(state, "details"),
            compact_details: details::stored(state, "compact_details"),
            legend: state.get("legend").and_then(toml::Value::as_bool).unwrap_or_default(),
            visible: Vec::new(),
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            editing: None,
            dragging: Dragging::default(),
        };
        this.lay_out();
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

    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        state.insert("compact".into(), self.compact.into());
        for (key, values) in [("details", &self.details), ("compact_details", &self.compact_details)] {
            state.insert(key.into(), toml::Value::Array(values.iter().cloned().map(Into::into).collect()));
        }
        state.insert("legend".into(), self.legend.into());
        if !self.collapsed.is_empty() {
            let mut ids: Vec<String> = self.collapsed.iter().map(ToString::to_string).collect();
            ids.sort();
            state.insert("collapsed".into(), toml::Value::Array(ids.into_iter().map(Into::into).collect()));
        }
        state
    }

    pub fn project_changed(&mut self, manuscript: Manuscript, cx: &mut Context<Self>) {
        let place = self.selected_visible_index();
        let filtered = self.manuscript.planning.filters != manuscript.planning.filters;
        let scope_changed = self.manuscript.scope_id != manuscript.scope_id;
        if self.manuscript.fields != manuscript.fields {
            self.list.remeasure();
        }
        self.manuscript = manuscript;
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
        self.lay_out();
        if self.selected_row().is_none() {
            let next = if reset {
                self.visible.first()
            } else {
                self.visible.get(place.unwrap_or_default()).or_else(|| self.visible.last())
            };
            let item = next.and_then(|c| self.card_ref(*c)).or_else(|| {
                self.rows.iter().find_map(|r| match r {
                    Row::SectionHeading(ix) => self.manuscript.sections.get(*ix).map(|s| ItemRef::Section(s.id.clone())),
                    Row::Unplaced(_) | Row::Gap(_) | Row::Cards(_) | Row::Empty(_) => None,
                })
            });
            self.select(item, cx);
        } else if reset || self.selected_visible_index() != place {
            self.scroll_to_selection();
        }
        cx.notify();
    }

    pub fn shows(&self, scene: &Slug) -> bool {
        self.manuscript.position(scene).is_some_and(|ix| self.visible.contains(&CardItem::Scene(ix)))
    }

    /// Select a scene and bring its card into view, expanding collapsed ancestors if needed.
    pub fn reveal(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        let target = ItemRef::Scene(scene.clone());
        let ancestors = self.manuscript.ancestors_of(&target);
        if ancestors.iter().any(|id| self.collapsed.remove(id)) {
            self.lay_out();
        }
        if self.shows(scene) {
            self.select(Some(target), cx);
        }
    }

    /// Select a section and bring it into view, expanding collapsed ancestors if needed.
    pub fn reveal_section(&mut self, section: &Slug, cx: &mut Context<Self>) {
        let target = ItemRef::Section(section.clone());
        let ancestors = self.manuscript.ancestors_of(&target);
        if ancestors.iter().any(|id| self.collapsed.remove(id)) {
            self.lay_out();
        }
        if self.manuscript.section(section).is_some() {
            self.select(Some(target), cx);
        }
    }

    // ---- Expanding & navigating levels live in section_card.rs ------------------

    // ---- The rows ---------------------------------------------------------------

    /// Put cards (scenes and collapsed sections) into grid rows; expanded
    /// sections render as headings over their children.
    fn lay_out(&mut self) {
        let mut rows: Vec<Row> = Vec::new();
        self.visible.clear();
        let editing_scene = self.editing.as_ref().and_then(|edit| match &edit.target {
            ItemRef::Scene(id) => Some(id),
            ItemRef::Section(_) => None,
        });
        let filtered = self.manuscript.planning.filters.active();
        for line in self.manuscript.visible_lines(editing_scene, &self.collapsed) {
            match line {
                Line::Section(ix) => {
                    let Some(sec) = self.manuscript.sections.get(ix) else { continue };
                    if !filtered && self.collapsed.contains(&sec.id) {
                        self.push_card(&mut rows, CardItem::Section(ix));
                    } else {
                        let empty = sec.holds_scenes && sec.scenes == 0;
                        let id = sec.id.clone();
                        rows.push(Row::SectionHeading(ix));
                        if empty && !filtered {
                            rows.push(Row::Empty(id));
                        }
                    }
                }
                Line::Unplaced(heading) => rows.push(Row::Unplaced(heading)),
                Line::Gap(gap) => rows.push(Row::Gap(gap)),
                Line::Scene(scene) => self.push_card(&mut rows, CardItem::Scene(scene)),
            }
        }
        if rows.len() != self.rows.len() {
            let mut top = self.list.logical_scroll_top();
            top.item_ix = top.item_ix.min(rows.len().saturating_sub(1));
            self.list.reset(rows.len());
            self.list.scroll_to(top);
        } else if rows != self.rows {
            self.list.remeasure();
        }
        self.rows = rows;
    }

    fn push_card(&mut self, rows: &mut Vec<Row>, card: CardItem) {
        self.visible.push(card);
        if let Some(Row::Cards(cards)) = rows.last_mut()
            && cards.len() < self.columns
        {
            cards.push(card);
        } else {
            rows.push(Row::Cards(vec![card]));
        }
    }

    /// The board was drawn this wide.
    pub(super) fn set_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let room = width.as_f32() - 2. * PADDING + GAP;
        let min_width = if self.compact { COMPACT_W } else { MIN_CARD_W };
        let columns = usize::lossy_from((room / (min_width + GAP)).floor()).max(1);
        if columns != self.columns {
            self.columns = columns;
            self.lay_out();
            self.scroll_to_selection();
            cx.notify();
        }
    }

    // ---- The selection ------------------------------------------------------------

    fn card_ref(&self, card: CardItem) -> Option<ItemRef> {
        match card {
            CardItem::Scene(ix) => self.manuscript.scenes.get(ix).map(|s| ItemRef::Scene(s.id().clone())),
            CardItem::Section(ix) => self.manuscript.sections.get(ix).map(|s| ItemRef::Section(s.id.clone())),
        }
    }

    fn selected_card(&self) -> Option<CardItem> {
        match self.selected.as_ref()? {
            ItemRef::Scene(id) => self.manuscript.position(id).map(CardItem::Scene),
            ItemRef::Section(id) => self.manuscript.section_position(id).map(CardItem::Section),
        }
    }

    pub(super) fn selected_visible_index(&self) -> Option<usize> {
        let card = self.selected_card()?;
        self.visible.iter().position(|c| *c == card)
    }

    /// The row and the column of the selected card, if it is rendered as a card.
    fn selected_place(&self) -> Option<(usize, usize)> {
        let selected = self.selected_card()?;
        self.rows.iter().enumerate().find_map(|(row, item)| match item {
            Row::Cards(cards) => Some((row, cards.iter().position(|card| *card == selected)?)),
            Row::SectionHeading(_) | Row::Unplaced(_) | Row::Gap(_) | Row::Empty(_) => None,
        })
    }

    /// The list row containing the selected card or expanded section heading.
    fn selected_row(&self) -> Option<usize> {
        if let Some((row, _)) = self.selected_place() {
            return Some(row);
        }
        if let Some(ItemRef::Section(id)) = &self.selected
            && let Some(ix) = self.manuscript.section_position(id)
        {
            return self.rows.iter().position(|r| *r == Row::SectionHeading(ix));
        }
        None
    }

    pub(super) fn select(&mut self, item: Option<ItemRef>, cx: &mut Context<Self>) {
        if self.selected != item {
            self.editing = None;
            self.selected = item;
            cx.emit(StoryEvent::Selected(self.selected.as_ref().map(ItemRef::to_binder)));
        }
        self.scroll_to_selection();
        cx.notify();
    }

    pub(super) fn scroll_to_selection(&self) {
        let Some(row) = self.selected_row() else { return };
        let heading = row
            .checked_sub(1)
            .is_some_and(|above| matches!(self.rows.get(above), Some(Row::SectionHeading(_) | Row::Unplaced(_))));
        super::show_row(&self.list, row, heading);
    }

    /// Left and Right: the card before or after, in reading order.
    pub(super) fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let at = self.selected_visible_index();
        let last = self.visible.len().saturating_sub(1);
        let ix = at.map_or(0, |ix| ix.saturating_add_signed(by).min(last));
        if let Some(card) = self.visible.get(ix).copied()
            && let Some(item) = self.card_ref(card)
        {
            self.select(Some(item), cx);
        }
    }

    /// Up and Down: the card in the same column, `by` rows of cards away.
    pub(super) fn step_row(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some((row, column)) = self.selected_place() else { return self.step(0, cx) };
        let cards = |row: &Row| if let Row::Cards(cards) = row { Some(cards.clone()) } else { None };
        let away = by.unsigned_abs();
        let reached: Vec<Vec<CardItem>> = if by < 0 {
            self.rows.iter().take(row).rev().filter_map(cards).take(away).collect()
        } else {
            self.rows.iter().skip(row + 1).filter_map(cards).take(away).collect()
        };
        let Some(cards) = reached.last() else { return };
        if let Some(card) = cards.get(column).or(cards.last()).copied()
            && let Some(item) = self.card_ref(card)
        {
            self.select(Some(item), cx);
        }
    }

    // ---- Opening and editing --------------------------------------------------------

    pub(super) fn open(&self, cx: &mut Context<Self>) {
        match &self.selected {
            Some(ItemRef::Scene(scene)) => cx.emit(StoryEvent::Open(BinderRef::Scene(scene.clone()))),
            Some(ItemRef::Section(section)) => cx.emit(StoryEvent::ScopeSection(Some(section.clone()))),
            None => {}
        }
    }

    /// Edit the selected card's (scene or section) synopsis in place.
    pub fn edit_synopsis(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (target, synopsis) = match &self.selected {
            Some(ItemRef::Scene(id)) => {
                let Some(scene) = self.manuscript.scene(id) else { return };
                (ItemRef::Scene(id.clone()), scene.meta.synopsis.clone())
            }
            Some(ItemRef::Section(id)) => {
                let Some(sec) = self.manuscript.section(id) else { return };
                (ItemRef::Section(id.clone()), sec.synopsis.clone())
            }
            None => return,
        };
        let input = cx.new(|cx| TextareaState::new(window, cx).placeholder("What happens").default_value(synopsis));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| match event {
            InputEvent::Change => this.synopsis_typed(cx),
            InputEvent::Blur => this.finish(cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            let end = input.value().len();
            input.set_selected_range(end..end, cx);
        });
        self.editing = Some(Editing { target, input, _subscription: subscription });
        cx.notify();
    }

    pub(super) fn finish(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            self.rebuild(self.selected_visible_index(), false, cx);
        }
    }

    fn synopsis_typed(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else { return };
        let synopsis = editing.input.read(cx).value().trim().to_owned();
        match &editing.target {
            ItemRef::Scene(id) => {
                let Some(scene) = self.manuscript.scenes.iter_mut().find(|scene| scene.id() == id) else { return };
                if let Some(event) = edited(&scene.meta, |meta| meta.synopsis.clone_from(&synopsis)) {
                    scene.meta.synopsis = synopsis;
                    cx.emit(event);
                }
            }
            ItemRef::Section(id) => {
                let id = id.clone();
                let Some(sec) = self.manuscript.sections.iter_mut().find(|sec| sec.id == id) else { return };
                if sec.synopsis != synopsis {
                    sec.synopsis.clone_from(&synopsis);
                    cx.emit(StoryEvent::SectionSynopsis { section: id, synopsis });
                }
            }
        }
    }

}

impl Focusable for Corkboard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
