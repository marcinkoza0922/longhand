//! Motions: moving (or, in Helix and select mode, extending) the cursor by
//! characters, words, lines and finds.

use gpui_kit::*;
use longhand_core::motion::{self, Motion};

use super::super::SceneEditor;
use super::{
    Flavor, Mode, Operator, Pending, char_at, char_class, char_len, flavor, is_space_at, is_word_motion, prev_char,
};

impl SceneEditor {
    pub(super) fn on_motion(&mut self, motion: Motion, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.modal.take_count();
        let (anchor, head) = self.selection_ends(cx);
        let flavor = flavor(cx);
        if let Some(op) = self.modal.operator {
            // `cw` changes to the end of the word, as `ce` does.
            let change_word = op == Operator::Change && !is_space_at(&self.text, head);
            let motion = if change_word && motion == Motion::NextWordStart {
                Motion::NextWordEnd
            } else if change_word && motion == Motion::NextLongWordStart {
                Motion::NextLongWordEnd
            } else {
                motion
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
    pub(super) fn move_to(&mut self, head: usize, target: usize, inclusive: bool, window: &mut Window, cx: &mut Context<Self>) {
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
        let class = |at: usize| char_class(char_at(&self.text, at));
        let (mut anchor, mut head) = (head, head);
        let backward = matches!(motion, Motion::PrevWordStart | Motion::PrevLongWordStart);
        let to_word_end = matches!(motion, Motion::NextWordEnd | Motion::NextLongWordEnd);
        for _ in 0..count.max(1) {
            if backward {
                let prev = prev_char(&self.text, head);
                let start = if head > 0 && class(prev) != class(head) { prev } else { head };
                anchor = start;
                head = motion::apply(&text, start + char_len(&self.text, start), motion, 1);
            } else {
                let next = head + char_len(&self.text, head);
                let start = if next < self.text.len() && class(next) != class(head) { next } else { head };
                let target = motion::apply(&text, start, motion, 1);
                anchor = start;
                head = if to_word_end {
                    target
                } else if target > start {
                    // Up to the character before the next word.
                    prev_char(&self.text, target)
                } else {
                    start
                };
            }
        }
        (anchor, head)
    }

    /// `j` and `k`: by displayed line, using the text input's own movement
    /// so wrapped lines and the column are handled; whole lines for an
    /// operator (`dj`).
    pub(super) fn on_vertical(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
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
        if self.modal.mode != Mode::Select && !self.selection(cx).is_empty() {
            // Move from the head, not from wherever a selection ends.
            self.select_ends(head, head, cx);
        }
        if let Ok(action) = cx.build_action(name, None) {
            for _ in 0..count {
                window.dispatch_action(action.boxed_clone(), cx);
            }
        }
    }

    pub(super) fn on_find(&mut self, forward: bool, till: bool, cx: &mut Context<Self>) {
        self.modal.pending_count = self.modal.take_count();
        self.modal.pending = Some(Pending::Find { forward, till });
        cx.notify();
    }
}
