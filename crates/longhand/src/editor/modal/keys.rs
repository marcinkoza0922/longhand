//! Keys in the modal keymaps: the key-down hook (counts, and the character
//! a pending `f`, `t` or `r` waits for), and the table that binds the
//! modal actions to their handlers.

use gpui_kit::*;
use longhand_core::format::Edit;
use longhand_core::motion::{self, Motion, Object};

use super::super::SceneEditor;
use super::{
    AroundDialogue, AroundLine, AroundLongWord, AroundParagraph, AroundScene, AroundSentence, AroundWord, Change,
    CollapseSelection, Count0, Count1, Count2, Count3, Count4, Count5, Count6, Count7, Count8, Count9, CurrentLine,
    Delete, DeleteChar, DocumentEnd, DocumentStart, Down, FindNext, FindPrev, FirstNonBlank, Flavor, InnerDialogue,
    InnerLine, InnerLongWord, InnerParagraph, InnerScene, InnerSentence, InnerWord, InsertAfter, InsertBefore,
    InsertLineEnd, InsertLineStart, Left, LineEnd, LineStart, Mode, NextLongWordEnd, NextLongWordStart,
    NextParagraph, NextSentence, NextWordEnd, NextWordStart, NormalMode, OpenAbove, OpenBelow, Operator, PasteAfter,
    PasteBefore, Pending, PrevLongWordStart, PrevParagraph, PrevSentence, PrevWordStart, ReplaceChar, Right,
    SelectAll, SelectLine, SelectMode, TillNext, TillPrev, Up, Yank, char_at, flavor, prev_char,
};

impl SceneEditor {
    /// Runs before the text input sees a key that no binding took: outside
    /// insert mode, keys don't type, and a pending command takes its
    /// character.
    pub(in crate::editor) fn on_modal_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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
                    Mode::Normal | Mode::Insert if flavor(cx) == Some(Flavor::Helix) => self.selected_span(cx),
                    Mode::Normal | Mode::Insert => {
                        // Vim: `count` characters from the cursor, on this line.
                        let (_, head) = self.selection_ends(cx);
                        let mut end = head;
                        for _ in 0..count {
                            match char_at(&self.text, end) {
                                Some(c) if c != '\n' => end += c.len_utf8(),
                                _ => break,
                            }
                        }
                        head..end
                    }
                };
                let Some(old) = self.text.get(span.clone()) else { return };
                let replaced: String = old.chars().map(|old| if old == '\n' { old } else { c }).collect();
                let start = span.start;
                self.type_edit(Edit { range: span, text: replaced, selection: start..start }, window, cx);
                self.set_mode(Mode::Normal, cx);
                self.select_ends(start, start, cx);
            }
        }
    }

    /// Register the modal commands on the editor's root element.
    pub(in crate::editor) fn modal_actions(div: Div, cx: &mut Context<Self>) -> Div {
        macro_rules! on {
            ($div:expr, $( $action:ident => |$this:ident, $window:ident, $cx:ident| $body:expr ),* $(,)?) => {
                $div $( .on_action(cx.listener(|$this: &mut SceneEditor, _: &$action, $window: &mut Window, $cx: &mut Context<SceneEditor>| {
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
