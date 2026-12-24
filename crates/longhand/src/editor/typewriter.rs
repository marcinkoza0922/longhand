//! Typewriter scrolling and vertical comfort margin
//! (`docs/design/editor/writing-aids.md`): in typewriter mode, the cursor's
//! row stays at the middle of the editor as it moves; outside it, a small
//! comfort margin keeps the active line off the viewport's edge.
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

use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::SceneEditor;
use crate::config::Config;

/// More lines than any viewport has: the engine clamps them to half.
const CENTERING_LINES: usize = 10_000;
/// Lines kept clear above and below the cursor outside typewriter mode.
const COMFORT_LINES: usize = 3;
/// Vertical smooth-scroll duration for typewriter reveals and jumps.
const SMOOTH_SCROLL_DURATION: Duration = Duration::from_millis(100);
/// Wait after a single/double click so a follow-up click hits the same text
/// before typewriter scrolling moves the line to the middle.
pub(super) const RECENTER_DELAY: Duration = Duration::from_millis(350);

/// Typewriter scrolling state kept on [`SceneEditor`].
#[derive(Default)]
pub(super) struct State {
    centered: bool,
    pointer_down: bool,
    recenter_task: Option<Task<()>>,
    applied_surrounding: Option<Option<usize>>,
    applied_smooth: Option<Option<Duration>>,
    smooth_scroll_override: Option<Option<Duration>>,
}

pub(crate) fn enabled(cx: &App) -> bool {
    cx.try_global::<Config>().is_some_and(|config| config.editor.typewriter)
}

fn smooth_scroll_duration(cx: &App) -> Option<Duration> {
    if !cx.has_global::<crate::app::WatchFiles>() {
        return None;
    }
    let normal = cx.theme().motion_tokens().duration_normal;
    if normal.is_zero() { None } else { Some(SMOOTH_SCROLL_DURATION.min(normal)) }
}

impl SceneEditor {
    /// Whether the cursor is being kept at the middle right now.
    pub(crate) fn centering(&self, cx: &App) -> bool {
        enabled(cx) && !self.typewriter.pointer_down && self.typewriter.recenter_task.is_none()
    }

    /// Apply the typewriter / comfort-margin and smooth-scroll settings to
    /// the engine; called on each render.
    pub(super) fn sync_typewriter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let centering = self.centering(cx);
        let waiting = self.typewriter.pointer_down || self.typewriter.recenter_task.is_some();
        let lines = if centering {
            Some(CENTERING_LINES)
        } else if waiting {
            None
        } else {
            Some(COMFORT_LINES)
        };
        let smooth = self.typewriter.smooth_scroll_override.unwrap_or_else(|| smooth_scroll_duration(cx));
        if centering == self.typewriter.centered
            && self.typewriter.applied_surrounding == Some(lines)
            && self.typewriter.applied_smooth == Some(smooth)
        {
            return;
        }
        let became_centered = centering && !self.typewriter.centered;
        self.typewriter.centered = centering;
        self.typewriter.applied_surrounding = Some(lines);
        self.typewriter.applied_smooth = Some(smooth);
        self.state.update(cx, |state, cx| {
            state.set_cursor_surrounding_lines(lines, window, cx);
            state.set_smooth_scroll(smooth);
            if became_centered {
                state.reveal_cursor(cx);
            }
        });
    }

    /// Override smooth scroll duration (used in tests).
    #[cfg(test)]
    pub(crate) fn set_smooth_scroll(&mut self, duration: Option<Duration>, cx: &mut Context<Self>) {
        self.typewriter.smooth_scroll_override = Some(duration);
        self.typewriter.applied_smooth = Some(duration);
        self.state.update(cx, |state, _| state.set_smooth_scroll(duration));
    }

    /// After a selection change: bring the cursor to the middle.
    pub(super) fn typewriter_selection_changed(&mut self, cx: &mut Context<Self>) {
        if self.typewriter.centered {
            self.state.update(cx, |state, cx| state.reveal_cursor(cx));
        }
    }

    pub(super) fn on_typewriter_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left || !enabled(cx) {
            return;
        }
        self.typewriter.recenter_task = None;
        self.typewriter.pointer_down = true;
        self.sync_typewriter(window, cx);
    }

    pub(super) fn on_typewriter_mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left || !self.typewriter.pointer_down {
            return;
        }
        self.typewriter.pointer_down = false;
        if event.click_count >= 3 || !enabled(cx) {
            self.typewriter.recenter_task = None;
            if self.inline {
                cx.emit(super::SceneEditorEvent::SelectionChanged);
            } else {
                self.sync_typewriter(window, cx);
            }
            return;
        }
        self.typewriter.recenter_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(RECENTER_DELAY).await;
            this.update_in(cx, |editor, window, cx| {
                editor.typewriter.recenter_task = None;
                if editor.inline {
                    cx.emit(super::SceneEditorEvent::SelectionChanged);
                } else {
                    editor.sync_typewriter(window, cx);
                }
            })
            .ok();
        }));
    }
}

#[cfg(test)]
mod tests;
