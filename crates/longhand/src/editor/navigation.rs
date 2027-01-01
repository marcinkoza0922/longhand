//! Paging through the display map, including wrapped lines and variable
//! paragraph heights. The map uses line units and the editor scrolls in pixels.

use gpui_kit::*;
use std::ops::Range;

use super::ProseEditor;
use crate::navigation::{Screen, Scroll, pixels};

impl ProseEditor {
    /// Current vertical scroll offset in pixels (`<= 0.0`).
    pub fn scroll_y(&self, cx: &App) -> f64 {
        self.state.read(cx).scroll_y_f64()
    }

    /// Restore a saved vertical scroll offset (`<= 0.0`).
    pub fn set_scroll_y(&self, y: f64, cx: &mut Context<Self>) {
        if y.is_finite() && y <= 0. {
            self.state.update(cx, |state, cx| state.set_scroll_y_f64(y, cx));
        }
    }

    pub(crate) fn screen(&self, cx: &App) -> Screen {
        let state = self.state.read(cx);
        let Some(bounds) = state.text_bounds() else { return Screen::default() };
        let height = pixels(bounds.size.height);
        Screen {
            top: -state.scroll_y_f64(),
            height,
            end: (state.document_height_f64() - height).max(0.),
            line: state.line_height().map_or(0., pixels),
        }
    }

    /// Coordinates relative to the top of the document. Limit the walk to
    /// the visible range, even on a very long document.
    pub(crate) fn visible_rows(&self, top: f64, height: f64, cx: &App) -> impl DoubleEndedIterator<Item = Range<f64>> {
        let state = self.state.read(cx);
        let map = state.display_map();
        let line = state.line_height().map_or(0., pixels);
        let first = map.display_row_at_y(top.max(0.) / line);
        let last = map.display_row_at_y((top + height).max(0.) / line);
        (first..=last).filter_map(move |row| {
            if map.is_spacer_row(row) {
                return None;
            }
            let y = map.display_row_top(row) * line;
            Some(y..y + f64::from(map.display_row_height(row)) * line)
        })
    }

    pub(crate) fn scroll_screen(&mut self, action: Scroll, cx: &mut Context<Self>) {
        let screen = self.screen(cx);
        if !screen.available(action) || screen.line <= 0. {
            return;
        }
        let rows = self.visible_rows(screen.top, screen.height, cx);
        let target = if matches!(action, Scroll::Down) {
            screen.destination(action, rows.rev())
        } else {
            screen.destination(action, rows)
        };
        self.typewriter.recenter_task = None;
        self.typewriter.manual_position = Some(self.state.read(cx).selected_range());
        self.set_scroll_y(-target, cx);
    }
}
