//! Typewriter scrolling (`docs/design/editor/writing-aids.md`): the cursor's
//! row stays at the middle of the editor as it moves.
//!
//! The engine keeps `cursor_surrounding_lines` clear around the cursor when
//! it reveals it; asking for more lines than fit, it clamps them to half
//! the viewport, which puts the cursor's row in the middle. Typing and the
//! arrow keys reveal that way; programmatic moves (modal motions, jumps,
//! prose keys) only scroll as far as they must, so the editor reveals the
//! cursor again after any selection change (`reveal_cursor`, vendored).
//! The engine leaves room below the last line (half the viewport), so the
//! end of a scene reaches the middle too.
//!
//! Scrolling with the wheel moves nothing: the writer can look away, and
//! the next cursor move brings the cursor back to the middle. While the
//! left button is down in the text, the editor reveals as usual (so a drag
//! selects what is under the pointer and not what moved there), and
//! centers the cursor when the button is released.

use gpui_kit::*;

use super::SceneEditor;
use crate::config::Config;

/// More lines than any viewport has: the engine clamps them to half.
const CENTERING_LINES: usize = 10_000;

fn enabled(cx: &App) -> bool {
    cx.try_global::<Config>().is_some_and(|config| config.editor.typewriter)
}

impl SceneEditor {
    /// Whether the cursor is being kept at the middle right now.
    fn centering(&self, cx: &App) -> bool {
        enabled(cx) && !self.pointer_down
    }

    /// Apply the setting to the engine; called on each render.
    pub(super) fn sync_typewriter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let centering = self.centering(cx);
        if centering == self.centered {
            return;
        }
        self.centered = centering;
        let lines = centering.then_some(CENTERING_LINES);
        self.state.update(cx, |state, cx| {
            state.set_cursor_surrounding_lines(lines, window, cx);
            if centering {
                state.reveal_cursor(cx);
            }
        });
    }

    /// After a selection change: bring the cursor to the middle.
    pub(super) fn typewriter_selection_changed(&mut self, cx: &mut Context<Self>) {
        if self.centered {
            self.state.update(cx, |state, cx| state.reveal_cursor(cx));
        }
    }

    pub(super) fn on_typewriter_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left || !enabled(cx) {
            return;
        }
        self.pointer_down = true;
        self.sync_typewriter(window, cx);
    }

    pub(super) fn on_typewriter_mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left || !self.pointer_down {
            return;
        }
        self.pointer_down = false;
        self.sync_typewriter(window, cx);
    }
}

#[cfg(test)]
mod tests;
