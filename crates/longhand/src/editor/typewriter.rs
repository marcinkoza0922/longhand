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
//! end of a document reaches the middle too.
//!
//! Scrolling with the wheel moves nothing: the writer can look away, and
//! the next cursor move brings the cursor back to the middle. While the
//! left button is down in the text (or briefly after a single/double click
//! while waiting for a follow-up click), the editor uses zero surrounding
//! margin and suspends smooth scrolling so multi-clicks and drags highlight
//! what is under the pointer first, and only then glides the row to the
//! middle.

use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::ProseEditor;
use crate::config::Config;

/// More lines than any viewport has: the engine clamps them to half.
const CENTERING_LINES: usize = 10_000;
/// Lines kept clear above and below the cursor outside typewriter mode.
const COMFORT_LINES: usize = 3;
/// Vertical smooth-scroll duration for typewriter reveals and jumps.
const SMOOTH_SCROLL_DURATION: Duration = Duration::from_millis(100);
/// Wait after a single click so a follow-up double-click hits the same text
/// before typewriter scrolling moves the line to the middle, without making
/// single clicks feel sluggish.
pub(super) const SINGLE_CLICK_RECENTER_DELAY: Duration = Duration::from_millis(250);
/// Wait after a double click so the highlighted word settles and a follow-up
/// triple-click hits the same text before typewriter scrolling moves it.
pub(super) const DOUBLE_CLICK_RECENTER_DELAY: Duration = Duration::from_millis(500);
/// Same distance threshold GPUI uses to tell a drag from a multi-click.
const CLICK_DRAG_THRESHOLD: Pixels = px(5.0);

/// Typewriter scrolling state kept on [`ProseEditor`].
#[derive(Default)]
pub(super) struct State {
    centered: bool,
    pointer_down: bool,
    down_click_count: usize,
    down_position: Option<Point<Pixels>>,
    pub(super) recenter_task: Option<Task<()>>,
    /// The selection when the viewport was explicitly positioned. A queued
    /// notification for that selection must not undo the scroll.
    pub(super) manual_position: Option<std::ops::Range<usize>>,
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

impl ProseEditor {
    /// Whether the cursor is being kept at the middle right now.
    pub(crate) fn centering(&self, cx: &App) -> bool {
        enabled(cx) && !self.typewriter.pointer_down && self.typewriter.recenter_task.is_none()
    }

    /// Apply the typewriter / comfort-margin and smooth-scroll settings to
    /// the engine; called on each render.
    pub(super) fn sync_typewriter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_typewriter_inner(true, window, cx);
    }

    fn sync_typewriter_inner(&mut self, reveal: bool, window: &mut Window, cx: &mut Context<Self>) {
        let centering = self.centering(cx);
        let waiting = self.typewriter.pointer_down || self.typewriter.recenter_task.is_some();
        // `Some(0)` (not `None`, which falls back to `BOTTOM_MARGIN_ROWS`) keeps
        // clicks and multi-clicks near the viewport edges from jumping the text
        // before the highlight settles.
        let lines = if centering {
            Some(CENTERING_LINES)
        } else if waiting {
            Some(0)
        } else {
            Some(COMFORT_LINES)
        };
        // Suspend smooth scroll while clicking/waiting so an in-flight glide
        // freezes immediately under the pointer and resumes on recenter.
        // Repeated modal steps can arrive faster than a glide completes.
        // Keep the block cursor on screen on the very frame it moves.
        let smooth = if waiting || (!centering && self.modal.mode != super::modal::Mode::Insert) {
            None
        } else {
            self.typewriter.smooth_scroll_override.unwrap_or_else(|| smooth_scroll_duration(cx))
        };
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
            if became_centered && reveal && self.typewriter.manual_position.is_none() {
                state.reveal_cursor(cx);
            }
        });
    }

    /// Override smooth scroll duration (used in tests).
    #[cfg(test)]
    pub(crate) fn set_smooth_scroll(&mut self, duration: Option<Duration>, cx: &mut Context<Self>) {
        self.typewriter.smooth_scroll_override = Some(duration);
        cx.notify();
    }

    /// Follow the block cursor and center the active row in typewriter mode.
    /// If a click-wait is pending while the mouse button is up, any selection
    /// change came from the keyboard or a command, so end the wait at once.
    pub(super) fn typewriter_selection_changed(&mut self, cx: &mut Context<Self>) {
        if self.typewriter.manual_position.take().as_ref() == Some(&self.selection) {
            return;
        }
        if !self.typewriter.pointer_down && self.typewriter.recenter_task.is_some() {
            self.typewriter.recenter_task = None;
            if self.inline {
                cx.emit(super::ProseEditorEvent::SelectionChanged);
            } else {
                cx.notify();
            }
            return;
        }
        let block = self.modal.mode != super::modal::Mode::Insert;
        if self.typewriter.centered || (block && !self.inline && !self.typewriter.pointer_down) {
            self.state.update(cx, |state, cx| state.reveal_cursor(cx));
        }
    }

    /// End any pending click-wait as soon as the writer presses a key, so typing
    /// or keyboard motion centers right away instead of lagging behind the timer.
    pub(super) fn on_typewriter_key_down(&mut self, _: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.typewriter.pointer_down && self.typewriter.recenter_task.is_some() {
            self.typewriter.recenter_task = None;
            if self.inline {
                cx.emit(super::ProseEditorEvent::SelectionChanged);
            } else {
                self.sync_typewriter(window, cx);
            }
        }
    }

    /// Scrolling away with the wheel during the click-wait cancels the pending
    /// recenter without pulling the viewport back.
    pub(super) fn on_typewriter_scroll(&mut self, _: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.typewriter.pointer_down && self.typewriter.recenter_task.is_some() {
            self.typewriter.recenter_task = None;
            if !self.inline {
                self.sync_typewriter_inner(false, window, cx);
            }
        }
    }

    pub(super) fn on_typewriter_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left || !enabled(cx) {
            return;
        }
        self.typewriter.recenter_task = None;
        self.typewriter.pointer_down = true;
        self.typewriter.down_click_count = event.click_count;
        self.typewriter.down_position = Some(event.position);
        if !self.inline {
            self.sync_typewriter(window, cx);
        }
    }

    pub(super) fn on_typewriter_mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left || !self.typewriter.pointer_down {
            return;
        }
        self.typewriter.pointer_down = false;
        let click_count = event.click_count.max(self.typewriter.down_click_count);
        self.typewriter.down_click_count = 0;
        let dragged = self.typewriter.down_position.take().is_some_and(|start| {
            (event.position.x - start.x).abs() > CLICK_DRAG_THRESHOLD
                || (event.position.y - start.y).abs() > CLICK_DRAG_THRESHOLD
        });
        let selected = !self.state.read(cx).selected_range().is_empty();
        if !enabled(cx) || click_count >= 3 || dragged || (click_count == 1 && selected) {
            self.typewriter.recenter_task = None;
            if self.inline {
                cx.emit(super::ProseEditorEvent::SelectionChanged);
            } else {
                self.sync_typewriter(window, cx);
            }
            return;
        }
        let delay = if click_count == 2 {
            DOUBLE_CLICK_RECENTER_DELAY
        } else {
            SINGLE_CLICK_RECENTER_DELAY
        };
        let scroll_before = self.scroll_y(cx);
        self.typewriter.recenter_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update_in(cx, |editor, window, cx| {
                editor.typewriter.recenter_task = None;
                if editor.inline {
                    cx.emit(super::ProseEditorEvent::SelectionChanged);
                } else {
                    let scrolled_away = (editor.scroll_y(cx) - scroll_before).abs() > 1.0;
                    editor.sync_typewriter_inner(!scrolled_away, window, cx);
                }
            })
            .ok(); // view may have been dropped while waiting
        }));
    }
}

#[cfg(test)]
mod tests;
