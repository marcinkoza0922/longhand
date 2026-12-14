//! The knowledge matrix (`docs/design.md` §8, "In the app (milestone 6)"):
//! facts × characters, each cell the character's state at the scrubber's
//! position, stepping through the story in reading or story order.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::Project;

use super::StoryEvent;

pub const CONTEXT: &str = "KnowledgeView";

pub struct KnowledgeView {
    focus: FocusHandle,
}

impl EventEmitter<StoryEvent> for KnowledgeView {}

impl KnowledgeView {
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

impl Focusable for KnowledgeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for KnowledgeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("knowledge_view")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .p_4()
            .text_color(cx.theme().muted_foreground)
            .child("Knowledge (milestone 6: not built yet)")
    }
}
