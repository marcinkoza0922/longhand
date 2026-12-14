//! Modal editing in the scene editor: the Helix and Vim presets' normal,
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
use longhand_core::format::Edit;
use longhand_core::motion::{self, Motion, Object, Text};

use super::{CONTEXT, SceneEditor, SceneEditorEvent};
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

impl SceneEditor {
    // ---- State ------------------------------------------------------------

    /// The key context: `SceneEditor`, and in a modal preset its mode
    /// (`normal`, `select`, `insert`, `operator` while a Vim operator waits
    /// for a motion, `pending` while a command waits for a character) and
    /// `count` while a count is being typed.
    pub(super) fn key_context(&self, cx: &App) -> KeyContext {
        let mut context = KeyContext::default();
        context.add(CONTEXT);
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
        if !typed.is_empty() {
            label.push(' ');
            label.push_str(&typed);
        }
        Some(label)
    }

    /// The mode a newly opened scene starts in.
    pub(super) fn initial_mode(cx: &App) -> Mode {
        if flavor(cx).is_some() { Mode::Normal } else { Mode::Insert }
    }

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.modal.mode = mode;
        self.modal.reset();
        self.sync_cursor_shape(cx);
        cx.emit(SceneEditorEvent::SelectionChanged);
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
        self.state.update(cx, |state, cx| state.set_selected_range_with_direction(range, reversed, cx));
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
        let at_line_end = matches!(self.text[head..].chars().next(), Some('\n') | None);
        let line_has_text = head > 0 && !self.text[..head].ends_with('\n');
        if at_line_end && line_has_text {
            let to = prev_char(&self.text, head);
            self.select_ends(to, to, cx);
        }
    }

    /// Called when the input's selection changed.
    pub(super) fn modal_selection_changed(&mut self, cx: &mut Context<Self>) {
        self.clamp_cursor(cx);
    }

    fn visible(&self) -> Text<'_> {
        Text::new(&self.text, &self.hidden)
    }

    // ---- Keys ---------------------------------------------------------------

    /// Runs before the text input sees a key that no binding took: outside
    /// insert mode, keys don't type, and a pending command takes its
    /// character.
    pub(super) fn on_modal_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if flavor(cx).is_none() || self.modal.mode == Mode::Insert {
            return;
        }
        let keystroke = &event.keystroke;
        if let Some(pending) = self.modal.pending.take() {
            cx.stop_propagation();
            let typed = keystroke.key_char.as_deref().and_then(|s| {
                let mut chars = s.chars();
                chars.next().filter(|_| chars.next().is_none())
            });
            if let Some(c) = typed {
                self.pending_char(pending, c, window, cx);
            }
            cx.notify();
            return;
        }
        let modifiers = &keystroke.modifiers;
        if keystroke.key_char.is_some() && !modifiers.control && !modifiers.alt && !modifiers.platform {
            cx.stop_propagation();
        }
    }

    fn pending_char(&mut self, pending: Pending, c: char, window: &mut Window, cx: &mut Context<Self>) {
        let count = std::mem::replace(&mut self.modal.pending_count, 1);
        match pending {
            Pending::Find { forward, till } => {
                let (_, head) = self.selection_ends(cx);
                let Some(target) = motion::find(&self.visible(), head, c, forward, till, count) else {
                    self.modal.operator = None;
                    return;
                };
                // f and t include the character they land on.
                self.move_to(head, target, true, window, cx);
            }
            Pending::Replace => {
                let span = match self.modal.mode {
                    Mode::Select => self.selected_span(cx),
                    _ if flavor(cx) == Some(Flavor::Helix) => self.selected_span(cx),
                    _ => {
                        // Vim: `count` characters from the cursor, on this line.
                        let (_, head) = self.selection_ends(cx);
                        let mut end = head;
                        for _ in 0..count {
                            match self.text[end..].chars().next() {
                                Some(c) if c != '\n' => end += c.len_utf8(),
                                _ => break,
                            }
                        }
                        head..end
                    }
                };
                let replaced: String =
                    self.text[span.clone()].chars().map(|old| if old == '\n' { old } else { c }).collect();
                let start = span.start;
                self.apply(Edit { range: span, text: replaced, selection: start..start }, window, cx);
                self.set_mode(Mode::Normal, cx);
                self.select_ends(start, start, cx);
            }
        }
    }

    // ---- Motions ----------------------------------------------------------

    fn on_motion(&mut self, motion: Motion, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.modal.take_count();
        let (anchor, head) = self.selection_ends(cx);
        let flavor = flavor(cx);
        if let Some(op) = self.modal.operator {
            // `cw` changes to the end of the word, as `ce` does.
            let motion = match motion {
                Motion::NextWordStart if op == Operator::Change && !is_space_at(&self.text, head) => {
                    Motion::NextWordEnd
                }
                Motion::NextLongWordStart if op == Operator::Change && !is_space_at(&self.text, head) => {
                    Motion::NextLongWordEnd
                }
                m => m,
            };
            let target = motion::apply(&self.visible(), head, motion, count);
            return self.move_to(head, target, motion.inclusive(), window, cx);
        }
        let helix_words = flavor == Some(Flavor::Helix) && self.modal.mode == Mode::Normal && is_word_motion(motion);
        if helix_words {
            let (anchor, head) = self.helix_word_selection(head, motion, count);
            self.select_ends(anchor, head, cx);
        } else {
            let target = motion::apply(&self.visible(), head, motion, count);
            self.move_to_with_anchor(anchor, target, cx);
        }
    }

    /// Move the head to `target`: extend in select mode, apply a waiting
    /// operator, or just move.
    fn move_to(&mut self, head: usize, target: usize, inclusive: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(op) = self.modal.operator.take() {
            let (start, end) = (head.min(target), head.max(target));
            let end = if inclusive { end + char_len(&self.text, end) } else { end };
            return self.operate(op, start..end, false, window, cx);
        }
        let (anchor, _) = self.selection_ends(cx);
        self.move_to_with_anchor(anchor, target, cx);
    }

    fn move_to_with_anchor(&mut self, anchor: usize, target: usize, cx: &mut Context<Self>) {
        if self.modal.mode == Mode::Select {
            self.select_ends(anchor, target, cx);
        } else {
            self.select_ends(target, target, cx);
            self.clamp_cursor(cx);
        }
    }

    /// Helix's word motions select the text they cross: `w` selects the word
    /// and the space after it, `e` the word (and space before it), `b` back
    /// to the word's start. Starting at the edge of a word, they start from
    /// the next character, so pressing `w` again selects the next word.
    fn helix_word_selection(&self, head: usize, motion: Motion, count: usize) -> (usize, usize) {
        let text = self.visible();
        let class = |at: usize| char_class(self.text[at..].chars().next());
        let (mut anchor, mut head) = (head, head);
        for _ in 0..count.max(1) {
            match motion {
                Motion::PrevWordStart | Motion::PrevLongWordStart => {
                    let prev = prev_char(&self.text, head);
                    let start = if head > 0 && class(prev) != class(head) { prev } else { head };
                    anchor = start;
                    head = motion::apply(&text, start + char_len(&self.text, start), motion, 1);
                }
                _ => {
                    let next = head + char_len(&self.text, head);
                    let start = if next < self.text.len() && class(next) != class(head) { next } else { head };
                    let target = motion::apply(&text, start, motion, 1);
                    anchor = start;
                    head = match motion {
                        Motion::NextWordEnd | Motion::NextLongWordEnd => target,
                        // Up to the character before the next word.
                        _ if target > start => prev_char(&self.text, target),
                        _ => start,
                    };
                }
            }
        }
        (anchor, head)
    }

    /// `j` and `k`: by displayed line, using the text input's own movement
    /// so wrapped lines and the column are handled; whole lines for an
    /// operator (`dj`).
    fn on_vertical(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.modal.take_count();
        let (_, head) = self.selection_ends(cx);
        if let Some(op) = self.modal.operator.take() {
            let range = motion::lines(&self.visible(), head, count, down);
            return self.operate(op, range, true, window, cx);
        }
        let name = match (self.modal.mode, down) {
            (Mode::Select, true) => "input::SelectDown",
            (Mode::Select, false) => "input::SelectUp",
            (_, true) => "input::MoveDown",
            (_, false) => "input::MoveUp",
        };
        if self.modal.mode != Mode::Select {
            // Move from the head, not from wherever a selection ends.
            self.select_ends(head, head, cx);
        }
        if let Ok(action) = cx.build_action(name, None) {
            for _ in 0..count {
                window.dispatch_action(action.boxed_clone(), cx);
            }
        }
    }

    fn on_find(&mut self, forward: bool, till: bool, cx: &mut Context<Self>) {
        self.modal.pending_count = self.modal.take_count();
        self.modal.pending = Some(Pending::Find { forward, till });
        cx.notify();
    }

    // ---- Modes ------------------------------------------------------------

    fn on_normal_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = window;
        let (anchor, head) = self.selection_ends(cx);
        let flavor = flavor(cx);
        match self.modal.mode {
            Mode::Insert => {
                // Vim steps back onto the last character typed.
                let cursor = self.state.read(cx).cursor();
                let to = if flavor == Some(Flavor::Vim) && cursor > 0 && !self.text[..cursor].ends_with('\n') {
                    prev_char(&self.text, cursor)
                } else {
                    cursor
                };
                self.set_mode(Mode::Normal, cx);
                self.select_ends(to, to, cx);
            }
            Mode::Select => {
                self.set_mode(Mode::Normal, cx);
                // Helix keeps the selection; Vim drops it.
                if flavor == Some(Flavor::Vim) {
                    self.select_ends(head, head, cx);
                } else {
                    self.select_ends(anchor, head, cx);
                }
            }
            Mode::Normal => self.set_mode(Mode::Normal, cx),
        }
        self.clamp_cursor(cx);
    }

    fn enter_insert(&mut self, at: usize, cx: &mut Context<Self>) {
        self.set_mode(Mode::Insert, cx);
        self.state.update(cx, |state, cx| state.set_selected_range(at..at, cx));
    }

    fn on_insert(&mut self, after: bool, cx: &mut Context<Self>) {
        let span = self.selected_span(cx);
        let (_, head) = self.selection_ends(cx);
        let at = match (flavor(cx), after) {
            (Some(Flavor::Vim), false) => head,
            (Some(Flavor::Vim), true) => head + char_len_not_newline(&self.text, head),
            (_, false) => span.start,
            (_, true) => span.end.min(self.text.len()),
        };
        self.enter_insert(at, cx);
    }

    fn on_insert_line(&mut self, end: bool, cx: &mut Context<Self>) {
        let span = self.selected_span(cx);
        let at = if end {
            line_end(&self.text, span.end.saturating_sub(1).max(span.start))
        } else {
            let start = line_start(&self.text, span.start);
            start + self.text[start..].chars().take_while(|c| matches!(c, ' ' | '\t')).count()
        };
        self.enter_insert(at, cx);
    }

    /// `o` and `O` open a new paragraph: in Markdown a blank line separates
    /// paragraphs, so on a line with text they insert two line breaks.
    fn on_open(&mut self, below: bool, window: &mut Window, cx: &mut Context<Self>) {
        let span = self.selected_span(cx);
        let line = if below { span.end.saturating_sub(1).max(span.start) } else { span.start };
        let (start, end) = (line_start(&self.text, line), line_end(&self.text, line));
        let blank = self.text[start..end].trim().is_empty();
        let breaks = if blank { "\n" } else { "\n\n" };
        let (at, cursor) = if below { (end, end + breaks.len()) } else { (start, start) };
        self.apply(Edit { range: at..at, text: breaks.into(), selection: cursor..cursor }, window, cx);
        self.enter_insert(cursor, cx);
    }

    fn on_select_mode(&mut self, cx: &mut Context<Self>) {
        let (anchor, head) = self.selection_ends(cx);
        if self.modal.mode == Mode::Select {
            self.set_mode(Mode::Normal, cx);
            if flavor(cx) == Some(Flavor::Vim) {
                self.select_ends(head, head, cx);
                self.clamp_cursor(cx);
            }
        } else {
            self.set_mode(Mode::Select, cx);
            // Vim's visual mode starts at the cursor; Helix keeps the selection.
            if flavor(cx) == Some(Flavor::Vim) {
                self.select_ends(head, head, cx);
            } else {
                self.select_ends(anchor, head, cx);
            }
        }
    }

    // ---- Selections -------------------------------------------------------

    /// Helix `x`, Vim `V`: select the line; again, add the next line.
    fn on_select_line(&mut self, cx: &mut Context<Self>) {
        let count = self.modal.take_count();
        let span = self.selected_span(cx);
        let start = line_start(&self.text, span.start);
        let mut end = line_end(&self.text, span.end.saturating_sub(1).max(span.start));
        let whole = span.start == start && span.end == (end + 1).min(self.text.len()) && span.end > span.start;
        let extra = if whole { count } else { count - 1 };
        for _ in 0..extra {
            if end >= self.text.len() {
                break;
            }
            end = line_end(&self.text, end + 1);
        }
        // The head sits on the line break, so the selection includes it.
        let head = if end < self.text.len() { end } else { prev_char(&self.text, end).max(start) };
        if flavor(cx) == Some(Flavor::Vim) && self.modal.mode != Mode::Select {
            self.set_mode(Mode::Select, cx);
        }
        self.select_ends(start, head, cx);
    }

    fn on_object(&mut self, object: Object, around: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.modal.take_count();
        let (_, head) = self.selection_ends(cx);
        let Some(range) = motion::object(&self.visible(), head, object, around) else {
            self.modal.operator = None;
            return cx.notify();
        };
        if let Some(op) = self.modal.operator.take() {
            return self.operate(op, range, false, window, cx);
        }
        if range.is_empty() {
            return;
        }
        if flavor(cx) == Some(Flavor::Vim) && self.modal.mode != Mode::Select {
            self.set_mode(Mode::Select, cx);
        }
        self.select_ends(range.start, prev_char(&self.text, range.end), cx);
    }

    // ---- Operators and edits ----------------------------------------------

    /// `d`, `c` and `y`: on the selection in Helix and in select mode;
    /// otherwise (Vim) wait for a motion or text object.
    fn on_operator(&mut self, op: Operator, window: &mut Window, cx: &mut Context<Self>) {
        if flavor(cx) == Some(Flavor::Vim) && self.modal.mode == Mode::Normal {
            self.modal.operator = Some(op);
            return cx.notify();
        }
        let span = self.selected_span(cx);
        self.operate(op, span, false, window, cx);
    }

    /// `dd`, `cc`, `yy`: the operator on whole lines.
    fn on_current_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.modal.take_count();
        let Some(op) = self.modal.operator.take() else { return };
        let (_, head) = self.selection_ends(cx);
        let range = motion::lines(&self.visible(), head, count - 1, true);
        self.operate(op, range, true, window, cx);
    }

    /// Vim `x`: delete the character under the cursor (and `count - 1` more
    /// on the line).
    fn on_delete_char(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.mode == Mode::Select {
            return self.on_operator(Operator::Delete, window, cx);
        }
        let count = self.modal.take_count();
        let (_, head) = self.selection_ends(cx);
        if matches!(self.text[head..].chars().next(), Some('\n') | None) {
            return;
        }
        let mut end = head;
        for _ in 0..count {
            match self.text[end..].chars().next() {
                Some(c) if c != '\n' => end += c.len_utf8(),
                _ => break,
            }
        }
        self.operate(Operator::Delete, head..end, false, window, cx);
    }

    fn operate(&mut self, op: Operator, range: Range<usize>, linewise: bool, window: &mut Window, cx: &mut Context<Self>) {
        let range = range.start.min(self.text.len())..range.end.min(self.text.len());
        let mut range = range;
        if op == Operator::Change && linewise {
            // `cc` and `cj` keep a line to type on.
            if self.text[range.clone()].ends_with('\n') {
                range.end -= 1;
            } else if self.text[range.clone()].starts_with('\n') {
                range.start += 1;
            }
        }
        let text = self.text[range.clone()].to_owned();
        if !text.is_empty() {
            self.modal.linewise_yank = linewise.then(|| text.clone());
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        let start = range.start;
        match op {
            Operator::Yank => {
                self.set_mode(Mode::Normal, cx);
                self.select_ends(start, start, cx);
            }
            Operator::Delete => {
                self.apply(Edit { range, text: String::new(), selection: start..start }, window, cx);
                self.set_mode(Mode::Normal, cx);
                self.select_ends(start, start, cx);
            }
            Operator::Change => {
                self.apply(Edit { range, text: String::new(), selection: start..start }, window, cx);
                self.enter_insert(start, cx);
            }
        }
        self.clamp_cursor(cx);
    }

    fn on_paste(&mut self, after: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.modal.take_count();
        let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) else { return };
        let linewise = self.modal.linewise_yank.as_deref() == Some(clip.as_str());
        let span = self.selected_span(cx);
        let (_, head) = self.selection_ends(cx);
        let pasted = clip.repeat(count.max(1));

        if self.modal.mode == Mode::Select {
            // Replace the selection.
            let start = span.start;
            let end = start + pasted.len();
            self.apply(Edit { range: span, text: pasted, selection: start..start }, window, cx);
            self.set_mode(Mode::Normal, cx);
            let last = prev_char(&self.text, end);
            self.select_ends(last, last, cx);
            return;
        }

        let (at, text) = if linewise {
            let line = if after { span.end.saturating_sub(1).max(span.start) } else { span.start };
            if after {
                let end = line_end(&self.text, line);
                if end < self.text.len() {
                    (end + 1, pasted)
                } else {
                    (end, format!("\n{}", pasted.trim_end_matches('\n')))
                }
            } else {
                (line_start(&self.text, line), pasted)
            }
        } else {
            let at = match (flavor(cx), after) {
                (Some(Flavor::Vim), true) => head + char_len_not_newline(&self.text, head),
                (Some(Flavor::Vim), false) => head,
                (_, true) => span.end.min(self.text.len()),
                (_, false) => span.start,
            };
            (at, pasted)
        };
        let len = text.len();
        let pasted_at = if linewise && text.starts_with('\n') { at + 1 } else { at };
        self.apply(Edit { range: at..at, text, selection: at..at }, window, cx);
        let end = at + len;
        if flavor(cx) == Some(Flavor::Helix) {
            // Helix selects what it pasted.
            self.select_ends(pasted_at, prev_char(&self.text, end), cx);
        } else if linewise {
            self.select_ends(pasted_at, pasted_at, cx);
        } else {
            let last = prev_char(&self.text, end);
            self.select_ends(last, last, cx);
        }
        self.clamp_cursor(cx);
    }

    fn on_count(&mut self, digit: usize, window: &mut Window, cx: &mut Context<Self>) {
        // A leading 0 is a motion: the start of the line.
        if digit == 0 && self.modal.count.is_none() {
            return self.on_motion(Motion::LineStart, window, cx);
        }
        let count = self.modal.count.unwrap_or(0);
        self.modal.count = Some(count.saturating_mul(10).saturating_add(digit).min(9999));
        cx.notify();
    }

    /// Register the modal commands on the editor's root element.
    pub(super) fn modal_actions(div: Div, cx: &mut Context<Self>) -> Div {
        macro_rules! on {
            ($div:expr, $( $action:ident => |$this:ident, $window:ident, $cx:ident| $body:expr ),* $(,)?) => {
                $div $( .on_action(cx.listener(|$this: &mut SceneEditor, _: &$action, $window: &mut Window, $cx: &mut Context<SceneEditor>| {
                    #[allow(clippy::unused_unit)]
                    { $body; }
                    $cx.notify();
                })) )*
            };
        }
        use Motion as M;
        use Object as O;
        on!(div,
            NormalMode => |this, window, cx| this.on_normal_mode(window, cx),
            InsertBefore => |this, _w, cx| this.on_insert(false, cx),
            InsertAfter => |this, _w, cx| this.on_insert(true, cx),
            InsertLineStart => |this, _w, cx| this.on_insert_line(false, cx),
            InsertLineEnd => |this, _w, cx| this.on_insert_line(true, cx),
            OpenBelow => |this, window, cx| this.on_open(true, window, cx),
            OpenAbove => |this, window, cx| this.on_open(false, window, cx),
            SelectMode => |this, _w, cx| this.on_select_mode(cx),
            Left => |this, window, cx| this.on_motion(M::Left, window, cx),
            Right => |this, window, cx| this.on_motion(M::Right, window, cx),
            Up => |this, window, cx| this.on_vertical(false, window, cx),
            Down => |this, window, cx| this.on_vertical(true, window, cx),
            NextWordStart => |this, window, cx| this.on_motion(M::NextWordStart, window, cx),
            NextLongWordStart => |this, window, cx| this.on_motion(M::NextLongWordStart, window, cx),
            PrevWordStart => |this, window, cx| this.on_motion(M::PrevWordStart, window, cx),
            PrevLongWordStart => |this, window, cx| this.on_motion(M::PrevLongWordStart, window, cx),
            NextWordEnd => |this, window, cx| this.on_motion(M::NextWordEnd, window, cx),
            NextLongWordEnd => |this, window, cx| this.on_motion(M::NextLongWordEnd, window, cx),
            NextSentence => |this, window, cx| this.on_motion(M::NextSentence, window, cx),
            PrevSentence => |this, window, cx| this.on_motion(M::PrevSentence, window, cx),
            NextParagraph => |this, window, cx| this.on_motion(M::NextParagraph, window, cx),
            PrevParagraph => |this, window, cx| this.on_motion(M::PrevParagraph, window, cx),
            LineStart => |this, window, cx| this.on_motion(M::LineStart, window, cx),
            FirstNonBlank => |this, window, cx| this.on_motion(M::FirstNonBlank, window, cx),
            LineEnd => |this, window, cx| this.on_motion(M::LineEnd, window, cx),
            DocumentStart => |this, window, cx| this.on_motion(M::DocumentStart, window, cx),
            DocumentEnd => |this, window, cx| this.on_motion(M::DocumentEnd, window, cx),
            FindNext => |this, _w, cx| this.on_find(true, false, cx),
            FindPrev => |this, _w, cx| this.on_find(false, false, cx),
            TillNext => |this, _w, cx| this.on_find(true, true, cx),
            TillPrev => |this, _w, cx| this.on_find(false, true, cx),
            ReplaceChar => |this, _w, cx| {
                this.modal.pending_count = this.modal.take_count();
                this.modal.pending = Some(Pending::Replace);
            },
            Delete => |this, window, cx| this.on_operator(Operator::Delete, window, cx),
            Change => |this, window, cx| this.on_operator(Operator::Change, window, cx),
            Yank => |this, window, cx| this.on_operator(Operator::Yank, window, cx),
            DeleteChar => |this, window, cx| this.on_delete_char(window, cx),
            CurrentLine => |this, window, cx| this.on_current_line(window, cx),
            SelectLine => |this, _w, cx| this.on_select_line(cx),
            CollapseSelection => |this, _w, cx| {
                let (_, head) = this.selection_ends(cx);
                this.select_ends(head, head, cx);
            },
            SelectAll => |this, _w, cx| {
                let end = prev_char(&this.text, this.text.len());
                this.select_ends(0, end, cx);
            },
            PasteAfter => |this, window, cx| this.on_paste(true, window, cx),
            PasteBefore => |this, window, cx| this.on_paste(false, window, cx),
            InnerWord => |this, window, cx| this.on_object(O::Word, false, window, cx),
            AroundWord => |this, window, cx| this.on_object(O::Word, true, window, cx),
            InnerLongWord => |this, window, cx| this.on_object(O::LongWord, false, window, cx),
            AroundLongWord => |this, window, cx| this.on_object(O::LongWord, true, window, cx),
            InnerSentence => |this, window, cx| this.on_object(O::Sentence, false, window, cx),
            AroundSentence => |this, window, cx| this.on_object(O::Sentence, true, window, cx),
            InnerParagraph => |this, window, cx| this.on_object(O::Paragraph, false, window, cx),
            AroundParagraph => |this, window, cx| this.on_object(O::Paragraph, true, window, cx),
            InnerDialogue => |this, window, cx| this.on_object(O::Dialogue, false, window, cx),
            AroundDialogue => |this, window, cx| this.on_object(O::Dialogue, true, window, cx),
            InnerLine => |this, window, cx| this.on_object(O::Line, false, window, cx),
            AroundLine => |this, window, cx| this.on_object(O::Line, true, window, cx),
            InnerScene => |this, window, cx| this.on_object(O::Scene, false, window, cx),
            AroundScene => |this, window, cx| this.on_object(O::Scene, true, window, cx),
            Count0 => |this, window, cx| this.on_count(0, window, cx),
            Count1 => |this, window, cx| this.on_count(1, window, cx),
            Count2 => |this, window, cx| this.on_count(2, window, cx),
            Count3 => |this, window, cx| this.on_count(3, window, cx),
            Count4 => |this, window, cx| this.on_count(4, window, cx),
            Count5 => |this, window, cx| this.on_count(5, window, cx),
            Count6 => |this, window, cx| this.on_count(6, window, cx),
            Count7 => |this, window, cx| this.on_count(7, window, cx),
            Count8 => |this, window, cx| this.on_count(8, window, cx),
            Count9 => |this, window, cx| this.on_count(9, window, cx),
        )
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
    text[at..].chars().next().is_none_or(char::is_whitespace)
}

/// The length of the character at `at`, or 0 at the end.
fn char_len(text: &str, at: usize) -> usize {
    text.get(at..).and_then(|t| t.chars().next()).map_or(0, char::len_utf8)
}

/// Like [`char_len`], but 0 for a line break: appending after the last
/// character of a line stays on the line.
fn char_len_not_newline(text: &str, at: usize) -> usize {
    match text.get(at..).and_then(|t| t.chars().next()) {
        Some('\n') | None => 0,
        Some(c) => c.len_utf8(),
    }
}

/// The start of the character before `at`, or 0.
fn prev_char(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].char_indices().next_back().map_or(0, |(i, _)| i)
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].rfind('\n').map_or(0, |i| i + 1)
}

/// The offset of the line break ending the line at `at`, or the end.
fn line_end(text: &str, at: usize) -> usize {
    let at = at.min(text.len());
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

#[cfg(test)]
mod tests;
