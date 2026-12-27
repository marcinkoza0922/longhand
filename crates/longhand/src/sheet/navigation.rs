//! Scroll the outer sheet independently of its focused field.

use super::EntitySheet;
use gpui_kit::*;

impl EntitySheet {
    pub(crate) fn go_to_beginning(&mut self, cx: &mut Context<Self>) {
        self.scroll_visit += 1;
        self.scroll_to_caret = false;
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    pub(crate) fn screen(&self, cx: &App) -> crate::navigation::Screen {
        use crate::navigation::{Screen, line_height, pixels};
        Screen {
            top: -pixels(self.scroll.offset().y),
            height: pixels(self.scroll.bounds().size.height),
            end: pixels(self.scroll.max_offset().y).max(0.),
            line: line_height(cx),
        }
    }

    pub(crate) fn scroll_screen(&mut self, action: crate::navigation::Scroll, cx: &mut Context<Self>) {
        let screen = self.screen(cx);
        if screen.available(action) {
            self.scroll_visit += 1;
            self.scroll_to_caret = false;
            let y = screen.destination(action, std::iter::empty());
            self.scroll.set_offset(point(px(0.), -crate::navigation::offset(y)));
            cx.notify();
        }
    }
}
