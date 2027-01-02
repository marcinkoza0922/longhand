//! The knowledge matrix (`docs/design/ui/views/knowledge-matrix.md`):
//! facts × characters, each cell the character's state at the scrubber's
//! position, stepping through the story in reading or story order.
//!
//! The grid draws only the cells in sight (projects can have hundreds of
//! facts), under a header row and beside a header column that stay put
//! while it scrolls. The selected cell's history is listed below it.
//! Enter on a cell opens a small menu of states that sets the character's
//! state at the current step; Enter on a fact's header opens the fact.
//!
//! This module holds the view's state; [`model`] works out the matrix from
//! the project, and the parts of the view are drawn by [`scrubber`],
//! [`grid`], [`menu`] (which also sets states), [`history`] and [`render`]
//! (the whole). [`mod@actions`] handles the keys, [`view_state`] remembers the
//! view between sessions.

mod actions;
mod grid;
mod history;
mod menu;
mod model;
mod render;
mod scrubber;
#[cfg(test)]
mod tests;
mod view_state;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::{Project, Slug};
use longhand_core::num::LossyFrom as _;
use longhand_core::story::knowledge::{Order, Step};
use longhand_core::story::records::{Fact, KnowledgeState};

use super::StoryEvent;
use crate::binder::BinderRef;
use model::Matrix;

pub const CONTEXT: &str = "KnowledgeView";

actions!(
    knowledge_view,
    [
        MoveUp,
        MoveDown,
        MoveLeft,
        MoveRight,
        FirstFact,
        LastFact,
        /// Set the selected cell's state (a menu), or open the selected fact.
        Activate,
        /// Close the state menu.
        Cancel,
        /// Move the scrubber to the next scene or event.
        StepForward,
        /// Move the scrubber to the previous scene or event.
        StepBack,
        FirstStep,
        LastStep,
        /// Step through the story in reading order or in story order.
        SwitchOrder,
        OpenFact,
        /// Open the selected column's character.
        OpenCharacter,
        SetUnaware,
        SetSuspects,
        SetKnows,
        SetBelievesFalse,
        SetForgot,
        /// Remove the selected character's change at the scrubber's step.
        RemoveChange,
    ]
);

/// Sizes of the grid, in pixels.
const ROW_H: f32 = 30.;
const COL_W: f32 = 108.;
const HEAD_H: f32 = 38.;
const FACT_MIN_W: f32 = 220.;
const FACT_MAX_W: f32 = 420.;
const HISTORY_H: f32 = 176.;

/// The selected cell: a fact row, and a character's column or the row's
/// own header (`None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Selection {
    row: usize,
    col: Option<usize>,
}

pub struct KnowledgeView {
    arrival: crate::arrival::Arrival<Slug>,
    pub(crate) reflow: crate::page::reflow::Reflow,
    width: Pixels,
    height: Pixels,
    show_legend: bool,
    focus: FocusHandle,
    matrix: Matrix,
    order: Order,
    /// The scrubber's position in `order`'s steps.
    step: usize,
    selection: Selection,
    /// The state menu, open on the selected cell, with its highlighted
    /// item.
    menu: Option<usize>,
    grid_scroll: ScrollHandle,
    history_scroll: ScrollHandle,
    /// Scroll the selection into sight once the grid has a size (after
    /// restoring a selection, or following a change).
    scroll_pending: bool,
}

impl EventEmitter<StoryEvent> for KnowledgeView {}

impl KnowledgeView {
    pub fn new(project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = window;
        let matrix = Matrix::build(project);
        let order = Order::Reading;
        // The end of the story: everything anyone ever learns.
        let step = matrix.order(order).steps.len().saturating_sub(1);
        let selection = Selection { row: 0, col: (!matrix.characters.is_empty()).then_some(0) };
        Self {
            arrival: Default::default(),
            reflow: Default::default(),
            width: px(0.),
            height: px(0.),
            show_legend: false,
            focus: cx.focus_handle(),
            matrix,
            order,
            step,
            selection,
            menu: None,
            grid_scroll: ScrollHandle::new(),
            history_scroll: ScrollHandle::new(),
            scroll_pending: true,
        }
    }

    /// The project changed (a record, a scene, the Codex, an external
    /// change): show it as it is now, keeping the selection if it still
    /// exists.
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        self.arrival.clear();
        let step = self.current_step().cloned();
        let fact = self.selected_fact().map(|f| f.id.clone());
        let who = self.selected_character().map(|c| c.who.clone());
        let before = self.selection;
        self.matrix = Matrix::build(project);
        let steps = self.matrix.order(self.order).knowledge.steps.len();
        self.step = step.and_then(|s| self.matrix.order(self.order).knowledge.step_of(&s)).unwrap_or(self.step);
        self.step = self.step.min(steps.saturating_sub(1));
        let row = fact.as_ref().and_then(|id| self.matrix.fact_index(id)).unwrap_or(before.row);
        let col = match (who, before.col) {
            (Some(who), _) => self.matrix.character_index(&who).or(before.col),
            (None, col) => col,
        };
        self.selection = self.clamped(Selection { row, col });
        if self.selected_fact().map(|f| &f.id) != fact.as_ref() {
            // The first tracked fact takes row zero even though the row index didn't change.
            cx.emit(StoryEvent::Selected(self.selected()));
        }
        self.scroll_pending = true;
        if self.menu.is_some() && (self.selection != before || self.selection.col.is_none()) {
            self.menu = None;
        }
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// The selected fact, for the inspector.
    pub fn selected(&self) -> Option<BinderRef> {
        self.selected_fact().map(|f| BinderRef::Fact(f.id.clone()))
    }

    /// Use the grid's order and step for every subject shown by the inspector.
    pub(crate) fn state_at_scrubber(&self, fact: &Fact, who: &str) -> KnowledgeState {
        self.matrix.order(self.order).knowledge.cell(fact, who, self.step).state
    }

    /// Select a fact's row.
    pub fn reveal(&mut self, fact: &Slug, explicit: bool, cx: &mut Context<Self>) {
        if let Some(row) = self.matrix.fact_index(fact) {
            self.select(Selection { row, col: self.selection.col }, cx);
            if explicit {
                self.arrival.flash(fact.clone(), |view| &mut view.arrival, cx);
            }
        }
    }

    // ---- State ----------------------------------------------------------

    fn steps_len(&self) -> usize {
        self.matrix.order(self.order).steps.len()
    }

    fn current_step(&self) -> Option<&Step> {
        self.matrix.order(self.order).knowledge.steps.get(self.step)
    }

    pub(super) fn selected_fact_index(&self) -> Option<usize> {
        (self.selection.row < self.matrix.facts.len()).then_some(self.selection.row)
    }

    fn selected_fact(&self) -> Option<&Fact> {
        self.matrix.facts.get(self.selected_fact_index()?)
    }

    fn selected_character(&self) -> Option<&model::Character> {
        self.matrix.characters.get(self.selection.col?)
    }

    fn clamped(&self, selection: Selection) -> Selection {
        let cols = self.matrix.characters.len();
        Selection {
            row: selection.row.min(self.matrix.facts.len().saturating_sub(1)),
            col: selection.col.filter(|_| cols > 0).map(|c| c.min(cols - 1)),
        }
    }

    fn select(&mut self, selection: Selection, cx: &mut Context<Self>) {
        let selection = self.clamped(selection);
        let fact_changed = selection.row != self.selection.row;
        if selection != self.selection {
            self.arrival.clear();
            self.menu = None;
        }
        self.selection = selection;
        self.scroll_to_selection();
        if fact_changed {
            cx.emit(StoryEvent::Selected(self.selected()));
        }
        cx.notify();
    }

    /// Move the scrubber to `step` (clamped).
    fn set_step(&mut self, step: usize, cx: &mut Context<Self>) {
        let step = step.min(self.steps_len().saturating_sub(1));
        self.menu = None;
        if step != self.step {
            self.step = step;
            cx.emit(StoryEvent::StateChanged);
        }
        cx.notify();
    }

    /// Switch between reading and story order, staying at the same scene
    /// or event if the other order has it (an event, in reading order, at
    /// the first scene that depicts it).
    fn switch_order(&mut self, cx: &mut Context<Self>) {
        let step = self.current_step().cloned();
        self.order = match self.order {
            Order::Reading => Order::Story,
            Order::Story => Order::Reading,
        };
        let other = &self.matrix.order(self.order).knowledge;
        self.step = match step {
            Some(step) => other.step_of(&step).unwrap_or(self.step.min(other.steps.len().saturating_sub(1))),
            None => 0,
        };
        self.menu = None;
        cx.emit(StoryEvent::StateChanged);
        cx.notify();
    }

    fn compact(&self) -> bool {
        let width = if self.reflow.managed() { self.reflow.width } else { self.width };
        width < px(FACT_MIN_W + 2. * COL_W)
    }

    fn pin_reader(&self) -> bool {
        self.width >= px(3. * COL_W) && self.matrix.characters.last().is_some_and(model::Character::is_reader)
    }

    // Leave a whole character visible alongside the pinned reader.
    fn fact_width(&self) -> f32 {
        let available = f32::from(self.width) - if self.pin_reader() { COL_W } else { 0. };
        (f32::from(self.width) * 0.36)
            .clamp(FACT_MIN_W, FACT_MAX_W)
            .min((available - COL_W).max(0.))
    }

    /// Scroll the grid so the selected cell is in sight.
    fn scroll_to_selection(&self) {
        let viewport = self.grid_scroll.bounds().size;
        let (vw, vh) = (f32::from(viewport.width), f32::from(viewport.height));
        if vw <= 0. || vh <= 0. {
            return;
        }
        let mut offset = self.grid_scroll.offset();
        let fit = |offset: f32, start: f32, size: f32, view: f32| -> f32 {
            if start < -offset {
                -start
            } else if start + size > -offset + view {
                (view - start - size).min(0.)
            } else {
                offset
            }
        };
        offset.y = px(fit(f32::from(offset.y), f32::lossy_from(self.selection.row) * ROW_H, ROW_H, vh));
        if let Some(col) = self.selection.col.filter(|&col| col < self.scrolling_columns()) {
            offset.x = px(fit(f32::from(offset.x), f32::lossy_from(col) * COL_W, COL_W, vw));
        }
        self.grid_scroll.set_offset(offset);
    }
}

impl Focusable for KnowledgeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Theme colors used while rendering, copied out so `cx` stays free.
#[derive(Clone, Copy)]
struct Colors {
    fg: Hsla,
    muted: Hsla,
    bg: Hsla,
    head: Hsla,
    border: Hsla,
    grid: Hsla,
    hover: Hsla,
    cross: Hsla,
    selected: Hsla,
    selected_border: Hsla,
    irony: Hsla,
    warning: Hsla,
    danger: Hsla,
    popover: Hsla,
}

impl Colors {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            bg: theme.background,
            head: theme.table_head,
            border: theme.border,
            grid: theme.border.opacity(0.6),
            hover: theme.list_hover,
            cross: theme.list_hover.opacity(0.6),
            selected: theme.list_active,
            selected_border: theme.list_active_border,
            irony: theme.cyan,
            warning: theme.warning,
            danger: theme.danger,
            popover: theme.popover,
        }
    }
}
