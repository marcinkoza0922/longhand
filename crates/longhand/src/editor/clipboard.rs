//! Paste into a document using the clipboard's formatted representation when
//! available. Notes, fields and multiple cursors keep GPUI's rules.

use gpui_base::input::{Copy, Cut, Paste};
use gpui_kit::*;
use longhand_core::format::prose;
use longhand_core::import::clipboard;

use super::ProseEditor;

const INTERNAL: &str = "longhand/markdown:";

/// Extract the displayed words without reading or changing the clipboard.
/// Only complete formatting markers inside the selection are hidden.
pub(super) fn visible_text(text: &str, range: std::ops::Range<usize>, concealed: &[longhand_core::markdown::Concealed]) -> String {
    let mut plain = String::new();
    let mut start = range.start;
    for marker in concealed {
        let r = &marker.range;
        if r.start >= range.end {
            break;
        }
        if r.start >= start && r.end <= range.end
            && matches!(marker.kind, longhand_core::markdown::ConcealKind::Marker)
        {
            plain.push_str(text.get(start..r.start).unwrap_or_default());
            if text.get(r.clone()) == Some(longhand_core::cells::DIVIDER) {
                plain.push('\t');
            }
            start = r.end;
        }
    }
    plain.push_str(text.get(start..range.end).unwrap_or_default());
    plain
}

pub(crate) fn copied(text: String) -> ClipboardItem {
    ClipboardItem::new_string_with_metadata(text, INTERNAL.into())
}

impl ProseEditor {
    /// Snapshot the visible selection for a formatting preview.
    pub(crate) fn formatting_sample(&self, cx: &App) -> String {
        let range = self.state.read(cx).selected_range();
        self.sample_range(range)
    }

    pub(super) fn sample_range(&self, range: std::ops::Range<usize>) -> String {
        if range.is_empty() {
            return String::new();
        }
        let text = if self.has_title_field() {
            visible_text(&self.text, range, &self.concealed)
        } else {
            self.text.get(range).unwrap_or_default().to_owned()
        };
        text.lines().take(2).collect::<Vec<_>>().join("\n").chars().take(160).collect()
    }

    /// Use the document's parsed markers, since a selection can end just
    /// after a hard break or partway through an emphasized phrase.
    pub(super) fn copied_selection(&self, range: std::ops::Range<usize>, source: String) -> ClipboardItem {
        if !self.has_title_field() {
            return copied(source);
        }
        let plain = visible_text(&self.text, range, &self.concealed);
        if plain == source {
            return copied(source);
        }
        ClipboardItem::new_string_with_metadata(plain, format!("{INTERNAL}{source}"))
    }

    pub(super) fn clipboard_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.capture_action(cx.listener(|this, _: &Copy, window, cx| this.copy_prose(false, window, cx)))
            .capture_action(cx.listener(|this, _: &Cut, window, cx| this.copy_prose(true, window, cx)))
            .capture_action(cx.listener(Self::paste_prose))
    }

    fn clipboard_target(&self, window: &Window, cx: &App) -> bool {
        self.has_title_field() && self.text_focused(window, cx) && self.state.read(cx).selections().len() == 1
    }

    fn copy_prose(&mut self, cut: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.clipboard_target(window, cx) {
            return;
        }
        let state = self.state.read(cx);
        let range = state.selected_range();
        if range.is_empty() || !state.is_copyable() || cut && !state.is_editable() {
            return;
        }
        cx.stop_propagation();
        let source = prose::fragment(&self.text, range.clone());
        cx.write_to_clipboard(self.copied_selection(range.clone(), source));
        if cut {
            self.type_edit(prose::replace(&self.text, range, "", None), window, cx);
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
        self.type_edit(prose::replace(&self.text, range, &text, None), window, cx);
    }

    fn paste_prose(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if !self.clipboard_target(window, cx) || !self.state.read(cx).is_editable() {
            return;
        }
        cx.stop_propagation();
        self.with_clipboard(window, cx, |this, text, window, cx| {
            let range = this.state.read(cx).selected_range();
            let edit = prose::replace(&this.text, range, &text, None);
            this.type_edit(edit, window, cx);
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
        if !self.has_title_field() {
            return paste(self, plain, window, cx);
        }
        if let Some(source) = item.metadata().and_then(|s| s.strip_prefix(INTERNAL)) {
            let text = if source.is_empty() { plain } else { source.to_owned() };
            return paste(self, text, window, cx);
        }
        // A headless window must never inspect the writer's real clipboard.
        let headless = cx.is_test();
        let mock = item.metadata().and_then(|s| s.strip_prefix("text/html:")).map(str::to_owned);
        let target = self.state.read(cx).selections();
        let (before, mode) = (self.text.clone(), self.modal.mode);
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
                if this.text_focused(window, cx) && this.text == before
                    && this.modal.mode == mode && target == this.state.read(cx).selections()
                {
                    paste(this, pasted, window, cx);
                }
            }).ok();
        }).detach();
    }
}

#[cfg(test)]
mod visible_text_tests {
    use super::visible_text;

    #[test]
    fn removes_only_complete_markers_in_the_selection() {
        let text = "Dear **Mara**, welcome.";
        let markers = longhand_core::markdown::concealed(text);
        assert_eq!(visible_text(text, 0..text.len(), &markers), "Dear Mara, welcome.");
        assert_eq!(visible_text(text, 7..11, &markers), "Mara");
        assert_eq!(visible_text(text, 6..11, &markers), "*Mara");
    }
}
