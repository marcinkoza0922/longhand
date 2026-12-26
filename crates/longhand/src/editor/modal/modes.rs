//! Switching modes (normal, insert, select) and selecting lines and text
//! objects.

use gpui_kit::*;
use longhand_core::format::Edit;
use longhand_core::motion::{self, Object};

use super::super::SceneEditor;
use super::{Flavor, Mode, before, char_len_not_newline, flavor, line_end, line_start, prev_char};

impl SceneEditor {
    pub(super) fn on_normal_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = window;
        let (anchor, head) = self.selection_ends(cx);
        let flavor = flavor(cx);
        match self.modal.mode {
            Mode::Insert => {
                // Vim steps back onto the last character typed.
                let cursor = self.state.read(cx).cursor();
                let to = if flavor == Some(Flavor::Vim) && cursor > 0 && !before(&self.text, cursor).ends_with('\n') {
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

    pub(super) fn enter_insert(&mut self, at: usize, cx: &mut Context<Self>) {
        self.set_mode(Mode::Insert, cx);
        self.state.update(cx, |state, cx| state.set_selected_range(at..at, cx));
    }

    pub(super) fn on_insert(&mut self, after: bool, cx: &mut Context<Self>) {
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

    pub(super) fn on_insert_line(&mut self, end: bool, cx: &mut Context<Self>) {
        let span = self.selected_span(cx);
        let at = if end {
            line_end(&self.text, span.end.saturating_sub(1).max(span.start))
        } else {
            let start = line_start(&self.text, span.start);
            start + self.text.get(start..).unwrap_or_default().chars().take_while(|c| matches!(c, ' ' | '\t')).count()
        };
        self.enter_insert(at, cx);
    }

    /// `o` and `O` open a new paragraph: in Markdown a blank line separates
    /// paragraphs, so on a line with text they insert two line breaks.
    pub(super) fn on_open(&mut self, below: bool, window: &mut Window, cx: &mut Context<Self>) {
        let span = self.selected_span(cx);
        let line = if below { span.end.saturating_sub(1).max(span.start) } else { span.start };
        let (start, end) = (line_start(&self.text, line), line_end(&self.text, line));
        let blank = self.text.get(start..end).unwrap_or_default().trim().is_empty();
        let breaks = if blank { "\n" } else { "\n\n" };
        let (at, cursor) = if below { (end, end + breaks.len()) } else { (start, start) };
        self.type_edit(Edit { range: at..at, text: breaks.into(), selection: cursor..cursor }, window, cx);
        self.enter_insert(cursor, cx);
    }

    pub(super) fn on_select_mode(&mut self, cx: &mut Context<Self>) {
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
    pub(super) fn on_select_line(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn on_object(&mut self, object: Object, around: bool, window: &mut Window, cx: &mut Context<Self>) {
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
}
