//! The corkboard (`docs/design/ui/views/manuscript.md#the-corkboard`): a card
//! per scene under its chapter's heading, with its title, synopsis, status,
//! POV, threads, and words against the goal. The synopsis is edited on the
//! card; a card is dragged to another place ([`dragging`]), or moved with the
//! binder's own commands, which act on the selected scene.

mod details;
mod dragging;
mod render;

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::*;
use longhand_core::num::LossyFrom;
use longhand_core::{Project, Slug};

use self::dragging::Dragging;
use super::dropdown::{Dropdown, Host, Kind};
use super::model::{Filters, Gap, Heading, Line, Manuscript, Pending};
use super::{
    EditSelected, MoveDown, MoveFirst, MoveLast, MoveLeft, MovePageDown, MovePageUp, MoveRight, MoveUp, OpenSelected,
    StopEditing, edited,
};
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

/// A row of the board.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Row {
    Heading(Heading),
    Gap(Gap),
    /// Indices in its scenes.
    Cards(Vec<usize>),
    /// A chapter with no scenes yet, where one can be dropped.
    Empty(Slug),
}

/// The synopsis being edited, and whose.
struct Editing {
    scene: Slug,
    input: Entity<TextareaState>,
    _subscription: Subscription,
}

pub struct Corkboard {
    focus: FocusHandle,
    dropdown: Option<Dropdown>,
    manuscript: Manuscript,
    selected: Option<Slug>,
    /// How wide it was last drawn, and how many cards that has in a row.
    width: Rc<Cell<Pixels>>,
    columns: usize,
    compact: bool,
    details: Vec<String>,
    compact_details: Vec<String>,
    legend: bool,
    /// Scene indices in card order, skipping filtered scenes.
    visible: Vec<usize>,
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
    pub fn new(project: &Project, pending: &Pending, state: &toml::Table, cx: &mut Context<Self>) -> Self {
        let manuscript = Manuscript::of(project, pending);
        let mut this = Self {
            focus: cx.focus_handle(),
            dropdown: None,
            selected: manuscript.scenes.first().map(|scene| scene.id().clone()),
            manuscript,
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
        self.selected.as_ref()
    }

    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        state.insert("compact".into(), self.compact.into());
        for (key, values) in [("details", &self.details), ("compact_details", &self.compact_details)] {
            state.insert(key.into(), toml::Value::Array(values.iter().cloned().map(Into::into).collect()));
        }
        state.insert("legend".into(), self.legend.into());
        state
    }

    pub fn project_changed(&mut self, manuscript: Manuscript, cx: &mut Context<Self>) {
        let place = self.selected_index();
        let filtered = self.manuscript.planning.filters != manuscript.planning.filters;
        if self.manuscript.fields != manuscript.fields {
            self.list.remeasure();
        }
        self.manuscript = manuscript;
        if self.editing.as_ref().is_some_and(|editing| self.manuscript.scene(&editing.scene).is_none()) {
            self.editing = None;
        }
        self.rebuild(place, filtered, cx);
    }

    fn rebuild(&mut self, place: Option<usize>, filtered: bool, cx: &mut Context<Self>) {
        self.lay_out();
        if self.selected_place().is_none() {
            // After deletion or finishing a synopsis, prefer the next card.
            let next = self.visible.iter().find(|ix| filtered || **ix >= place.unwrap_or_default());
            let scene = next.or(self.visible.last()).and_then(|ix| self.manuscript.scenes.get(*ix));
            self.select(scene.map(|s| s.id().clone()), cx);
        } else if filtered || self.selected_index() != place {
            self.scroll_to_selection();
        }
        cx.notify();
    }

    pub fn shows(&self, scene: &Slug) -> bool {
        self.manuscript.position(scene).is_some_and(|ix| self.visible.contains(&ix))
    }

    /// Select a scene and bring its card into view.
    pub fn reveal(&mut self, scene: &Slug, cx: &mut Context<Self>) {
        if self.shows(scene) {
            self.select(Some(scene.clone()), cx);
        }
    }

    // ---- The rows ---------------------------------------------------------------

    /// Put the cards in rows of as many as fit.
    fn lay_out(&mut self) {
        let mut rows: Vec<Row> = Vec::new();
        self.visible.clear();
        for line in self.manuscript.visible_lines(self.editing.as_ref().map(|edit| &edit.scene)) {
            match line {
                Line::Heading(heading) => {
                    let empty = heading.section.clone().filter(|_| heading.holds_scenes && heading.scenes == 0);
                    rows.push(Row::Heading(heading));
                    if let Some(section) = empty {
                        rows.push(Row::Empty(section));
                    }
                }
                Line::Gap(gap) => rows.push(Row::Gap(gap)),
                Line::Scene(scene) => {
                    self.visible.push(scene);
                    if let Some(Row::Cards(cards)) = rows.last_mut()
                        && cards.len() < self.columns
                    {
                        cards.push(scene);
                    } else {
                        rows.push(Row::Cards(vec![scene]));
                    }
                }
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

    /// The board was drawn this wide.
    fn set_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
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

    fn selected_index(&self) -> Option<usize> {
        self.manuscript.position(self.selected.as_ref()?)
    }

    /// The row and the column of the selected card.
    fn selected_place(&self) -> Option<(usize, usize)> {
        let selected = self.selected_index()?;
        self.rows.iter().enumerate().find_map(|(row, cards)| match cards {
            Row::Cards(cards) => Some((row, cards.iter().position(|card| *card == selected)?)),
            Row::Heading(_) | Row::Gap(_) | Row::Empty(_) => None,
        })
    }

    fn select(&mut self, scene: Option<Slug>, cx: &mut Context<Self>) {
        if self.selected != scene {
            self.editing = None;
            self.selected = scene;
            cx.emit(StoryEvent::Selected(self.selected.clone().map(BinderRef::Scene)));
        }
        self.scroll_to_selection();
        cx.notify();
    }

    fn select_index(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(scene) = self.manuscript.scenes.get(ix) {
            self.select(Some(scene.id().clone()), cx);
        }
    }

    fn scroll_to_selection(&self) {
        let Some((row, _)) = self.selected_place() else { return };
        let heading = row.checked_sub(1).is_some_and(|above| matches!(self.rows.get(above), Some(Row::Heading(_))));
        super::show_row(&self.list, row, heading);
    }

    /// Left and Right: the scene before or after, in reading order.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let at = self.selected_index().and_then(|ix| self.visible.iter().position(|item| *item == ix));
        let last = self.visible.len().saturating_sub(1);
        let ix = at.map_or(0, |ix| ix.saturating_add_signed(by).min(last));
        if let Some(index) = self.visible.get(ix) {
            self.select_index(*index, cx);
        }
    }

    /// Up and Down: the card in the same column, `by` rows of cards away.
    fn step_row(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some((row, column)) = self.selected_place() else { return self.step(0, cx) };
        let cards = |row: &Row| if let Row::Cards(cards) = row { Some(cards.clone()) } else { None };
        let away = by.unsigned_abs();
        let reached: Vec<Vec<usize>> = if by < 0 {
            self.rows.iter().take(row).rev().filter_map(cards).take(away).collect()
        } else {
            self.rows.iter().skip(row + 1).filter_map(cards).take(away).collect()
        };
        let Some(cards) = reached.last() else { return };
        if let Some(card) = cards.get(column).or(cards.last()) {
            self.select_index(*card, cx);
        }
    }

    // ---- Opening and editing --------------------------------------------------------

    fn open(&self, cx: &mut Context<Self>) {
        if let Some(scene) = &self.selected {
            cx.emit(StoryEvent::Open(BinderRef::Scene(scene.clone())));
        }
    }

    /// Edit the selected card's synopsis, on the card.
    pub fn edit_synopsis(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scene) = self.selected.as_ref().and_then(|id| self.manuscript.scene(id)) else { return };
        let (id, synopsis) = (scene.id().clone(), scene.meta.synopsis.clone());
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
        self.editing = Some(Editing { scene: id, input, _subscription: subscription });
        cx.notify();
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            self.rebuild(self.selected_index(), false, cx);
        }
    }

    fn synopsis_typed(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else { return };
        let synopsis = editing.input.read(cx).value().trim().to_owned();
        let Some(scene) = self.manuscript.scenes.iter_mut().find(|scene| *scene.id() == editing.scene) else { return };
        if let Some(event) = edited(&scene.meta, |meta| meta.synopsis.clone_from(&synopsis)) {
            scene.meta.synopsis = synopsis;
            cx.emit(event);
        }
    }

    // ---- Actions ----------------------------------------------------------------------

    fn actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.step_row(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.step_row(1, cx)))
            .on_action(cx.listener(|this, _: &MovePageUp, _, cx| this.step_row(-PAGE, cx)))
            .on_action(cx.listener(|this, _: &MovePageDown, _, cx| this.step_row(PAGE, cx)))
            .on_action(cx.listener(|this, _: &MoveFirst, _, cx| this.step(isize::MIN, cx)))
            .on_action(cx.listener(|this, _: &MoveLast, _, cx| this.step(isize::MAX, cx)))
            .on_action(cx.listener(|this, _: &OpenSelected, _, cx| this.open(cx)))
            .on_action(cx.listener(|this, _: &EditSelected, window, cx| this.edit_synopsis(window, cx)))
            .on_action(cx.listener(|this, _: &StopEditing, window, cx| {
                this.finish(cx);
                this.focus.focus(window, cx);
            }))
            .on_action(cx.listener(|this, _: &super::FilterScenes, window, cx| this.show(Kind::Filters, window, cx)))
            .on_action(
                cx.listener(|this, _: &super::ChooseCardDetails, window, cx| this.show(Kind::Details, window, cx)),
            )
            .on_action(
                cx.listener(|_, _: &super::ClearFilters, _, cx| cx.emit(StoryEvent::FilterScenes(Filters::default()))),
            )
            .on_action(cx.listener(|this, _: &super::ToggleThreadLegend, _, cx| {
                this.legend = !this.legend;
                cx.emit(StoryEvent::StateChanged);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &super::ToggleCompactCards, _, cx| {
                this.compact = !this.compact;
                this.set_width(this.width.get(), cx);
                this.list.remeasure();
                this.scroll_to_selection();
                cx.emit(StoryEvent::StateChanged);
                cx.notify();
            }))
    }
}

impl Focusable for Corkboard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
