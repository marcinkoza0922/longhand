//! Operators and edits: delete, change and yank over a motion, an object or
//! the selection, deleting characters, pasting and counts.

use std::ops::Range;

use gpui_kit::*;
use longhand_core::format::Edit;
use longhand_core::motion::{self, Motion};

use super::super::SceneEditor;
use super::{Flavor, Mode, Operator, char_at, char_len_not_newline, flavor, line_end, line_start, prev_char};

impl SceneEditor {
    /// `d`, `c` and `y`: on the selection in Helix and in select mode;
    /// otherwise (Vim) wait for a motion or text object.
    pub(super) fn on_operator(&mut self, op: Operator, window: &mut Window, cx: &mut Context<Self>) {
        if flavor(cx) == Some(Flavor::Vim) && self.modal.mode == Mode::Normal {
            self.modal.operator = Some(op);
            return cx.notify();
        }
        let span = self.selected_span(cx);
        self.operate(op, span, false, window, cx);
    }

    /// `dd`, `cc`, `yy`: the operator on whole lines.
    pub(super) fn on_current_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.modal.take_count();
        let Some(op) = self.modal.operator.take() else { return };
        let (_, head) = self.selection_ends(cx);
        let range = motion::lines(&self.visible(), head, count - 1, true);
        self.operate(op, range, true, window, cx);
    }

    /// Vim `x`: delete the character under the cursor (and `count - 1` more
    /// on the line).
    pub(super) fn on_delete_char(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.mode == Mode::Select {
            return self.on_operator(Operator::Delete, window, cx);
        }
        let count = self.modal.take_count();
        let (_, head) = self.selection_ends(cx);
        if matches!(char_at(&self.text, head), Some('\n') | None) {
            return;
        }
        let mut end = head;
        for _ in 0..count {
            match char_at(&self.text, end) {
                Some(c) if c != '\n' => end += c.len_utf8(),
                _ => break,
            }
        }
        self.operate(Operator::Delete, head..end, false, window, cx);
    }

    pub(super) fn operate(&mut self, op: Operator, range: Range<usize>, linewise: bool, window: &mut Window, cx: &mut Context<Self>) {
        let range = range.start.min(self.text.len())..range.end.min(self.text.len());
        let mut range = range;
        if op == Operator::Change && linewise {
            // `cc` and `cj` keep a line to type on.
            let lines = self.text.get(range.clone()).unwrap_or_default();
            if lines.ends_with('\n') {
                range.end -= 1;
            } else if lines.starts_with('\n') {
                range.start += 1;
            }
        }
        let Some(text) = self.text.get(range.clone()).map(str::to_owned) else { return };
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

    pub(super) fn on_paste(&mut self, after: bool, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn on_count(&mut self, digit: usize, window: &mut Window, cx: &mut Context<Self>) {
        // A leading 0 is a motion: the start of the line.
        if digit == 0 && self.modal.count.is_none() {
            return self.on_motion(Motion::LineStart, window, cx);
        }
        let count = self.modal.count.unwrap_or(0);
        self.modal.count = Some(count.saturating_mul(10).saturating_add(digit).min(9999));
        cx.notify();
    }
}
