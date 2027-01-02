//! The timeline's selection: finding it in the current layout, moving it
//! row by row or a page at a time, and the keyboard actions and clicks
//! that move it, switch the column in Both, and open it.

use gpui_kit::*;
use longhand_core::num::LossyFrom as _;
use longhand_core::story::time::TimeRef;

use super::model::{self, Order, Side};
use super::{
    CycleLanes, CycleOrder, OpenSelected, ROW_H, SelectFirst, SelectLast, SelectNext, SelectPageDown, SelectPageUp,
    SelectPrevious, SelectReadingColumn, SelectStoryColumn, StoryEvent, TimelineView,
};

impl TimelineView {
    pub(super) fn layout(&self) -> &model::Layout {
        self.data.layout(self.order)
    }

    /// The row showing the selection.
    pub(super) fn selected_row(&self) -> Option<usize> {
        let entry = self.data.find(self.selected.as_ref()?)?;
        self.layout().row_of(entry, self.side).or_else(|| {
            let other = if self.side == Side::Story { Side::Reading } else { Side::Story };
            self.layout().row_of(entry, other)
        })
    }

    pub(super) fn selected_entry(&self) -> Option<usize> {
        self.data.find(self.selected.as_ref()?)
    }

    pub(super) fn first_selectable(&self) -> Option<usize> {
        self.layout().selectable().next()
    }

    pub(super) fn item_at(&self, row: usize) -> Option<TimeRef> {
        let entry = self.layout().entry_at(row, self.side)?;
        Some(self.data.entries.get(entry)?.item.clone())
    }

    pub(super) fn set_selected(&mut self, item: Option<TimeRef>, cx: &mut Context<Self>) {
        if self.selected != item {
            self.arrival.clear();
            self.selected = item;
            cx.emit(StoryEvent::Selected(self.selected()));
        }
    }

    /// Select what a row shows (on `side`, in Both) and keep it in sight.
    fn select_row(&mut self, row: usize, side: Side, cx: &mut Context<Self>) {
        if self.side != side {
            self.arrival.clear();
        }
        self.side = side;
        if let Some(item) = self.item_at(row) {
            self.set_selected(Some(item), cx);
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    pub(super) fn scroll_to_selection(&self) {
        if let Some(row) = self.selected_row() {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    /// Move the selection `by` selectable rows (clamped at the ends).
    fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        let rows: Vec<usize> = self.layout().selectable().collect();
        if rows.is_empty() {
            return;
        }
        let target = match self.selected_row().and_then(|row| rows.iter().position(|&r| r == row)) {
            Some(at) => at.saturating_add_signed(by).min(rows.len() - 1),
            None if by < 0 => rows.len() - 1,
            None => 0,
        };
        if let Some(&row) = rows.get(target) {
            self.select_row(row, self.side, cx);
        }
    }

    /// How many rows fit in the list.
    fn page(&self) -> isize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        isize::lossy_from((f32::from(height) / ROW_H).floor()).saturating_sub(1).max(1)
    }

    fn open_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(item) = self.selected() {
            cx.emit(StoryEvent::Open(item));
        }
    }

    // ---- Actions --------------------------------------------------------------

    pub(super) fn on_select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, cx);
    }

    pub(super) fn on_select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, cx);
    }

    pub(super) fn on_select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(isize::MIN / 2, cx);
    }

    pub(super) fn on_select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(isize::MAX / 2, cx);
    }

    pub(super) fn on_page_down(&mut self, _: &SelectPageDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(self.page(), cx);
    }

    pub(super) fn on_page_up(&mut self, _: &SelectPageUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-self.page(), cx);
    }

    pub(super) fn on_open_selected(&mut self, _: &OpenSelected, _: &mut Window, cx: &mut Context<Self>) {
        self.open_selected(cx);
    }

    pub(super) fn on_cycle_order(&mut self, _: &CycleOrder, _: &mut Window, cx: &mut Context<Self>) {
        self.choose_order(self.order.next(), cx);
    }

    pub(super) fn on_cycle_lanes(&mut self, _: &CycleLanes, _: &mut Window, cx: &mut Context<Self>) {
        self.set_lanes(self.lanes.next(), cx);
    }

    pub(super) fn on_story_column(&mut self, _: &SelectStoryColumn, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_side(Side::Story, cx);
    }

    pub(super) fn on_reading_column(&mut self, _: &SelectReadingColumn, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_side(Side::Reading, cx);
    }

    /// In Both, move in the other column, keeping the same scene selected.
    fn switch_side(&mut self, side: Side, cx: &mut Context<Self>) {
        if self.order == Order::Both && self.side != side {
            self.arrival.clear();
            self.side = side;
            self.scroll_to_selection();
            cx.notify();
        }
    }

    /// A click on a row (on `side`): select it; a double click opens it.
    pub(super) fn on_row_click(
        &mut self,
        row: usize,
        side: Side,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        self.select_row(row, side, cx);
        if event.click_count() >= 2 {
            self.open_selected(cx);
        }
    }
}
