//! Copy is the only command on a selected passage in Reading mode.

use gpui_kit::component::{input::Copy, native_menu::NativeMenu};
use gpui_kit::*;

use super::Workspace;

impl Workspace {
    pub(super) fn copy_reading_selection(&self, cx: &mut App) {
        let Some(session) = &self.reading_mode else { return };
        let Some(range) = session.range() else { return };
        let Ok((scene, range)) = session.content.anchor(range) else { return };
        if let Some(text) = session.content.sources.get(&scene).and_then(|s| s.get(range)) {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        }
    }

    pub(super) fn show_reading_context_menu(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
        if self.reading_mode.as_ref().is_some_and(|s| s.range().is_some()) {
            NativeMenu::new().menu("Copy", Box::new(Copy)).show(position, window, cx);
        }
    }
}
