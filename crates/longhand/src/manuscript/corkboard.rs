//! The corkboard (`docs/design/ui/views/manuscript.md#the-corkboard`): a
//! multi-level card board with scene and collapsed-section cards, inline title
//! and synopsis editing, clickable metadata chips, multi-select, right-click
//! menus, grouped lanes, and horizontal chapter/Kanban columns.

mod bubble;
mod card_parts;
mod columns;
mod details;
mod dragging;
mod editing;
mod folded_hint;
mod menus;
mod navigation;
mod options;
mod render;
mod scene_card;
mod section_card;
mod section_heading;

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::num::LossyFrom;
use longhand_core::{Project, Slug};

use self::bubble::BubbleFrame;
use self::dragging::{Dragging, LaneTarget};
use self::editing::Editing;
use self::options::{CardSize, ColorBy, GroupBy, LayoutMode};
use super::ItemRef;
use super::dropdown::{Dropdown, Host};
use super::model::{Gap, Heading, Line, Manuscript, Pending};
use crate::binder::BinderRef;
use crate::story::StoryEvent;

pub const CONTEXT: &str = "Corkboard";

const GAP: f32 = 12.;
const PADDING: f32 = 16.;
/// How many rows Page Up and Page Down move by.
const PAGE: isize = 3;

/// One card slot in a grid row: a scene, a collapsed section, or a ghost "+ New scene" card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CardItem {
    Scene(usize),
    Section(usize),
    GhostAdd { section: Slug, at: usize },
}

/// A row of the grid board.
#[derive(Debug, Clone, PartialEq)]
enum Row {
    SectionHeading { ix: usize, folded: bool, frame: BubbleFrame },
    LaneHeading {
        title: String,
        count: usize,
        words: usize,
        accent: Option<Hsla>,
        target: Option<LaneTarget>,
    },
    Unplaced(Heading),
    Gap(Gap, BubbleFrame),
    Cards(Vec<CardItem>, BubbleFrame),
    /// An expanded chapter with no scenes yet, where one can be dropped or added.
    Empty(Slug, BubbleFrame),
}

impl Row {
    pub(super) fn frame_mut(&mut self) -> Option<&mut BubbleFrame> {
        match self {
            Self::SectionHeading { frame, .. }
            | Self::Gap(_, frame)
            | Self::Cards(_, frame)
            | Self::Empty(_, frame) => Some(frame),
            Self::LaneHeading { .. } | Self::Unplaced(_) => None,
        }
    }
}

pub struct Corkboard {
    focus: FocusHandle,
    dropdown: Option<Dropdown>,
    manuscript: Manuscript,
    selected: Option<ItemRef>,
    /// Multi-selected scene IDs (empty or 1 item during single selection).
    selected_scenes: HashSet<Slug>,
    /// Container section IDs whose headings are folded in place.
    collapsed: HashSet<Slug>,
    /// Which structural level cards represent (`None` = leaf scenes; `Some(level)` = container cards).
    card_level: Option<Slug>,
    /// How wide it was last drawn, and how many cards that has in a row.
    width: Rc<Cell<Pixels>>,
    columns: usize,
    size: CardSize,
    color_by: ColorBy,
    group_by: GroupBy,
    layout: LayoutMode,
    show_opening: bool,
    show_numbers: bool,
    details: Vec<String>,
    compact_details: Vec<String>,
    legend: bool,
    /// Navigable card items in reading order (excludes ghost add cards).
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
        let card_level = state.get("card_level").and_then(toml::Value::as_str).and_then(|s| Slug::new(s).ok());
        let mut this = Self {
            focus: cx.focus_handle(),
            dropdown: None,
            selected: initial,
            selected_scenes: HashSet::new(),
            manuscript,
            collapsed,
            card_level,
            width: Rc::default(),
            columns: 3,
            size: CardSize::from_state(state),
            color_by: ColorBy::from_state(state),
            group_by: GroupBy::from_state(state),
            layout: LayoutMode::from_state(state),
            show_opening: state.get("show_opening").and_then(toml::Value::as_bool).unwrap_or(true),
            show_numbers: state.get("show_numbers").and_then(toml::Value::as_bool).unwrap_or(true),
            details: details::stored(state, "details"),
            compact_details: details::stored(state, "compact_details"),
            legend: state.get("legend").and_then(toml::Value::as_bool).unwrap_or_default(),
            visible: Vec::new(),
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            editing: None,
            dragging: Dragging::default(),
        };
        this.lay_out(cx);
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
        state.insert("compact".into(), self.size.is_compact().into());
        state.insert("size".into(), self.size.key().into());
        state.insert("color_by".into(), self.color_by.key().into());
        state.insert("group_by".into(), self.group_by.key().into());
        state.insert("layout".into(), self.layout.key().into());
        state.insert("show_opening".into(), self.show_opening.into());
        state.insert("show_numbers".into(), self.show_numbers.into());
        for (key, values) in [("details", &self.details), ("compact_details", &self.compact_details)] {
            state.insert(key.into(), toml::Value::Array(values.iter().cloned().map(Into::into).collect()));
        }
        state.insert("legend".into(), self.legend.into());
        if let Some(level) = &self.card_level {
            state.insert("card_level".into(), level.as_str().into());
        }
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
        self.manuscript = manuscript;
        self.selected_scenes.retain(|id| self.manuscript.scene(id).is_some());
        if self.editing.as_ref().is_some_and(|editing| !self.item_exists(&editing.target)) {
            self.editing = None;
        }
        self.list.remeasure();
        self.rebuild(place, filtered || scope_changed, cx);
    }

    fn item_exists(&self, item: &ItemRef) -> bool {
        match item {
            ItemRef::Scene(id) => self.manuscript.scene(id).is_some(),
            ItemRef::Section(id) => self.manuscript.section(id).is_some(),
        }
    }

    pub(super) fn rebuild(&mut self, place: Option<usize>, reset: bool, cx: &mut Context<Self>) {
        self.lay_out(cx);
        if self.selected_row().is_none() {
            let next = if reset {
                self.visible.first()
            } else {
                self.visible.get(place.unwrap_or_default()).or_else(|| self.visible.last())
            };
            let item = next.and_then(|c| self.card_ref(c)).or_else(|| {
                self.rows.iter().find_map(|r| match r {
                    Row::SectionHeading { ix, .. } => {
                        self.manuscript.sections.get(*ix).map(|s| ItemRef::Section(s.id.clone()))
                    }
                    Row::LaneHeading { .. } | Row::Unplaced(_) | Row::Gap(..) | Row::Cards(..) | Row::Empty(..) => None,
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

    /// Select a scene and bring its card into view, switching to the scene card
    /// level and unfolding collapsed ancestors if needed.
    pub fn reveal(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        let target = ItemRef::Scene(scene.clone());
        let mut relayout = false;
        if self.card_level.is_some() {
            self.card_level = None;
            relayout = true;
        }
        let ancestors = self.manuscript.ancestors_of(&target);
        if ancestors.iter().any(|id| self.collapsed.remove(id)) {
            relayout = true;
        }
        if relayout {
            self.lay_out(cx);
        }
        if self.shows(scene) {
            self.select(Some(target), cx);
        }
    }

    /// Select a section and bring it into view, unfolding collapsed ancestors if needed.
    pub fn reveal_section(&mut self, section: &Slug, cx: &mut Context<Self>) {
        let target = ItemRef::Section(section.clone());
        let ancestors = self.manuscript.ancestors_of(&target);
        if ancestors.iter().any(|id| self.collapsed.remove(id)) {
            self.lay_out(cx);
        }
        if self.manuscript.section(section).is_some() {
            self.select(Some(target), cx);
        }
    }

    // ---- Layout -----------------------------------------------------------------

    pub(super) fn lay_out(&mut self, cx: &App) {
        let mut rows: Vec<Row> = Vec::new();
        self.visible.clear();
        if self.group_by != GroupBy::Structure {
            for lane in self.build_lanes(cx) {
                rows.push(Row::LaneHeading {
                    title: lane.title,
                    count: lane.scenes.len(),
                    words: lane.words,
                    accent: lane.accent,
                    target: lane.target,
                });
                for scene_ix in lane.scenes {
                    self.push_card(&mut rows, CardItem::Scene(scene_ix), true);
                }
            }
            self.sync_list(rows);
            return;
        }

        // Container card level (e.g. Chapters or Parts): higher levels remain
        // foldable horizontal headings; sections at `target_level` render as cards.
        if let Some(target_level) = self.active_card_level().cloned() {
            let mut hidden_below: Option<usize> = None;
            let lines = self.manuscript.lines.clone();
            for line in lines {
                let Line::Section(ix) = line else { continue };
                let Some((depth, is_target, id)) = self
                    .manuscript
                    .sections
                    .get(ix)
                    .map(|s| (s.depth, s.level == target_level, s.id.clone()))
                else {
                    continue;
                };
                if hidden_below.is_some_and(|d| depth > d) {
                    continue;
                }
                hidden_below = None;
                if is_target {
                    hidden_below = Some(depth);
                    self.push_card(&mut rows, CardItem::Section(ix), true);
                } else {
                    let folded = self.collapsed.contains(&id);
                    rows.push(Row::SectionHeading { ix, folded, frame: BubbleFrame::default() });
                    if folded {
                        hidden_below = Some(depth);
                    }
                }
            }
            self.assign_frames(&mut rows);
            self.sync_list(rows);
            return;
        }

        // Default Scene card level: all container sections stay horizontal
        // headings that fold and unfold cleanly in place without changing shape.
        let editing_scene = self.editing.as_ref().and_then(|edit| match &edit.target {
            ItemRef::Scene(id) => Some(id),
            ItemRef::Section(_) => None,
        });
        let filtered = self.manuscript.planning.filters.active();
        let mut open_chapter: Option<(Slug, usize)> = None;
        let flush_ghost = |rows: &mut Vec<Row>, open: &mut Option<(Slug, usize)>, cols: usize| {
            if !filtered && let Some((section, count)) = open.take() && count > 0 {
                let ghost = CardItem::GhostAdd { section, at: count };
                if let Some(Row::Cards(cards, _)) = rows.last_mut() && cards.len() < cols {
                    cards.push(ghost);
                } else {
                    rows.push(Row::Cards(vec![ghost], BubbleFrame::default()));
                }
            }
        };

        for line in self.manuscript.visible_lines(editing_scene, &self.collapsed) {
            match line {
                Line::Section(ix) => {
                    flush_ghost(&mut rows, &mut open_chapter, self.columns);
                    let Some(sec) = self.manuscript.sections.get(ix) else { continue };
                    let folded = !filtered && self.collapsed.contains(&sec.id);
                    let empty = sec.holds_scenes && sec.scenes == 0;
                    let id = sec.id.clone();
                    rows.push(Row::SectionHeading { ix, folded, frame: BubbleFrame::default() });
                    if !folded && !filtered {
                        if empty {
                            rows.push(Row::Empty(id, BubbleFrame::default()));
                        } else if sec.holds_scenes {
                            open_chapter = Some((id, 0));
                        }
                    }
                }
                Line::Unplaced(heading) => {
                    flush_ghost(&mut rows, &mut open_chapter, self.columns);
                    rows.push(Row::Unplaced(heading));
                }
                Line::Gap(gap) => {
                    flush_ghost(&mut rows, &mut open_chapter, self.columns);
                    rows.push(Row::Gap(gap, BubbleFrame::default()));
                }
                Line::Scene(scene) => {
                    if let Some((_, count)) = &mut open_chapter {
                        *count += 1;
                    }
                    self.push_card(&mut rows, CardItem::Scene(scene), true);
                }
            }
        }
        flush_ghost(&mut rows, &mut open_chapter, self.columns);
        self.assign_frames(&mut rows);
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

        // If the viewport's top row sits inside the replaced span (for example,
        // Expand all / Collapse all, or collapsing a section whose heading was
        // scrolled above the viewport), map that logical row to its new index
        // before splicing so the viewport stays anchored in place.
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

    fn push_card(&mut self, rows: &mut Vec<Row>, card: CardItem, navigable: bool) {
        if navigable {
            self.visible.push(card.clone());
        }
        if let Some(Row::Cards(cards, _)) = rows.last_mut()
            && cards.len() < self.columns
        {
            cards.push(card);
        } else {
            rows.push(Row::Cards(vec![card], BubbleFrame::default()));
        }
    }

    /// Recompute columns from pane width and active card size.
    pub(super) fn set_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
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
