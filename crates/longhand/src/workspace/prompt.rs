//! The text box of a prompt dialog (`Workspace::prompt`, `prompt_text`):
//! one line, or several (a comment, a reply, a suggestion).

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::*;

use super::Workspace;

/// What a prompt does with the text: an error for the status bar, or `Ok`.
pub(super) type Submit = Rc<dyn Fn(&mut Workspace, String, &mut Window, &mut Context<Workspace>) -> Result<(), String>>;

#[derive(Clone)]
pub(super) enum PromptBox {
    Line(Entity<InputState>),
    /// Enter starts a new line; Ctrl+Enter submits.
    Text(Entity<TextareaState>),
}

impl PromptBox {
    pub(super) fn value(&self, cx: &App) -> String {
        match self {
            Self::Line(input) => input.read(cx).value().to_string(),
            Self::Text(input) => input.read(cx).value().to_string(),
        }
    }

    pub(super) fn select_all(&self, cx: &mut App) {
        match self {
            Self::Line(input) => input.update(cx, |input, cx| input.set_selected_range(0..input.text().len(), cx)),
            Self::Text(input) => input.update(cx, |input, cx| input.set_selected_range(0..input.text().len(), cx)),
        }
    }

    pub(super) fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            Self::Line(input) => input.read(cx).focus_handle(cx),
            Self::Text(input) => input.read(cx).focus_handle(cx),
        }
    }

    pub(super) fn element(&self) -> AnyElement {
        match self {
            Self::Line(input) => Input::new(input).into_any_element(),
            Self::Text(input) => Textarea::new(input).into_any_element(),
        }
    }
}
