//! Modal editing in the prose editor: the Helix and Vim presets' normal,
//! select and insert modes (`docs/design/ui/keymaps.md`).
//!
//! Keys are bound in the preset keymap files; this module implements the
//! commands they run. The two presets share one model:
//!
//! - **Normal** mode draws a block caret over "the character under the
//!   cursor". Unbound keys type nothing.
//! - **Select** mode (Helix `v`, Vim `v`) extends the selection with every
//!   motion.
//! - **Insert** mode is ordinary typing with a bar caret.
//!
//! A selection's *anchor* and *head* are both characters, and the selection
//! includes both. On the text input it is stored as a plain range with the
//! caret at the head, so the input's own vertical movement (`j`, `k`) keeps
//! working on soft-wrapped lines:
//!
//! - one character: an empty range at it;
//! - head after anchor: `anchor..head`, the block caret covering the head;
//! - head before anchor: `head..anchor + 1 char`, reversed.
//!
//! What differs: in Helix, word motions select the words they move over and
//! `d`, `c` and `y` act on the selection; in Vim, motions move the cursor and
//! `d`, `c` and `y` wait for a motion or text object (`dw`, `cis`).

use std::ops::Range;

use gpui_base::input::CursorShape;
use gpui_kit::*;
use longhand_core::motion::{Motion, Text};

use super::{CONTEXT, ProseEditor, ProseEditorEvent};
use crate::config::{Config, Preset};

actions!(
    modal,
    [
        NormalMode,
        InsertBefore,
        InsertAfter,
        InsertLineStart,
        InsertLineEnd,
        OpenBelow,
        OpenAbove,
        SelectMode,
        Left,
        Right,
        Up,
        Down,
        NextWordStart,
        NextLongWordStart,
        PrevWordStart,
        PrevLongWordStart,
        NextWordEnd,
        NextLongWordEnd,
        NextSentence,
        PrevSentence,
        NextParagraph,
        PrevParagraph,
        LineStart,
        FirstNonBlank,
        LineEnd,
        DocumentStart,
        DocumentEnd,
        FindNext,
        FindPrev,
        TillNext,
        TillPrev,
        ReplaceChar,
        Delete,
        Change,
        Yank,
        DeleteChar,
        CurrentLine,
        SelectLine,
        CollapseSelection,
        SelectAll,
        PasteAfter,
        PasteBefore,
        InnerWord,
        AroundWord,
        InnerLongWord,
        AroundLongWord,
        InnerSentence,
        AroundSentence,
        InnerParagraph,
        AroundParagraph,
        InnerDialogue,
        AroundDialogue,
        InnerLine,
        AroundLine,
        InnerScene,
        AroundScene,
        Count0,
        Count1,
        Count2,
        Count3,
        Count4,
        Count5,
        Count6,
        Count7,
        Count8,
        Count9,
    ]
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Helix,
    Vim,
}

/// The modal flavor of the active keymap preset, if it has one.
pub fn flavor(cx: &App) -> Option<Flavor> {
    match cx.try_global::<Config>().map(|c| c.keymap.preset) {
        Some(Preset::Helix) => Some(Flavor::Helix),
        Some(Preset::Vim) => Some(Flavor::Vim),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    Normal,
    Select,
    #[default]
    Insert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    Delete,
    Change,
    Yank,
}

/// A command waiting for the character it applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    Find { forward: bool, till: bool },
    Replace,
}

#[derive(Default)]
pub(super) struct Modal {
    pub(super) mode: Mode,
    /// A forward motion stores its last character under the block caret.
    /// A range made by dragging the mouse already ends after it.
    forward_motion: Option<Range<usize>>,
    count: Option<usize>,
    operator: Option<Operator>,
    pending: Option<Pending>,
    /// The count given to the pending command.
    pending_count: usize,
    /// The text of the last whole-line yank, so pasting it puts it on lines
    /// of its own.
    linewise_yank: Option<String>,
}

impl Modal {
    pub(super) fn new(mode: Mode) -> Self {
        Self { mode, pending_count: 1, ..Default::default() }
    }

    fn take_count(&mut self) -> usize {
        self.count.take().unwrap_or(1)
    }

    fn reset(&mut self) {
        self.count = None;
        self.operator = None;
        self.pending = None;
    }
}

impl ProseEditor {
    // ---- State ------------------------------------------------------------

    /// The key context: `SceneEditor`, and in a modal preset its mode
    /// (`normal`, `select`, `insert`, `operator` while a Vim operator waits
    /// for a motion, `pending` while a command waits for a character) and
    /// `count` while a count is being typed.
    pub(crate) fn key_context(&self, cx: &App) -> KeyContext {
        let mut context = KeyContext::default();
        context.add(CONTEXT);
        if self.can_draft() {
            context.add("ManuscriptProse");
        }
        if flavor(cx).is_some() {
            let mode = if self.modal.pending.is_some() {
                "pending"
            } else if self.modal.operator.is_some() {
                "operator"
            } else {
                match self.modal.mode {
                    Mode::Normal => "normal",
                    Mode::Select => "select",
                    Mode::Insert => "insert",
                }
            };
            context.set("mode", mode);
            if self.modal.count.is_some() {
                context.add("count");
            }
        }
        context
    }

    /// The mode for the status bar, with any count or operator being typed:
    /// `NORMAL 3d`. `None` outside the modal presets.
    pub fn mode_label(&self, cx: &App) -> Option<String> {
        let flavor = flavor(cx)?;
        let mut label = match (self.modal.mode, flavor) {
            (Mode::Normal, _) => "NORMAL",
            (Mode::Select, Flavor::Helix) => "SELECT",
            (Mode::Select, Flavor::Vim) => "VISUAL",
            (Mode::Insert, _) => "INSERT",
        }
        .to_owned();
        let typed = self.pending_keys();
        if !typed.is_empty() {
            label.push(' ');
            label.push_str(&typed);
        }
        Some(label)
    }

    pub(crate) fn pending_keys(&self) -> String {
        let mut typed = String::new();
        if let Some(count) = self.modal.count {
            typed.push_str(&count.to_string());
        }
        if let Some(op) = self.modal.operator {
            typed.push(match op {
                Operator::Delete => 'd',
                Operator::Change => 'c',
                Operator::Yank => 'y',
            });
        }
        if let Some(pending) = self.modal.pending {
            typed.push(match pending {
                Pending::Find { forward: true, till: false } => 'f',
                Pending::Find { forward: false, till: false } => 'F',
                Pending::Find { forward: true, till: true } => 't',
                Pending::Find { forward: false, till: true } => 'T',
                Pending::Replace => 'r',
            });
        }
        typed
    }

    /// The mode a newly opened document starts in.
    pub(super) fn initial_mode(cx: &App) -> Mode {
        if flavor(cx).is_some() { Mode::Normal } else { Mode::Insert }
    }

    pub(super) fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.modal.mode = mode;
        self.modal.reset();
        self.sync_cursor_shape(cx);
        cx.emit(ProseEditorEvent::SelectionChanged);
        cx.notify();
    }

    pub(super) fn sync_cursor_shape(&self, cx: &mut Context<Self>) {
        let shape = if self.modal.mode == Mode::Insert { CursorShape::Bar } else { CursorShape::Block };
        self.state.update(cx, |state, cx| state.set_cursor_shape(shape, cx));
    }

    /// Follow a change of keymap preset: leaving the modal presets returns
    /// to plain typing.
    pub(super) fn sync_modal(&mut self, cx: &mut Context<Self>) {
        if flavor(cx).is_none() && self.modal.mode != Mode::Insert {
            self.modal.mode = Mode::Insert;
            self.modal.reset();
            self.sync_cursor_shape(cx);
        }
    }

    /// Anchor and head, as characters (see the module docs).
    fn selection_ends(&self, cx: &App) -> (usize, usize) {
        let state = self.state.read(cx);
        let range = state.selected_range();
        if range.is_empty() {
            (range.start, range.start)
        } else if state.is_selection_reversed() {
            (prev_char(&self.text, range.end), range.start)
        } else {
            (range.start, range.end)
        }
    }

    fn select_ends(&mut self, anchor: usize, head: usize, cx: &mut Context<Self>) {
        let (range, reversed) = if head >= anchor {
            (anchor..head, false)
        } else {
            (head..anchor + char_len(&self.text, anchor), true)
        };
        self.modal.forward_motion = (head > anchor).then(|| range.clone());
        self.state.update(cx, |state, cx| state.set_selected_range_with_direction(range, reversed, cx));
    }

    /// A block cursor alone is a caret. In Select mode even one
    /// character is explicit, and a forward selection includes its head.
    pub(crate) fn passage_range(&self, cx: &App) -> Range<usize> {
        let range = self.selection(cx);
        if self.inclusive_selection(cx) { self.selected_span(cx) } else { range }
    }

    /// Keep the input's block cursor *on* the final character after a
    /// formatting edit. Search matches and mouse selections are half-open.
    pub(super) fn formatting_direction(&self, cx: &App) -> Option<bool> {
        let reversed = self.state.read(cx).is_selection_reversed();
        (self.inclusive_selection(cx) || reversed).then_some(reversed)
    }

    fn inclusive_selection(&self, cx: &App) -> bool {
        match self.modal.mode {
            Mode::Select => true,
            Mode::Normal => flavor(cx) == Some(Flavor::Helix)
                && self.modal.forward_motion.as_ref() == Some(&self.selection(cx)),
            Mode::Insert => false,
        }
    }

    pub(super) fn restore_formatting_direction(&mut self, reversed: Option<bool>, cx: &mut Context<Self>) {
        let Some(reversed) = reversed else { return };
        let range = self.selection(cx);
        if reversed {
            // A reversed input selection already includes the head, even
            // for one character selected with Shift+Left in Insert mode.
            self.state.update(cx, |state, cx| state.set_selected_range_with_direction(range, true, cx));
        } else if !range.is_empty() {
            self.select_ends(range.start, prev_char(&self.text, range.end), cx);
        }
    }

    /// The selected text range, including both ends.
    fn selected_span(&self, cx: &App) -> Range<usize> {
        let (anchor, head) = self.selection_ends(cx);
        let (start, end) = (anchor.min(head), anchor.max(head));
        start..end + char_len(&self.text, end)
    }

    /// In Vim's normal mode the cursor rests on a character, not on the end
    /// of a line (unless the line is empty) or of the text.
    fn clamp_cursor(&mut self, cx: &mut Context<Self>) {
        if flavor(cx) != Some(Flavor::Vim) || self.modal.mode != Mode::Normal {
            return;
        }
        let (anchor, head) = self.selection_ends(cx);
        if anchor != head {
            return;
        }
        let at_line_end = matches!(char_at(&self.text, head), Some('\n') | None);
        let line_has_text = head > 0 && !before(&self.text, head).ends_with('\n');
        if at_line_end && line_has_text {
            let to = prev_char(&self.text, head);
            self.select_ends(to, to, cx);
        }
    }

    /// Called when the input's selection changed.
    pub(super) fn modal_selection_changed(&mut self, cx: &mut Context<Self>) {
        if self.modal.forward_motion.as_ref() != Some(&self.selection) {
            self.modal.forward_motion = None;
        }
        self.clamp_cursor(cx);
    }

    fn visible(&self) -> Text<'_> {
        Text::new(&self.text, &self.hidden)
    }

}

fn is_word_motion(motion: Motion) -> bool {
    matches!(
        motion,
        Motion::NextWordStart
            | Motion::NextLongWordStart
            | Motion::PrevWordStart
            | Motion::PrevLongWordStart
            | Motion::NextWordEnd
            | Motion::NextLongWordEnd
    )
}

/// A coarse character class, for Helix's "at the edge of a word" test.
fn char_class(c: Option<char>) -> u8 {
    match c {
        None => 0,
        Some(c) if c.is_whitespace() => 0,
        Some(c) if c.is_alphanumeric() || c == '_' => 2,
        Some(_) => 1,
    }
}

fn is_space_at(text: &str, at: usize) -> bool {
    char_at(text, at).is_none_or(char::is_whitespace)
}

/// The character starting at `at`, if any.
fn char_at(text: &str, at: usize) -> Option<char> {
    text.get(at..).and_then(|t| t.chars().next())
}

/// The text before `at`, which is clamped to the text and moved back to the
/// start of a character, so an offset that doesn't fit can't panic.
fn before(text: &str, at: usize) -> &str {
    text.get(..text.floor_char_boundary(at)).unwrap_or_default()
}

/// The length of the character at `at`, or 0 at the end.
fn char_len(text: &str, at: usize) -> usize {
    char_at(text, at).map_or(0, char::len_utf8)
}

/// Like [`char_len`], but 0 for a line break: appending after the last
/// character of a line stays on the line.
fn char_len_not_newline(text: &str, at: usize) -> usize {
    match char_at(text, at) {
        Some('\n') | None => 0,
        Some(c) => c.len_utf8(),
    }
}

/// The start of the character before `at`, or 0.
fn prev_char(text: &str, at: usize) -> usize {
    before(text, at).char_indices().next_back().map_or(0, |(i, _)| i)
}

fn line_start(text: &str, at: usize) -> usize {
    before(text, at).rfind('\n').map_or(0, |i| i + 1)
}

/// The offset of the line break ending the line at `at`, or the end.
fn line_end(text: &str, at: usize) -> usize {
    let at = text.floor_char_boundary(at);
    text.get(at..).unwrap_or_default().find('\n').map_or(text.len(), |i| at + i)
}

mod keys;
mod modes;
mod motions;
mod operators;
#[cfg(test)]
mod tests;
