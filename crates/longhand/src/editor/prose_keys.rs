//! Keys that behave as in a word processor, not a code editor.
//!
//! The prose editor runs on GPUI Kit's code-editor mode (`EditorState`), whose
//! own key handling is meant for code. Where that is wrong for prose, the
//! Standard keymap (`keymaps/standard.toml`, `SceneEditor > Input`) binds the
//! key to one of these actions instead:
//!
//! - **Home and End** go to the start and end of the paragraph (the logical
//!   line), in one press, as the textarea did. The code editor's go to the
//!   start and end of the wrapped row first.
//! - **Enter** starts a paragraph in formatted scenes. Shift+Enter
//!   inserts a line break. The code editor's copies the
//!   line's leading whitespace onto the new line.
//! - **Tab, Shift+Tab, Ctrl+] and Ctrl+[** do nothing. The code editor's
//!   indent and outdent lines, and four spaces or a tab at the start of a
//!   line make a Markdown code block.
//!
//! Each handler acts only when the editor's own text has focus. Otherwise
//! (the search panel's fields are inputs inside the editor too) it
//! propagates, and GPUI tries the key's next binding: the input's own.
//!
//! The modal keymaps' line motions (`0`, `^`, `$`, `gh`, `gs`, `gl`, `I`,
//! `A`) work on logical lines already (`longhand_core::motion`); in insert
//! mode, Home, End, Enter and Tab come here.

use gpui_kit::*;

use super::SceneEditor;

actions!(
    prose,
    [
        /// Move every cursor to the start of its paragraph.
        LineStart,
        /// Move every cursor to the end of its paragraph.
        LineEnd,
        /// Extend every selection to the start of its paragraph.
        SelectToLineStart,
        /// Extend every selection to the end of its paragraph.
        SelectToLineEnd,
        /// Insert a line break, without indentation.
        Newline,
        /// Start a paragraph when writing a scene in a formatted view.
        Paragraph,
        /// Swallow a key that would indent or outdent.
        NoIndent,
    ]
);

/// Where the line containing `at` starts.
fn line_start(text: &str, at: usize) -> usize {
    text.get(..text.floor_char_boundary(at)).unwrap_or_default().rfind('\n').map_or(0, |i| i + 1)
}

/// Where the line containing `at` ends (at its line break, or the end).
fn line_end(text: &str, at: usize) -> usize {
    let at = text.floor_char_boundary(at);
    text.get(at..).unwrap_or_default().find('\n').map_or(text.len(), |i| at + i)
}

impl SceneEditor {
    pub(super) fn formatted_scene(&self) -> bool {
        self.title.is_some() && self.view != super::ViewMode::Source
    }

    pub(super) fn sync_prose_edits(&self, cx: &mut Context<Self>) {
        let enabled = self.formatted_scene();
        let hidden = self.view == super::ViewMode::Rendered;
        self.state.update(cx, |state, _| {
            if !enabled {
                state.set_interactive_edit(None);
            } else if hidden {
                state.set_interactive_edit(Some(|text, range, insert, backward| {
                    let edit = longhand_core::format::prose::replace(text, range, insert, backward);
                    (edit.range, edit.text, edit.selection.start)
                }));
            } else {
                // Live preview exposes delimiters for direct editing.
                state.set_interactive_edit(Some(|text, range, insert, _| {
                    if insert.contains("\n\n") {
                        let edit = longhand_core::format::prose::replace(text, range, insert, None);
                        (edit.range, edit.text, edit.selection.start)
                    } else {
                        let end = range.start + insert.len();
                        (range, insert.to_owned(), end)
                    }
                }));
            }
        });
    }

    /// Whether the editor's text, rather than an input inside the editor
    /// (the search panel), has focus.
    pub(crate) fn text_focused(&self, window: &Window, cx: &App) -> bool {
        self.state.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Move or extend every selection's head to `to(text, head)`.
    fn move_heads(&mut self, extend: bool, to: fn(&str, usize) -> usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.text_focused(window, cx) {
            cx.propagate();
            return;
        }
        self.state.update(cx, |state, cx| {
            let text = state.text().to_string();
            let selections = state
                .selections()
                .into_iter()
                .map(|(range, reversed)| {
                    let (anchor, head) = if reversed { (range.end, range.start) } else { (range.start, range.end) };
                    let head = to(&text, head.min(text.len()));
                    if !extend {
                        (head..head, false)
                    } else if head < anchor {
                        (head..anchor, true)
                    } else {
                        (anchor..head, false)
                    }
                })
                .collect();
            state.set_selections(selections, cx);
        });
    }

    fn on_line_start(&mut self, _: &LineStart, window: &mut Window, cx: &mut Context<Self>) {
        self.move_heads(false, line_start, window, cx);
    }

    fn on_line_end(&mut self, _: &LineEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.move_heads(false, line_end, window, cx);
    }

    fn on_select_to_line_start(&mut self, _: &SelectToLineStart, window: &mut Window, cx: &mut Context<Self>) {
        self.move_heads(true, line_start, window, cx);
    }

    fn on_select_to_line_end(&mut self, _: &SelectToLineEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.move_heads(true, line_end, window, cx);
    }

    /// A line break typed like any other character: at every cursor,
    /// replacing any selection, coalescing in the undo history with the
    /// typing around it.
    fn on_paragraph(&mut self, _: &Paragraph, window: &mut Window, cx: &mut Context<Self>) {
        self.insert_break("\n\n", window, cx);
    }

    fn on_newline(&mut self, _: &Newline, window: &mut Window, cx: &mut Context<Self>) {
        self.insert_break("\\\n", window, cx);
    }

    fn insert_break(&mut self, formatted: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.text_focused(window, cx) {
            cx.propagate();
            return;
        }
        let text = if self.formatted_scene() { formatted } else { "\n" };
        self.state.update(cx, |state, cx| state.replace_text_in_range(None, text, window, cx));
    }

    fn on_no_indent(&mut self, _: &NoIndent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.text_focused(window, cx) {
            cx.propagate();
        }
    }

    /// Handlers for this module's actions.
    pub(super) fn prose_key_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div.on_action(cx.listener(Self::on_line_start))
            .on_action(cx.listener(Self::on_line_end))
            .on_action(cx.listener(Self::on_select_to_line_start))
            .on_action(cx.listener(Self::on_select_to_line_end))
            .on_action(cx.listener(Self::on_newline))
            .on_action(cx.listener(Self::on_paragraph))
            .on_action(cx.listener(Self::on_no_indent))
    }
}

#[cfg(test)]
pub(super) mod tests;
