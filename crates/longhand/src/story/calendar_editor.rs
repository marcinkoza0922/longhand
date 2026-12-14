//! A calendar's TOML in the code editor (`docs/design.md` §8, "In the app
//! (milestone 6)", "Record sheets"), with what's wrong or a preview beside
//! it. Saved only while it's a valid calendar.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::{Project, Slug};

use super::StoryEvent;

pub const CONTEXT: &str = "CalendarEditor";

pub struct CalendarEditor {
    id: Slug,
    text: String,
    focus: FocusHandle,
}

impl EventEmitter<StoryEvent> for CalendarEditor {}

impl CalendarEditor {
    /// `text` is the calendar file's text; for the built-in Gregorian (no
    /// file), its built-in text, shown read-only.
    pub fn new(id: Slug, text: String, project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = (project, window);
        Self { id, text, focus: cx.focus_handle() }
    }

    pub fn id(&self) -> &Slug {
        &self.id
    }

    /// The text as edited.
    pub fn text(&self, cx: &App) -> String {
        let _ = cx;
        self.text.clone()
    }

    /// Whether the text can be saved: a project calendar whose text parses
    /// and is valid.
    pub fn can_save(&self, cx: &App) -> bool {
        let _ = cx;
        false
    }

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
}

impl Focusable for CalendarEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CalendarEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("calendar-editor")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .p_4()
            .text_color(cx.theme().muted_foreground)
            .child(format!("Calendar {} (milestone 6: not built yet)", self.id))
    }
}
