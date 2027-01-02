//! The timeline view (`docs/design/ui/views/timeline.md`):
//! time runs down the page, one row per event or dated scene, in story or
//! reading order, with lanes by POV or thread, gaps between rows, fuzzy
//! times as bars, and the "Both" layout that joins each scene's place in
//! story order to its place in reading order.
//!
//! [`model`] works out the rows from the project; this module holds the
//! view's state, [`render`] draws the rows in a virtualized list (the
//! [`toolbar`] above it, each row from [`rows`] and [`cells`]), and
//! [`paint`] draws what crosses rows (bars, lane lines and markers, the
//! Both layout's lines) over it. [`selection`] moves the selection.
//!
//! Keyboard: Up and Down (`j`/`k`) select, Home and End, Page Up and Page
//! Down; Enter opens the selected event or scene; `o` switches the order
//! (story, reading, both), `l` the lanes (none, POV, thread); in Both, Left
//! and Right choose the column Up and Down move in.

mod cells;
mod model;
mod paint;
mod render;
mod rows;
mod selection;
#[cfg(test)]
mod tests;
mod toolbar;

use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::{Project, Slug};
use longhand_core::num::LossyFrom as _;
use longhand_core::story::time::TimeRef;

pub use self::model::{Data, Lanes, Order, Side};
use super::StoryEvent;
use crate::binder::BinderRef;

pub const CONTEXT: &str = "TimelineView";

actions!(
    timeline_view,
    [
        /// Select the next row.
        SelectNext,
        /// Select the previous row.
        SelectPrevious,
        SelectFirst,
        SelectLast,
        /// Select a page further down.
        SelectPageDown,
        /// Select a page further up.
        SelectPageUp,
        /// Open the selected event or scene.
        OpenSelected,
        /// Switch between story order, reading order and both side by side.
        CycleOrder,
        /// Switch lanes: none, by POV, by thread.
        CycleLanes,
        /// In Both: move through the story-order column.
        SelectStoryColumn,
        /// In Both: move through the reading-order column.
        SelectReadingColumn,
    ]
);

// ---- Geometry ---------------------------------------------------------------
//
// Rows are all the same height (a strip for the gap above, then the row's
// content), and the columns left of the title have fixed widths, so the
// painted overlay can find every row and lane without measuring.

/// The strip above a row's content that holds the gap from the row above.
const STRIP: f32 = 16.;
/// A row's content.
const CONTENT: f32 = 24.;
const ROW_H: f32 = STRIP + CONTENT;
/// From the list's left edge to a row's first column: the content's
/// margin, border and padding.
const MARGIN: f32 = 4.;
const PAD_X: f32 = MARGIN + 1. + 4.;
const DATE_W: f32 = 172.;
/// One fuzzy-time bar's slot, and the space around the bars.
const SLOT_W: f32 = 7.;
const BARS_PAD: f32 = 10.;
/// A lane's width: wider when there are few, so their names fit.
const LANE_W: [f32; 3] = [100., 84., 64.];
const PLACE_W: f32 = 76.;
/// Both: the space between the columns, where the lines run.
const GUTTER: f32 = 104.;
const BOTH_DATE_W: f32 = 172.;
const BOTH_PLACE_W: f32 = 76.;

/// Where the columns are, for the rows, the column header and the overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Geometry {
    compact: bool,
    order: Order,
    lanes: usize,
    slots: usize,
}

impl Geometry {
    fn gutter(&self) -> f32 {
        if self.compact { GUTTER / 2. } else { GUTTER }
    }

    fn bars_x(&self) -> f32 {
        if self.compact { PAD_X } else { PAD_X + DATE_W }
    }

    fn bars_w(&self) -> f32 {
        if self.slots == 0 { 0. } else { f32::lossy_from(self.slots) * SLOT_W + BARS_PAD }
    }

    fn lanes_x(&self) -> f32 {
        self.bars_x() + self.bars_w()
    }

    fn lane_center(&self, lane: usize) -> f32 {
        self.lanes_x() + f32::lossy_from(lane) * self.lane_w() + self.lane_w() / 2.
    }

    fn lane_w(&self) -> f32 {
        if self.compact { return 32.; }
        match self.lanes {
            0..=2 => LANE_W[0],
            3..=4 => LANE_W[1],
            _ => LANE_W[2],
        }
    }

    fn lanes_w(&self) -> f32 {
        f32::lossy_from(self.lanes) * self.lane_w()
    }
}

/// Theme colors used while rendering and painting, copied out so `cx`
/// stays free.
#[derive(Clone, Copy)]
struct Colors {
    fg: Hsla,
    muted: Hsla,
    border: Hsla,
    hover: Hsla,
    selected: Hsla,
    selected_border: Hsla,
    /// The partner of the selected scene in Both.
    partner: Hsla,
    warning: Hsla,
    shift: Hsla,
    bar: Hsla,
    bar_selected: Hsla,
    line: Hsla,
    background: Hsla,
}

impl Colors {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            border: theme.border,
            hover: theme.list_hover,
            selected: theme.list_active,
            selected_border: theme.list_active_border,
            partner: theme.list_active.opacity(0.45),
            warning: theme.warning,
            shift: theme.info,
            bar: theme.muted_foreground.opacity(0.55),
            bar_selected: theme.list_active_border,
            line: theme.muted_foreground.opacity(0.45),
            background: theme.background,
        }
    }
}

// ---- The view ---------------------------------------------------------------

pub struct TimelineView {
    arrival: crate::arrival::Arrival<TimeRef>,
    pub(crate) reflow: crate::page::reflow::Reflow,
    width: Pixels,
    focus: FocusHandle,
    data: Rc<Data>,
    order: Order,
    lanes: Lanes,
    /// The selected event or scene, kept across orders and changes.
    selected: Option<TimeRef>,
    /// In Both, the column Up and Down move in.
    side: Side,
    scroll: UniformListScrollHandle,
}

impl EventEmitter<StoryEvent> for TimelineView {}

impl TimelineView {
    pub fn new(project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = window;
        let mut view = Self {
            arrival: Default::default(),
            reflow: Default::default(),
            width: px(0.),
            focus: cx.focus_handle(),
            data: Rc::new(Data::build(project)),
            order: Order::default(),
            lanes: Lanes::default(),
            selected: None,
            side: Side::default(),
            scroll: UniformListScrollHandle::new(),
        };
        view.selected = view.first_selectable().and_then(|row| view.item_at(row));
        view
    }

    /// The project changed (a record, a scene, the Codex, an external
    /// change): show it as it is now, keeping the selection if it still
    /// exists.
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        self.arrival.clear();
        let row = self.selected_row();
        self.data = Rc::new(Data::build(project));
        if self.selected_row().is_none() {
            // Gone: select what's at its place now.
            let rows = self.layout().selectable().collect::<Vec<_>>();
            let near = row.and_then(|row| rows.iter().copied().find(|&r| r >= row).or(rows.last().copied()));
            let item = near.or(rows.first().copied()).and_then(|row| self.item_at(row));
            self.set_selected(item, cx);
        }
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// The selected event or scene, for the inspector.
    pub fn selected(&self) -> Option<BinderRef> {
        let entry = self.data.find(self.selected.as_ref()?)?;
        Some(self.data.entries.get(entry)?.binder_ref())
    }

    pub fn order(&self) -> Order {
        self.order
    }

    pub fn lanes(&self) -> Lanes {
        self.lanes
    }

    /// Modes to remember between sessions (kept in UI state).
    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        state.insert("order".into(), self.order.key().into());
        state.insert("lanes".into(), self.lanes.key().into());
        state
    }

    /// Restore what [`Self::view_state`] saved; unknown or stale values
    /// are ignored.
    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        let value = |key: &str| state.get(key).and_then(|v| v.as_str());
        if let Some(order) = value("order").and_then(Order::from_key) {
            self.order = order;
        }
        if let Some(lanes) = value("lanes").and_then(Lanes::from_key) {
            self.lanes = lanes;
        }
        // Restored as the view opens: start at the top of its order.
        self.selected = self.first_selectable().and_then(|row| self.item_at(row));
        cx.notify();
    }

    pub fn set_order(&mut self, order: Order, cx: &mut Context<Self>) {
        if self.order == order {
            return;
        }
        self.arrival.clear();
        self.order = order;
        if self.selected_row().is_none() {
            // An event isn't in Both: select the scene that first depicts it.
            let entry = self.selected.as_ref().and_then(|item| self.data.find(item));
            let reading = entry.and_then(|e| self.data.entries.get(e)?.reading);
            let scene = (self.data.entries.iter())
                .find(|e| e.is_document() && e.reading.is_some() && e.reading == reading)
                .map(|e| e.item.clone())
                .filter(|item| self.data.find(item).is_some_and(|e| self.layout().row_of(e, self.side).is_some()));
            let item = scene.or_else(|| self.first_selectable().and_then(|row| self.item_at(row)));
            self.set_selected(item, cx);
        }
        self.scroll_to_selection();
        cx.emit(StoryEvent::StateChanged);
        cx.notify();
    }

    pub(super) fn choose_order(&mut self, order: Order, cx: &mut Context<Self>) {
        let old = self.order;
        let row = self.selected_row();
        let item = self.selected.clone();
        self.set_order(order, cx);
        if old != order
            && (row != self.selected_row() || (old == Order::Both) != (order == Order::Both))
            && item == self.selected
            && let Some(item) = item
        {
            self.arrival.flash(item, |view| &mut view.arrival, cx);
        }
    }

    /// Select an event, in story order if the order shown doesn't have it.
    pub fn reveal(&mut self, event: &Slug, cx: &mut Context<Self>) {
        let item = TimeRef::Event(event.clone());
        if self.data.find(&item).is_none() {
            return;
        }
        self.set_selected(Some(item.clone()), cx);
        if self.selected_row().is_none() {
            self.set_order(Order::Story, cx);
            self.set_selected(Some(item), cx);
        }
        self.scroll_to_selection();
        cx.notify();
    }

    pub fn set_lanes(&mut self, lanes: Lanes, cx: &mut Context<Self>) {
        if self.order != Order::Both && self.lanes != lanes {
            self.lanes = lanes;
            cx.emit(StoryEvent::StateChanged);
            cx.notify();
        }
    }
}

impl Focusable for TimelineView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
