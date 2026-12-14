//! The knowledge matrix (`docs/design.md` §8, "In the app (milestone 6)"):
//! facts × characters, each cell the character's state at the scrubber's
//! position, stepping through the story in reading or story order.
//!
//! The grid draws only the cells in sight (projects can have hundreds of
//! facts), under a header row and beside a header column that stay put
//! while it scrolls. The selected cell's history is listed below it.
//! Enter on a cell opens a small menu of states that sets the character's
//! state at the current step; Enter on a fact's header opens the fact.

mod model;
#[cfg(test)]
mod tests;

use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::knowledge::{Order, Step};
use longhand_core::story::records::{Anchor, Change, KnowledgeState};
use longhand_core::{Project, Slug};

use super::StoryEvent;
use super::colors::{state_color, state_icon};
use crate::binder::BinderRef;
use model::{Matrix, Placement, StepKind};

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

/// The selected cell: a fact's row, and a character's column or the
/// fact's own header (`None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Selection {
    row: usize,
    col: Option<usize>,
}

pub struct KnowledgeView {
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

    /// The project changed (a record, a scene, the bible, an external
    /// change): show it as it is now, keeping the selection if it still
    /// exists.
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        let step = self.current_step().cloned();
        let fact = self.selected_fact().map(|f| f.id.clone());
        let who = self.selected_character().map(|c| c.who.clone());
        let before = self.selection;
        self.matrix = Matrix::build(project);
        let steps = self.matrix.order(self.order).knowledge.steps.len();
        self.step = step.and_then(|s| self.matrix.order(self.order).knowledge.step_of(&s)).unwrap_or(self.step);
        self.step = self.step.min(steps.saturating_sub(1));
        let row = fact.and_then(|id| self.matrix.fact_index(&id)).unwrap_or(before.row);
        let col = match (who, before.col) {
            (Some(who), _) => self.matrix.character_index(&who).or(before.col),
            (None, col) => col,
        };
        self.selection = self.clamped(Selection { row, col });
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

    /// Modes to remember between sessions (kept in UI state): the order,
    /// the scrubber's step, the selected fact and character.
    pub fn view_state(&self) -> toml::Table {
        let mut table = toml::Table::new();
        table.insert("order".into(), order_key(self.order).into());
        if let Some(step) = self.current_step() {
            table.insert("step".into(), step_key(step).into());
        }
        if let Some(fact) = self.selected_fact() {
            table.insert("fact".into(), fact.id.to_string().into());
        }
        if let Some(who) = self.selected_character() {
            table.insert("who".into(), who.who.clone().into());
        }
        table
    }

    /// Restore what [`Self::view_state`] saved; unknown or stale values
    /// are ignored.
    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        let text = |key: &str| state.get(key).and_then(toml::Value::as_str);
        if let Some(order) = text("order").and_then(parse_order) {
            self.order = order;
            self.step = self.steps_len().saturating_sub(1);
        }
        if let Some(step) = text("step").and_then(parse_step)
            && let Some(at) = self.matrix.order(self.order).knowledge.step_of(&step)
        {
            self.step = at;
        }
        if let Some(row) = text("fact").and_then(|id| Slug::new(id).ok()).and_then(|id| self.matrix.fact_index(&id)) {
            self.selection.row = row;
        }
        if let Some(col) = text("who").and_then(|who| self.matrix.character_index(who)) {
            self.selection.col = Some(col);
        }
        self.scroll_pending = true;
        cx.notify();
    }

    // ---- State ----------------------------------------------------------

    fn steps_len(&self) -> usize {
        self.matrix.order(self.order).steps.len()
    }

    fn current_step(&self) -> Option<&Step> {
        self.matrix.order(self.order).knowledge.steps.get(self.step)
    }

    fn selected_fact(&self) -> Option<&longhand_core::story::Fact> {
        self.matrix.facts.get(self.selection.row)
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

    /// Set the selected character's state at the current step, and ask the
    /// workspace to save the fact.
    fn set_state(&mut self, state: KnowledgeState, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
        let (Some(fact), Some(who)) = (self.selected_fact(), self.selected_character()) else { return };
        let knowledge = &self.matrix.order(self.order).knowledge;
        if let Some(fact) = model::set_state(fact, &who.who, knowledge, self.step, state) {
            cx.emit(StoryEvent::SaveFact(fact));
        }
    }

    fn remove_change(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
        let (Some(fact), Some(who)) = (self.selected_fact(), self.selected_character()) else { return };
        let knowledge = &self.matrix.order(self.order).knowledge;
        if let Some(fact) = model::remove_change(fact, &who.who, knowledge, self.step) {
            cx.emit(StoryEvent::SaveFact(fact));
        }
    }

    /// Whether the selected character has a change at the current step.
    fn has_change_here(&self) -> bool {
        let (Some(fact), Some(who)) = (self.selected_fact(), self.selected_character()) else { return false };
        model::change_at(&self.matrix.order(self.order).knowledge, fact, &who.who, self.step).is_some()
    }

    fn menu_len(&self) -> usize {
        KnowledgeState::ALL.len() + usize::from(self.has_change_here())
    }

    fn open_menu(&mut self, cx: &mut Context<Self>) {
        let (Some(row), Some(col)) = (Some(self.selection.row), self.selection.col) else { return };
        if row >= self.matrix.facts.len() {
            return;
        }
        let state = self.matrix.cell(self.order, row, col, self.step).state;
        self.menu = Some(KnowledgeState::ALL.iter().position(|s| *s == state).unwrap_or(0));
        self.scroll_to_selection();
        cx.notify();
    }

    fn pick_menu_item(&mut self, item: usize, cx: &mut Context<Self>) {
        match KnowledgeState::ALL.get(item) {
            Some(state) => self.set_state(*state, cx),
            None => self.remove_change(cx),
        }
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
        offset.y = px(fit(f32::from(offset.y), self.selection.row as f32 * ROW_H, ROW_H, vh));
        if let Some(col) = self.selection.col.filter(|&col| col < self.scrolling_columns()) {
            offset.x = px(fit(f32::from(offset.x), col as f32 * COL_W, COL_W, vw));
        }
        self.grid_scroll.set_offset(offset);
    }

    // ---- Actions ----------------------------------------------------------

    /// The wheel over the headers scrolls the grid.
    fn on_header_wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(window.line_height());
        let max = self.grid_scroll.max_offset();
        let offset = self.grid_scroll.offset() + delta;
        let clamp = |v: Pixels, max: Pixels| v.min(px(0.)).max(-max);
        self.grid_scroll.set_offset(point(clamp(offset.x, max.x), clamp(offset.y, max.y)));
        cx.stop_propagation();
        cx.notify();
    }

    fn on_move_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<Self>) {
        match self.menu {
            Some(item) => self.menu = Some(item.saturating_sub(1)),
            None => self.select(Selection { row: self.selection.row.saturating_sub(1), ..self.selection }, cx),
        }
        cx.notify();
    }

    fn on_move_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<Self>) {
        match self.menu {
            Some(item) => self.menu = Some((item + 1).min(self.menu_len() - 1)),
            None => self.select(Selection { row: self.selection.row + 1, ..self.selection }, cx),
        }
        cx.notify();
    }

    fn on_move_left(&mut self, _: &MoveLeft, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_none() {
            let col = self.selection.col.and_then(|c| c.checked_sub(1));
            self.select(Selection { col, ..self.selection }, cx);
        }
    }

    fn on_move_right(&mut self, _: &MoveRight, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_none() {
            let col = Some(self.selection.col.map_or(0, |c| c + 1));
            self.select(Selection { col, ..self.selection }, cx);
        }
    }

    fn on_first_fact(&mut self, _: &FirstFact, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection { row: 0, ..self.selection }, cx);
    }

    fn on_last_fact(&mut self, _: &LastFact, _: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection { row: usize::MAX, ..self.selection }, cx);
    }

    fn on_activate(&mut self, _: &Activate, _: &mut Window, cx: &mut Context<Self>) {
        match (self.menu, self.selection.col) {
            (Some(item), _) => self.pick_menu_item(item, cx),
            (None, None) => self.open_fact(cx),
            (None, Some(_)) => self.open_menu(cx),
        }
    }

    fn on_cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        } else {
            cx.propagate();
        }
    }

    fn on_step_forward(&mut self, _: &StepForward, _: &mut Window, cx: &mut Context<Self>) {
        self.set_step(self.step + 1, cx);
    }

    fn on_step_back(&mut self, _: &StepBack, _: &mut Window, cx: &mut Context<Self>) {
        self.set_step(self.step.saturating_sub(1), cx);
    }

    fn on_first_step(&mut self, _: &FirstStep, _: &mut Window, cx: &mut Context<Self>) {
        self.set_step(0, cx);
    }

    fn on_last_step(&mut self, _: &LastStep, _: &mut Window, cx: &mut Context<Self>) {
        self.set_step(usize::MAX, cx);
    }

    fn on_switch_order(&mut self, _: &SwitchOrder, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_order(cx);
    }

    fn on_open_fact(&mut self, _: &OpenFact, _: &mut Window, cx: &mut Context<Self>) {
        self.open_fact(cx);
    }

    fn open_fact(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        if let Some(fact) = self.selected_fact() {
            cx.emit(StoryEvent::Open(BinderRef::Fact(fact.id.clone())));
        }
    }

    fn on_open_character(&mut self, _: &OpenCharacter, _: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let entity = self.selected_character().filter(|c| !c.missing && !c.is_reader());
        if let Some(id) = entity.and_then(|c| Slug::new(&c.who).ok()) {
            cx.emit(StoryEvent::Open(BinderRef::Entity(id)));
        }
    }

    fn on_set_unaware(&mut self, _: &SetUnaware, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::Unaware, cx);
    }

    fn on_set_suspects(&mut self, _: &SetSuspects, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::Suspects, cx);
    }

    fn on_set_knows(&mut self, _: &SetKnows, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::Knows, cx);
    }

    fn on_set_believes_false(&mut self, _: &SetBelievesFalse, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::BelievesFalse, cx);
    }

    fn on_set_forgot(&mut self, _: &SetForgot, _: &mut Window, cx: &mut Context<Self>) {
        self.set_state(KnowledgeState::Forgot, cx);
    }

    fn on_remove_change(&mut self, _: &RemoveChange, _: &mut Window, cx: &mut Context<Self>) {
        self.remove_change(cx);
    }
}

impl Focusable for KnowledgeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn order_key(order: Order) -> &'static str {
    match order {
        Order::Reading => "reading",
        Order::Story => "story",
    }
}

fn parse_order(key: &str) -> Option<Order> {
    match key {
        "reading" => Some(Order::Reading),
        "story" => Some(Order::Story),
        _ => None,
    }
}

/// `start`, `scene:<id>`, `event:<id>`.
fn step_key(step: &Step) -> String {
    match step {
        Step::Start => "start".into(),
        Step::Scene(id) => format!("scene:{id}"),
        Step::Event(id) => format!("event:{id}"),
    }
}

fn parse_step(key: &str) -> Option<Step> {
    if key == "start" {
        return Some(Step::Start);
    }
    let (kind, id) = key.split_once(':')?;
    let id = Slug::new(id).ok()?;
    match kind {
        "scene" => Some(Step::Scene(id)),
        "event" => Some(Step::Event(id)),
        _ => None,
    }
}

/// A state's name as a cell shows it (short).
fn short_label(state: KnowledgeState) -> &'static str {
    match state {
        KnowledgeState::Unaware => "unaware",
        KnowledgeState::Suspects => "suspects",
        KnowledgeState::Knows => "knows",
        KnowledgeState::BelievesFalse => "mistaken",
        KnowledgeState::Forgot => "forgot",
    }
}

// ---- Rendering --------------------------------------------------------------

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

impl KnowledgeView {
    fn render_scrubber(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let steps = &self.matrix.order(self.order).steps;
        let info = steps.get(self.step);
        let order_tab = |order: Order, label: &'static str, cx: &mut Context<Self>| {
            let active = self.order == order;
            div()
                .id(order_key(order))
                .debug_selector(move || format!("knowledge-order-{}", order_key(order)))
                .px_2()
                .py_0p5()
                .rounded_sm()
                .text_xs()
                .cursor_pointer()
                .when(active, |this| this.bg(c.selected).text_color(c.fg).font_semibold())
                .when(!active, |this| this.text_color(c.muted).hover(|s| s.text_color(c.fg)))
                .child(label)
                .tooltip(crate::keys::tip(crate::keys::tooltip(
                    match order {
                        Order::Reading => "Step through the story in the order the reader meets it",
                        Order::Story => "Step through the story in the order things happen",
                    },
                    &SwitchOrder,
                    cx,
                )))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if this.order != order {
                        this.switch_order(cx);
                    }
                    this.focus(window, cx);
                }))
        };
        let arrow = |id: &'static str, icon: IconName, enabled: bool, forward: bool, cx: &mut Context<Self>| {
            div()
                .id(id)
                .p_0p5()
                .rounded_sm()
                .text_color(if enabled { c.fg } else { c.muted.opacity(0.5) })
                .when(enabled, |this| this.cursor_pointer().hover(|s| s.bg(c.hover)))
                .child(Icon::new(icon).small())
                .tooltip(crate::keys::tip(if forward {
                    crate::keys::tooltip("Step forward", &StepForward, cx)
                } else {
                    crate::keys::tooltip("Step back", &StepBack, cx)
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let step = if forward { this.step + 1 } else { this.step.saturating_sub(1) };
                    this.set_step(step, cx);
                    this.focus(window, cx);
                }))
        };
        let last = steps.len().saturating_sub(1);
        let kind = info.map(|i| match i.kind {
            StepKind::Start => "START",
            StepKind::Scene => "SCENE",
            StepKind::Event => "EVENT",
        });
        let title = info.map(|i| match i.kind {
            StepKind::Start => match self.order {
                Order::Reading => "Before the first scene".to_owned(),
                Order::Story => "Before the first dated scene or event".to_owned(),
            },
            _ => i.title.clone(),
        });
        let mut details: Vec<String> = Vec::new();
        if let Some(info) = info {
            if let Some(place) = &info.place {
                details.push(place.clone());
            }
            match &info.date {
                Some(date) => details.push(date.clone()),
                None if info.kind == StepKind::Scene => details.push("undated".into()),
                None => {}
            }
        }
        let line = h_flex()
            .gap_2()
            .px_3()
            .pt_1p5()
            .pb_1()
            .child(
                h_flex()
                    .flex_none()
                    .gap_0p5()
                    .p_0p5()
                    .rounded_md()
                    .border_1()
                    .border_color(c.border)
                    .child(order_tab(Order::Reading, "Reading order", cx))
                    .child(order_tab(Order::Story, "Story order", cx)),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_0p5()
                    .child(arrow("knowledge-step-back", IconName::ChevronLeft, self.step > 0, false, cx))
                    .child(arrow("knowledge-step-forward", IconName::ChevronRight, self.step < last, true, cx)),
            )
            .child(div().flex_none().text_xs().text_color(c.muted).child(format!("{} / {}", self.step, last)))
            .children(kind.map(|kind| {
                div()
                    .flex_none()
                    .px_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(c.border)
                    .text_size(px(10.))
                    .text_color(c.muted)
                    .child(kind)
            }))
            .child(
                div()
                    .debug_selector(|| "knowledge-step-title".into())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_semibold()
                    .child(title.unwrap_or_default()),
            )
            .child(div().flex_none().text_xs().text_color(c.muted).child(details.join("  ·  ")));
        // One tick per step, the current one raised; scenes are full
        // height and events short, so the two read apart without color.
        let ticks = steps.iter().enumerate().map(|(i, s)| {
            let current = i == self.step;
            let passed = i <= self.step;
            let height = match s.kind {
                StepKind::Event => 6.,
                _ => 10.,
            };
            div()
                .id(("knowledge-tick", i))
                .flex_1()
                .max_w(px(48.))
                .h(px(16.))
                .flex()
                .items_end()
                .justify_center()
                .cursor_pointer()
                .child(div().w_full().mx(px(1.)).h(px(if current { 16. } else { height })).rounded_sm().bg(
                    if current {
                        c.selected_border
                    } else if passed {
                        c.muted.opacity(0.55)
                    } else {
                        c.muted.opacity(0.2)
                    },
                ))
                .tooltip({
                    let text = match s.kind {
                        StepKind::Start => "Start".to_owned(),
                        StepKind::Scene => format!("Scene: {}", s.title),
                        StepKind::Event => format!("Event: {}", s.title),
                    };
                    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.set_step(i, cx);
                    this.focus(window, cx);
                }))
        });
        v_flex()
            .flex_none()
            .border_b_1()
            .border_color(c.border)
            .child(line)
            .child(h_flex().px_3().pb_1p5().items_end().children(ticks.collect::<Vec<_>>()))
            .into_any_element()
    }

    /// The columns that scroll: every character but the reader, whose
    /// column stays at the right edge.
    fn scrolling_columns(&self) -> usize {
        self.matrix.characters.len() - usize::from(self.has_reader())
    }

    fn has_reader(&self) -> bool {
        self.matrix.characters.last().is_some_and(model::Character::is_reader)
    }

    fn render_grid(&mut self, window: &Window, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.matrix.facts.len();
        let cols = self.scrolling_columns();
        let reader = self.has_reader().then_some(cols);
        let mut viewport = self.grid_scroll.bounds().size;
        if f32::from(viewport.width) <= 0. || f32::from(viewport.height) <= 0. {
            viewport = window.viewport_size();
            if self.scroll_pending {
                // Laid out once, the grid has a size to scroll in.
                window.request_animation_frame();
            }
        } else if self.scroll_pending {
            self.scroll_pending = false;
            self.scroll_to_selection();
        }
        let offset = self.grid_scroll.offset();
        let (ox, oy) = (-f32::from(offset.x), -f32::from(offset.y));
        let visible = |start: f32, view: f32, size: f32, count: usize| {
            let first = ((start / size).floor().max(0.) as usize).min(count);
            let last = (((start + view) / size).ceil().max(0.) as usize + 1).min(count);
            first..last
        };
        let row_range = visible(oy, f32::from(viewport.height), ROW_H, rows);
        let col_range = visible(ox, f32::from(viewport.width), COL_W, cols);

        // The cells in sight; the reader's beside them, moved along with
        // the grid.
        let mut cells: Vec<AnyElement> = Vec::new();
        for row in row_range.clone() {
            for col in col_range.clone() {
                cells.push(self.render_cell(row, col, col as f32 * COL_W, row as f32 * ROW_H, focused, c, cx));
            }
        }
        let reader_cells: Vec<AnyElement> = match reader {
            Some(col) => row_range
                .clone()
                .map(|row| self.render_cell(row, col, 0., row as f32 * ROW_H - oy, focused, c, cx))
                .collect(),
            None => Vec::new(),
        };
        let body = div()
            .id("knowledge-grid")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_scroll()
            .track_scroll(&self.grid_scroll)
            .child(div().relative().w(px(cols as f32 * COL_W)).h(px(rows as f32 * ROW_H)).children(cells))
            .scrollbar(&self.grid_scroll, ScrollbarAxis::Both);
        let reader_strip = reader.map(|_| {
            div()
                .id("knowledge-reader")
                .relative()
                .flex_none()
                .w(px(COL_W))
                .h_full()
                .overflow_hidden()
                .border_l_1()
                .border_color(c.border)
                .on_scroll(cx.listener(Self::on_header_wheel))
                .children(reader_cells)
        });

        let headers: Vec<AnyElement> =
            col_range.map(|col| self.render_column_header(col, col as f32 * COL_W - ox, c)).collect();
        let header_row = h_flex()
            .flex_none()
            .w_full()
            .h(px(HEAD_H))
            .bg(c.head)
            .border_b_1()
            .border_color(c.border)
            .child(
                div()
                    .id("knowledge-columns")
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .on_scroll(cx.listener(Self::on_header_wheel))
                    .children(headers),
            )
            .children(reader.map(|col| {
                div()
                    .relative()
                    .flex_none()
                    .w(px(COL_W))
                    .h_full()
                    .border_l_1()
                    .border_color(c.border)
                    .child(self.render_column_header(col, 0., c))
            }));

        // Fact headers, moved along with the grid.
        let facts: Vec<AnyElement> = row_range.map(|row| self.render_fact_header(row, oy, focused, c, cx)).collect();
        let fact_strip = div()
            .id("knowledge-facts")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .on_scroll(cx.listener(Self::on_header_wheel))
            .children(facts);
        let corner = h_flex()
            .flex_none()
            .w_full()
            .h(px(HEAD_H))
            .pl_3()
            .pr_2()
            .gap_2()
            .bg(c.head)
            .border_b_1()
            .border_color(c.border)
            .text_xs()
            .text_color(c.muted)
            .child(div().font_semibold().child("FACT"))
            .child(div().flex_1().child(rows.to_string()));

        h_flex()
            .size_full()
            .items_start()
            .overflow_hidden()
            .child(
                v_flex()
                    .flex_none()
                    .h_full()
                    .w(relative(0.36))
                    .min_w(px(FACT_MIN_W))
                    .max_w(px(FACT_MAX_W))
                    .border_r_1()
                    .border_color(c.border)
                    .child(corner)
                    .child(fact_strip),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(header_row)
                    .child(h_flex().flex_1().min_h_0().w_full().items_start().child(body).children(reader_strip)),
            )
            .into_any_element()
    }

    /// A cell at `x`, `y` in its strip.
    #[allow(clippy::too_many_arguments)]
    fn render_cell(
        &self,
        row: usize,
        col: usize,
        x: f32,
        y: f32,
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (order, step) = (self.order, self.step);
        let knowledge = &self.matrix.order(order).knowledge;
        let fact = &self.matrix.facts[row];
        let character = &self.matrix.characters[col];
        let cell = self.matrix.cell(order, row, col, step);
        let tracked = fact.states.iter().any(|s| s.who == character.who);
        let irony = self.matrix.irony(order, row, col, step);
        let here = cell.change.is_some_and(|i| knowledge.change_step(&fact.id, &character.who, i) == Some(step));
        let selected = self.selection.row == row && self.selection.col == Some(col);
        let color = state_color(cell.state, cx);
        let unaware = cell.state == KnowledgeState::Unaware;
        let mut tip = match tracked {
            true => format!("{}: {}", character.name, cell.state.label()),
            false => format!("{}: no states for this fact (unaware)", character.name),
        };
        if here {
            tip.push_str(", from this step");
        }
        if irony {
            tip.push_str(&format!("\nThe reader knows more than {} does.", character.name));
        }
        if cell.unplaced > 0 {
            let changes = if cell.unplaced == 1 { "change" } else { "changes" };
            tip.push_str(&format!("\n{} {changes} can't be placed in {} order.", cell.unplaced, order_key(order)));
        }
        let menu = (selected && self.menu.is_some()).then(|| self.render_menu(c, cx));
        let cols = self.matrix.characters.len();
        div()
            .id(("knowledge-cell", row * cols + col))
            .debug_selector(move || format!("knowledge-cell-{row}-{col}"))
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(COL_W))
            .h(px(ROW_H))
            .border_r_1()
            .border_b_1()
            .border_color(c.grid)
            .when(!unaware, |this| this.bg(color.opacity(if here { 0.24 } else { 0.1 })))
            .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
            .when(selected, |this| this.bg(c.selected))
            .child(
                h_flex()
                    .size_full()
                    .justify_center()
                    .gap_1()
                    .text_color(color)
                    .when(!tracked, |this| this.opacity(0.35))
                    .child(div().text_sm().child(state_icon(cell.state)))
                    .when(!unaware, |this| {
                        this.child(
                            div()
                                .text_xs()
                                .truncate()
                                .when(here, |this| this.font_semibold())
                                .child(short_label(cell.state)),
                        )
                    }),
            )
            .when(irony, |this| {
                this.child(
                    div()
                        .debug_selector(move || format!("knowledge-irony-{row}-{col}"))
                        .absolute()
                        .inset(px(3.))
                        .rounded_sm()
                        .border_1()
                        .border_dashed()
                        .border_color(c.irony),
                )
            })
            .when(cell.unplaced > 0, |this| {
                this.child(
                    div()
                        .debug_selector(move || format!("knowledge-unplaced-{row}-{col}"))
                        .absolute()
                        .top(px(2.))
                        .right(px(3.))
                        .text_color(c.warning)
                        .child(Icon::new(IconName::TriangleAlert).xsmall()),
                )
            })
            .when(selected, |this| {
                this.child(div().absolute().inset_0().border_2().border_color(if focused {
                    c.selected_border
                } else {
                    c.muted
                }))
            })
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.focus(window, cx);
                this.select(Selection { row, col: Some(col) }, cx);
                if event.click_count() >= 2 {
                    this.open_menu(cx);
                }
            }))
            .children(menu)
            .into_any_element()
    }

    /// A character's name over their column, at `x` in its strip.
    fn render_column_header(&self, col: usize, x: f32, c: Colors) -> AnyElement {
        let character = &self.matrix.characters[col];
        let crossed = self.selection.col == Some(col);
        let tip = if character.is_reader() {
            "The reader: what the story has told them so far. A character's cell is outlined where the reader knows \
             more than they do."
                .to_owned()
        } else if character.missing {
            format!("{}: there's no entity with this id.", character.who)
        } else {
            character.name.clone()
        };
        h_flex()
            .id(("knowledge-column", col))
            .absolute()
            .left(px(x))
            .top_0()
            .w(px(COL_W))
            .h(px(HEAD_H))
            .px_1p5()
            .gap_1()
            .justify_center()
            .border_r_1()
            .border_color(c.grid)
            .when(crossed, |this| this.bg(c.cross))
            .text_xs()
            .font_semibold()
            .when(character.is_reader(), |this| this.child(Icon::new(IconName::Eye).xsmall().text_color(c.muted)))
            .when(character.missing, |this| {
                this.child(Icon::new(IconName::TriangleAlert).xsmall().text_color(c.warning))
            })
            .child(div().min_w_0().truncate().child(character.name.clone()))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .into_any_element()
    }

    /// A fact's statement and truth at the left of its row.
    fn render_fact_header(&self, row: usize, oy: f32, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let fact = &self.matrix.facts[row];
        let selected = self.selection.row == row && self.selection.col.is_none();
        let crossed = self.selection.row == row;
        let statement = fact.statement.clone();
        let tip = if fact.truth { statement.clone() } else { format!("{statement}\nNot true in the story.") };
        h_flex()
            .id(("knowledge-fact", row))
            .debug_selector(move || format!("knowledge-fact-{row}"))
            .absolute()
            .left_0()
            .right_0()
            .top(px(row as f32 * ROW_H - oy))
            .h(px(ROW_H))
            .pl_3()
            .pr_2()
            .gap_2()
            .border_b_1()
            .border_color(c.grid)
            .when(crossed && !selected, |this| this.bg(c.cross))
            .when(selected, |this| {
                this.bg(c.selected).border_2().border_color(if focused { c.selected_border } else { c.muted })
            })
            .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
            .cursor_pointer()
            .child(div().flex_1().min_w_0().truncate().text_sm().child(statement))
            .when(!fact.truth, |this| {
                this.child(
                    div()
                        .flex_none()
                        .px_1()
                        .rounded_sm()
                        .border_1()
                        .border_color(c.danger.opacity(0.6))
                        .text_size(px(10.))
                        .text_color(c.danger)
                        .child("FALSE"),
                )
            })
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.focus(window, cx);
                this.select(Selection { row, col: None }, cx);
                if event.click_count() >= 2 {
                    this.open_fact(cx);
                }
            }))
            .into_any_element()
    }

    /// The menu of states, under the selected cell.
    fn render_menu(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let highlighted = self.menu.unwrap_or(0);
        let (Some(row), Some(col)) = (Some(self.selection.row), self.selection.col) else {
            return div().into_any_element();
        };
        let current = self.matrix.cell(self.order, row, col, self.step).state;
        let who = self.matrix.characters[col].name.clone();
        let at = match self.current_step() {
            Some(Step::Start) | None => "from the start".to_owned(),
            Some(_) => format!("at {}", self.matrix.order(self.order).steps[self.step].title),
        };
        let item = |ix: usize, key: String, icon: Option<(&'static str, Hsla)>, label: String, check: bool| {
            h_flex()
                .id(("knowledge-menu-item", ix))
                .debug_selector(move || format!("knowledge-menu-{ix}"))
                .px_2()
                .py_0p5()
                .mx_1()
                .gap_2()
                .rounded_sm()
                .text_sm()
                .cursor_pointer()
                .when(ix == highlighted, |this| this.bg(c.selected))
                .when(ix != highlighted, |this| this.hover(|s| s.bg(c.hover)))
                .child(div().w(px(14.)).text_xs().text_color(c.muted).child(key))
                .child(
                    div()
                        .w(px(16.))
                        .flex()
                        .justify_center()
                        .children(icon.map(|(i, color)| div().text_color(color).child(i))),
                )
                .child(div().flex_1().child(label))
                .when(check, |this| this.child(Icon::new(IconName::Check).xsmall().text_color(c.muted)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick_menu_item(ix, cx)))
        };
        let mut items: Vec<AnyElement> = KnowledgeState::ALL
            .iter()
            .enumerate()
            .map(|(ix, state)| {
                let icon = (state_icon(*state), state_color(*state, cx));
                item(ix, (ix + 1).to_string(), Some(icon), state.label().to_owned(), *state == current)
                    .into_any_element()
            })
            .collect();
        if self.has_change_here() {
            items.push(div().my_1().h(px(1.)).bg(c.border).into_any_element());
            let ix = KnowledgeState::ALL.len();
            items.push(item(ix, String::new(), None, "Remove the change here".into(), false).into_any_element());
        }
        let menu = v_flex()
            .id("knowledge-menu")
            .debug_selector(|| "knowledge-menu".into())
            .w(px(240.))
            .py_1()
            .bg(c.popover)
            .border_1()
            .border_color(c.border)
            .rounded_md()
            .shadow_lg()
            .text_color(c.fg)
            .occlude()
            .child(div().px_3().pt_0p5().pb_1().text_xs().text_color(c.muted).child(format!("{who}, {at}")))
            .children(items)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }));
        deferred(anchored().offset(point(px(0.), px(2.))).snap_to_window_with_margin(px(8.)).child(menu))
            .with_priority(1)
            .into_any_element()
    }

    fn render_history(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let Some(fact) = self.selected_fact() else { return div().into_any_element() };
        let row = self.selection.row;
        let steps = &self.matrix.order(self.order).steps;
        let step_name = |at: usize| match steps.get(at) {
            Some(s) if s.kind == StepKind::Start => "Start".to_owned(),
            _ => format!("Step {at}"),
        };
        let header = |title: AnyElement, hint: String| {
            h_flex()
                .flex_none()
                .px_3()
                .py_1()
                .gap_2()
                .border_b_1()
                .border_color(c.grid)
                .child(div().flex_1().min_w_0().child(title))
                .child(div().flex_none().text_xs().text_color(c.muted).child(hint))
        };
        let (head, rows): (AnyElement, Vec<AnyElement>) = match self.selected_character() {
            None => {
                // The fact as a whole: everyone's state here.
                let title = h_flex()
                    .gap_2()
                    .text_sm()
                    .child(div().font_semibold().truncate().child(fact.statement.clone()))
                    .child(div().flex_none().text_xs().text_color(c.muted).child(if fact.truth {
                        "true"
                    } else {
                        "not true"
                    }))
                    .into_any_element();
                let rows = (0..self.matrix.characters.len())
                    .map(|col| {
                        let character = &self.matrix.characters[col];
                        let cell = self.matrix.cell(self.order, row, col, self.step);
                        let color = state_color(cell.state, cx);
                        h_flex()
                            .px_3()
                            .py_0p5()
                            .gap_2()
                            .text_sm()
                            .child(div().w(px(180.)).truncate().child(character.name.clone()))
                            .child(div().w(px(16.)).text_color(color).child(state_icon(cell.state)))
                            .child(div().text_color(color).child(cell.state.label()))
                            .into_any_element()
                    })
                    .collect();
                (header(title, "Enter opens the fact".into()).into_any_element(), rows)
            }
            Some(character) => {
                let title = h_flex()
                    .gap_2()
                    .text_sm()
                    .child(div().flex_none().font_semibold().child(character.name.clone()))
                    .child(div().flex_none().text_color(c.muted).child("·"))
                    .child(div().min_w_0().truncate().text_color(c.muted).child(fact.statement.clone()))
                    .into_any_element();
                let states = fact.states.iter().find(|s| s.who == character.who);
                let in_effect = self.matrix.cell(self.order, row, self.selection.col.unwrap_or(0), self.step).change;
                let rows: Vec<AnyElement> = states
                    .map(|s| s.changes.as_slice())
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .map(|(i, change)| {
                        let placement = self.matrix.placement(self.order, row, &character.who, i);
                        let current = in_effect == Some(i);
                        self.history_row(change, &placement, current, &step_name, c, cx)
                    })
                    .collect();
                let rows = if rows.is_empty() {
                    vec![
                        div()
                            .px_3()
                            .py_1()
                            .text_sm()
                            .text_color(c.muted)
                            .child(format!("{} has no changes for this fact: unaware throughout.", character.name))
                            .into_any_element(),
                    ]
                } else {
                    rows
                };
                (header(title, "Enter sets the state here".into()).into_any_element(), rows)
            }
        };
        v_flex()
            .flex_none()
            .h(px(HISTORY_H))
            .border_t_1()
            .border_color(c.border)
            .child(head)
            .child(
                div().flex_1().min_h_0().child(
                    div()
                        .id("knowledge-history")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.history_scroll)
                        .py_0p5()
                        .children(rows)
                        .vertical_scrollbar(&self.history_scroll),
                ),
            )
            .into_any_element()
    }

    /// One change in the selected cell's history.
    fn history_row(
        &self,
        change: &Change,
        placement: &Placement,
        current: bool,
        step_name: &dyn Fn(usize) -> String,
        c: Colors,
        cx: &App,
    ) -> AnyElement {
        let color = state_color(change.state, cx);
        let mut anchor = self.matrix.anchor_label(change.anchor().as_ref());
        // In reading order, an event's change happens at the scene showing it.
        if let (Some(Anchor::Event(_)), Placement::At(at)) = (change.anchor(), placement)
            && let Some(step) = self.matrix.order(self.order).steps.get(*at)
            && step.kind == StepKind::Scene
        {
            anchor.push_str(&format!(", shown in {}", step.title));
        }
        let (when, status, status_color): (String, String, Hsla) = match placement {
            Placement::At(at) if *at > self.step => (step_name(*at), "later".into(), c.muted),
            Placement::At(at) if current => (step_name(*at), "in effect".into(), c.fg),
            Placement::At(at) => (step_name(*at), String::new(), c.muted),
            Placement::Unplaced(why) => ("—".into(), format!("not placed: {why}"), c.warning),
        };
        let later = matches!(placement, Placement::At(at) if *at > self.step);
        let mut extra: Vec<String> = Vec::new();
        if let Some(belief) = change.belief.as_deref().filter(|b| !b.is_empty()) {
            extra.push(format!("Belief: {belief}"));
        }
        if let Some(source) = change.source.as_deref().filter(|s| !s.is_empty()) {
            extra.push(format!("Source: {}", self.matrix.source_label(source)));
        }
        if let Some(note) = change.note.as_deref().filter(|n| !n.is_empty()) {
            extra.push(format!("Note: {note}"));
        }
        v_flex()
            .px_3()
            .py_0p5()
            .when(later, |this| this.opacity(0.6))
            .child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .child(div().flex_none().w(px(60.)).text_xs().text_color(c.muted).child(when))
                    .child(div().flex_none().w(px(16.)).text_color(color).child(state_icon(change.state)))
                    .child(
                        div()
                            .flex_none()
                            .w(px(140.))
                            .text_color(color)
                            .when(current, |this| this.font_semibold())
                            .child(change.state.label()),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(anchor))
                    .when(matches!(placement, Placement::Unplaced(_)), |this| {
                        this.child(Icon::new(IconName::TriangleAlert).xsmall().text_color(c.warning))
                    })
                    .child(div().flex_none().text_xs().text_color(status_color).child(status)),
            )
            .when(!extra.is_empty(), |this| {
                this.child(div().pl(px(60. + 16. + 16.)).text_xs().text_color(c.muted).child(extra.join("  ·  ")))
            })
            .into_any_element()
    }

    /// What the icons and marks mean.
    fn render_legend(&self, c: Colors, cx: &App) -> AnyElement {
        let states = KnowledgeState::ALL.iter().map(|state| {
            h_flex()
                .gap_1()
                .child(div().text_color(state_color(*state, cx)).child(state_icon(*state)))
                .child(state.label())
        });
        h_flex()
            .flex_none()
            .flex_wrap()
            .px_3()
            .py_1()
            .gap_x_4()
            .border_t_1()
            .border_color(c.border)
            .text_xs()
            .text_color(c.muted)
            .children(states)
            .child(
                h_flex()
                    .gap_1()
                    .child(div().w(px(18.)).h(px(12.)).rounded_sm().border_1().border_dashed().border_color(c.irony))
                    .child("the reader knows more"),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(Icon::new(IconName::TriangleAlert).xsmall().text_color(c.warning))
                    .child(format!("a change not placed in {} order", order_key(self.order))),
            )
            .into_any_element()
    }

    fn render_empty(&self, c: Colors) -> AnyElement {
        let message = if self.matrix.facts.is_empty() {
            "No facts yet. A fact records who knows what, and when: make one with New fact, then add \
             characters' states in it, or set them here."
        } else {
            "No one has a state for any fact yet. Open a fact (Enter) to add characters' states."
        };
        div().px_4().py_3().text_sm().text_color(c.muted).child(message).into_any_element()
    }
}

impl Render for KnowledgeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Colors::new(cx);
        let focused = self.focus.contains_focused(window, cx);
        let scrubber = self.render_scrubber(c, cx);
        let body =
            if self.matrix.facts.is_empty() { self.render_empty(c) } else { self.render_grid(window, focused, c, cx) };
        let history = if self.matrix.facts.is_empty() { None } else { Some(self.render_history(c, cx)) };
        v_flex()
            .id("knowledge_view")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_move_up))
            .on_action(cx.listener(Self::on_move_down))
            .on_action(cx.listener(Self::on_move_left))
            .on_action(cx.listener(Self::on_move_right))
            .on_action(cx.listener(Self::on_first_fact))
            .on_action(cx.listener(Self::on_last_fact))
            .on_action(cx.listener(Self::on_activate))
            .on_action(cx.listener(Self::on_cancel))
            .on_action(cx.listener(Self::on_step_forward))
            .on_action(cx.listener(Self::on_step_back))
            .on_action(cx.listener(Self::on_first_step))
            .on_action(cx.listener(Self::on_last_step))
            .on_action(cx.listener(Self::on_switch_order))
            .on_action(cx.listener(Self::on_open_fact))
            .on_action(cx.listener(Self::on_open_character))
            .on_action(cx.listener(Self::on_set_unaware))
            .on_action(cx.listener(Self::on_set_suspects))
            .on_action(cx.listener(Self::on_set_knows))
            .on_action(cx.listener(Self::on_set_believes_false))
            .on_action(cx.listener(Self::on_set_forgot))
            .on_action(cx.listener(Self::on_remove_change))
            .size_full()
            .bg(c.bg)
            .text_color(c.fg)
            .child(scrubber)
            .child(div().flex_1().min_h_0().child(body))
            .when(!self.matrix.facts.is_empty(), |this| this.child(self.render_legend(c, cx)))
            .children(history)
    }
}
