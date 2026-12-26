//! Operators and edits: delete, change and yank over a motion, an object or
//! the selection, deleting characters, pasting and counts.

use std::ops::Range;

use gpui_kit::*;
use longhand_core::format::{Edit, prose};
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
        let mut range = if self.hidden.is_empty() {
            range
        } else {
            self.formatted_range(range, op)
        };
        if op == Operator::Change && linewise {
            // `cc` and `cj` keep a line to type on.
            let lines = self.text.get(range.clone()).unwrap_or_default();
            if lines.ends_with('\n') {
                range.end -= 1;
            } else if lines.starts_with('\n') {
                range.start += 1;
            }
        }
        let formatted = !self.hidden.is_empty() && !linewise;
        let text = if formatted {
            prose::fragment(&self.text, range.clone())
        } else {
            let Some(text) = self.text.get(range.clone()) else { return };
            text.to_owned()
        };
        if !text.is_empty() {
            self.modal.linewise_yank = linewise.then(|| text.clone());
            cx.write_to_clipboard(self.copied_selection(range.clone(), text));
        }
        let start = range.start;
        match op {
            Operator::Yank => {
                self.set_mode(Mode::Normal, cx);
                self.select_ends(start, start, cx);
            }
            Operator::Delete | Operator::Change => {
                let edit = if formatted && op == Operator::Change {
                    prose::change(&self.text, range)
                } else if formatted {
                    prose::replace(&self.text, range, "", None)
                } else {
                    Edit { range, text: String::new(), selection: start..start }
                };
                let start = edit.selection.start;
                self.type_edit(edit, window, cx);
                if op == Operator::Change {
                    self.enter_insert(start, cx);
                } else {
                    self.set_mode(Mode::Normal, cx);
                    self.select_ends(start, start, cx);
                }
            }
        }
        self.clamp_cursor(cx);
    }

    /// Motions skip invisible delimiters. Include both ends of fully selected
    /// styles in a delete or yank, but leave them for the replacement in a
    /// change. Never consume the opening marker of the following word.
    fn formatted_range(&self, mut range: Range<usize>, op: Operator) -> Range<usize> {
        use longhand_core::markdown::{self, SpanKind};

        let spans = markdown::spans(&self.text);
        for span in spans.iter().rev() {
            let width = match span.kind {
                SpanKind::Strong => 2,
                SpanKind::Emphasis => 1,
                SpanKind::BlockQuote | SpanKind::Heading | SpanKind::Marker | SpanKind::FootnoteDef
                | SpanKind::FootnoteRef | SpanKind::SceneBreak => continue,
            };
            let (start, end) = (span.range.start, span.range.end);
            if end - start <= width * 2 || self.hidden.binary_search_by_key(&start, |r| r.start).is_err() {
                continue;
            }
            let inner = start + width..end - width;
            if range.end == inner.start && range.start <= start {
                range.end = start;
            } else if range.start == inner.end && range.end >= end {
                range.start = end;
            } else if range.start <= inner.start && range.end >= inner.end
                && !(op == Operator::Change && range == inner)
            {
                range.start = range.start.min(start);
                range.end = range.end.max(end);
            }
        }
        range
    }

    pub(super) fn on_paste(&mut self, after: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.modal.take_count();
        self.with_clipboard(window, cx, move |this, clip, window, cx| {
            this.paste_at_cursor(&clip, after, count, window, cx);
        });
    }

    fn paste_at_cursor(&mut self, clip: &str, after: bool, count: usize, window: &mut Window, cx: &mut Context<Self>) {
        let linewise = self.modal.linewise_yank.as_deref() == Some(clip);
        let span = self.selected_span(cx);
        let (_, head) = self.selection_ends(cx);
        let pasted = clip.repeat(count.max(1));

        if self.modal.mode == Mode::Select {
            // Replace the selection.
            let start = span.start;
            let edit = if self.formatted_scene() {
                prose::replace(&self.text, span, &pasted, None)
            } else {
                Edit { range: span, text: pasted, selection: start..start }
            };
            let end = edit.range.start + edit.text.len();
            self.type_edit(edit, window, cx);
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
        let mut end = at + len;
        let edit = if self.formatted_scene() && !linewise {
            let edit = prose::replace(&self.text, at..at, &text, None);
            end = edit.selection.end;
            edit
        } else {
            Edit { range: at..at, text, selection: at..at }
        };
        self.type_edit(edit, window, cx);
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
