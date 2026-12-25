//! Flat context menu for Review mode (right-click and Menu / Shift+F10).
//! No nested submenus: review-pass actions live directly here.

use gpui_kit::component::native_menu::NativeMenu;
use gpui_kit::*;

use super::Workspace;
use crate::editor::highlight::{ChooseHighlightColor, SetHighlightColor, ToggleHighlight, ToggleHighlighter};
use gpui_kit::component::input::{Undo, Redo};
use crate::editor::annotations::{AddComment, AddSuggestion};
use crate::workspace::{AddToFinding, NewFinding};

actions!(
    review_mode,
    [
        /// Copy the selected passage text.
        CopySelection,
        /// Open the selected passage (or visible scene) for editing.
        EditPassage,
    ]
);

impl Workspace {
    pub(super) fn review_context_menu_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(|this, _: &CopySelection, _, cx| this.copy_review_selection(cx)))
            .capture_any_mouse_up(cx.listener(Self::finish_review_stroke))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_review_stroke))
            .on_action(cx.listener(|this, _: &ToggleHighlighter, _, cx| this.toggle_review_highlighter(cx)))
            .on_action(cx.listener(|this, _: &ToggleHighlight, _, cx| this.review_mode_highlight(None, cx)))
            .on_action(cx.listener(|this, a: &SetHighlightColor, _, cx| this.apply_review_color(a.0, cx)))
            .on_action(cx.listener(|this, _: &ChooseHighlightColor, w, cx| this.review_highlight_color(w, cx)))
            .on_action(cx.listener(|this, _: &Undo, _, cx| this.replay_highlight(true, cx)))
            .on_action(cx.listener(|this, _: &Redo, _, cx| this.replay_highlight(false, cx)))
            .on_action(cx.listener(|this, _: &EditPassage, window, cx| this.edit_passage(None, window, cx)))
    }

    fn copy_review_selection(&self, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let Ok((scene, range)) = session.selected_target() else { return };
        if let Some(text) = session.content.sources.get(&scene).and_then(|s| s.get(range)) {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        }
    }

    pub(super) fn show_review_context_menu(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let Some(session) = &self.review_mode.open else { return };
        let target = session.selected_target().ok();
        let mut menu = NativeMenu::new();
        if target.is_some() {
            let highlight_label = if session.selected_highlight().is_some() {
                "Remove highlight"
            } else {
                "Highlight"
            };
            menu = menu
                .menu("Copy", Box::new(CopySelection))
                .separator()
                .menu("Add comment…", Box::new(AddComment))
                .menu("Suggest a replacement…", Box::new(AddSuggestion))
                .menu(highlight_label, Box::new(ToggleHighlight))
                .menu("Highlight color…", Box::new(ChooseHighlightColor))
                .separator()
                .menu("New finding from selection…", Box::new(NewFinding))
                .menu("Add selection to finding…", Box::new(AddToFinding))
                .separator()
                .menu("Edit passage", Box::new(EditPassage));
        } else {
            menu = menu.menu("Edit passage", Box::new(EditPassage));
        }
        menu.show(position, window, cx);
    }
}
