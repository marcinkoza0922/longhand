//! The timeline view (`docs/design.md` §8, "In the app (milestone 6)"):
//! time runs down the page, one row per event or dated scene, in story or
//! reading order, with lanes by POV or thread, gaps between rows, fuzzy
//! times as bars, and the "Both" layout that joins each scene's place in
//! story order to its place in reading order.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::Project;

use super::StoryEvent;

pub const CONTEXT: &str = "TimelineView";

pub struct TimelineView {
    focus: FocusHandle,
}

impl EventEmitter<StoryEvent> for TimelineView {}

impl TimelineView {
    pub fn new(project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = (project, window);
        Self { focus: cx.focus_handle() }
    }

    /// The project changed (a record, a scene, the bible, an external
    /// change): show it as it is now, keeping the selection if it still
    /// exists.
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        let _ = project;
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// Modes to remember between sessions (kept in UI state).
    pub fn view_state(&self) -> toml::Table {
        toml::Table::new()
    }

    /// Restore what [`Self::view_state`] saved; unknown or stale values
    /// are ignored.
    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        let _ = state;
        cx.notify();
    }
}

impl Focusable for TimelineView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TimelineView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("timeline_view")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .p_4()
            .text_color(cx.theme().muted_foreground)
            .child("Timeline (milestone 6: not built yet)")
    }
}
