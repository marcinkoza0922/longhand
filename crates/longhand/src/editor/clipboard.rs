//! Paste into a scene using the clipboard's formatted representation when
//! available. Source, notes, fields and multiple cursors keep GPUI's rules.

use gpui_base::input::{Copy, Cut, Paste};
use gpui_kit::*;
use longhand_core::format::prose;
use longhand_core::import::clipboard;

use super::{SceneEditor, ViewMode};

const INTERNAL: &str = "longhand/markdown";

pub(crate) fn copied(text: String) -> ClipboardItem {
    ClipboardItem::new_string_with_metadata(text, INTERNAL.into())
}

impl SceneEditor {
    pub(super) fn clipboard_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.capture_action(cx.listener(|this, _: &Copy, window, cx| this.copy_prose(false, window, cx)))
            .capture_action(cx.listener(|this, _: &Cut, window, cx| this.copy_prose(true, window, cx)))
            .capture_action(cx.listener(Self::paste_prose))
    }

    fn clipboard_target(&self, window: &Window, cx: &App) -> bool {
        self.formatted_scene() && self.text_focused(window, cx) && self.state.read(cx).selections().len() == 1
    }

    fn copy_prose(&mut self, cut: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.clipboard_target(window, cx) || self.view != ViewMode::Rendered {
            return;
        }
        let state = self.state.read(cx);
        let range = state.selected_range();
        if range.is_empty() || !state.is_copyable() || cut && !state.is_editable() {
            return;
        }
        cx.stop_propagation();
        cx.write_to_clipboard(copied(prose::fragment(&self.text, range.clone())));
        if cut {
            self.apply(prose::replace(&self.text, range, "", None), window, cx);
        }
    }

    pub(super) fn paste_plain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else { return };
        let Some(mut plain) = item.text() else { return };
        if item.metadata().is_some_and(|s| s == INTERNAL) {
            for marker in longhand_core::markdown::concealed(&plain).into_iter().rev() {
                if matches!(marker.kind, longhand_core::markdown::ConcealKind::Marker) {
                    plain.replace_range(marker.range, "");
                }
            }
        }
        let range = self.state.read(cx).selected_range();
        let text = clipboard::prose(&plain, None);
        self.apply(prose::replace(&self.text, range, &text, None), window, cx);
    }

    fn paste_prose(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if !self.clipboard_target(window, cx) || !self.state.read(cx).is_editable() {
            return;
        }
        cx.stop_propagation();
        self.with_clipboard(window, cx, |this, text, window, cx| {
            let range = this.state.read(cx).selected_range();
            let edit = prose::replace(&this.text, range, &text, None);
            this.apply(edit, window, cx);
        });
    }

    /// GPUI exposes plain text. Read the optional HTML flavor off the UI
    /// thread so the clipboard owner (possibly Longhand) can still respond.
    pub(super) fn with_clipboard(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        paste: impl FnOnce(&mut Self, String, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some(item) = cx.read_from_clipboard() else { return };
        let Some(plain) = item.text() else { return };
        if !self.formatted_scene() || item.metadata().is_some_and(|kind| kind == INTERNAL) {
            return paste(self, plain, window, cx);
        }
        // A headless window must never inspect the writer's real clipboard.
        let headless = cx.is_test();
        let mock = item.metadata().and_then(|s| s.strip_prefix("text/html:")).map(str::to_owned);
        let target = self.state.read(cx).selections();
        let (before, view, mode) = (self.text.clone(), self.view, self.modal.mode);
        let read = cx.background_spawn(async move {
            // The platform or owner may only provide plain text.
            let html = if headless {
                mock
            } else {
                arboard::Clipboard::new().and_then(|mut c| c.get().html()).ok()
            };
            clipboard::prose(&plain, html.as_deref())
        });
        cx.spawn_in(window, async move |this, cx| {
            let pasted = read.await;
            // A slow owner must not paste over newer edits or into a
            // selection the writer has since moved.
            this.update_in(cx, |this, window, cx| {
                if this.text_focused(window, cx) && this.text == before && this.view == view
                    && this.modal.mode == mode && target == this.state.read(cx).selections()
                {
                    paste(this, pasted, window, cx);
                }
            }).ok();
        }).detach();
    }
}
