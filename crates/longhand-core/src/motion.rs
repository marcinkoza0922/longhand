//! Motions and text objects for modal editing (`docs/design/ui/keymaps.md`).
//!
//! Everything here works on the Markdown source with UTF-8 byte offsets,
//! like the editor. A [`Text`] can leave out *hidden* ranges, the formatting
//! markers live preview and the rendered view don't show, so motions count
//! only the characters the writer sees.
//!
//! Positions follow the modal "character under the cursor" model: a motion
//! that lands on a character returns the offset where that character starts.
//!
//! Prose conventions, where they differ from Vim's code-oriented ones:
//! - An apostrophe between letters is part of the word ("Mara's", "don't").
//! - Paragraph motions go to the start of the next or previous paragraph,
//!   not to the blank line between paragraphs.
//! - A lowercase word after `.`, `!` or `?` continues the sentence, so a
//!   dialogue tag belongs to its line: “Is she here?” he asked.
//! - Sentences end at `.`, `!`, `?` or `…`, after any closing quotes or
//!   brackets, unless the word is a common abbreviation ("Mr.", "Dr.").
//! - Text objects are character ranges, never whole lines, so deleting a
//!   paragraph's text leaves the blank lines around it alone.

use std::ops::Range;

/// The source text as the writer sees it: its visible characters.
pub struct Text<'a> {
    text: &'a str,
    /// Byte offset and character of each visible character.
    chars: Vec<(usize, char)>,
}

impl<'a> Text<'a> {
    /// `hidden` must be sorted and non-overlapping.
    pub fn new(text: &'a str, hidden: &[Range<usize>]) -> Self {
        let mut chars = Vec::with_capacity(text.len());
        let mut hidden = hidden.iter().peekable();
        for (byte, c) in text.char_indices() {
            while hidden.peek().is_some_and(|h| h.end <= byte) {
                hidden.next();
            }
            if hidden.peek().is_some_and(|h| h.start <= byte) {
                continue;
            }
            chars.push((byte, c));
        }
        Self { text, chars }
    }

    pub fn source(&self) -> &'a str {
        self.text
    }

    fn len(&self) -> usize {
        self.chars.len()
    }

    /// The index of the first visible character at or after `byte`.
    fn index(&self, byte: usize) -> usize {
        self.chars.partition_point(|(b, _)| *b < byte)
    }

    /// The byte offset of visible character `i`, or the end of the text.
    fn byte(&self, i: usize) -> usize {
        self.chars.get(i).map_or(self.text.len(), |(b, _)| *b)
    }

    /// The byte offset just past visible character `i`.
    fn byte_after(&self, i: usize) -> usize {
        self.chars.get(i).map_or(self.text.len(), |(b, c)| b + c.len_utf8())
    }

    fn ch(&self, i: usize) -> Option<char> {
        self.chars.get(i).map(|(_, c)| *c)
    }

    fn range(&self, chars: Range<usize>) -> Range<usize> {
        if chars.is_empty() {
            let at = self.byte(chars.start);
            return at..at;
        }
        self.byte(chars.start)..self.byte_after(chars.end - 1)
    }

    fn class(&self, i: usize, long: bool) -> Class {
        let Some(c) = self.ch(i) else { return Class::Space };
        if c.is_whitespace() {
            Class::Space
        } else if long
            || is_word_char(c)
            || (is_apostrophe(c)
                && i > 0
                && self.ch(i - 1).is_some_and(char::is_alphanumeric)
                && self.ch(i + 1).is_some_and(char::is_alphanumeric))
        {
            Class::Word
        } else {
            Class::Punct
        }
    }

    fn is_newline(&self, i: usize) -> bool {
        self.ch(i) == Some('\n')
    }

    /// The index of the first character of the line containing `i`.
    fn line_start(&self, i: usize) -> usize {
        let mut j = i.min(self.len());
        while j > 0 && !self.is_newline(j - 1) {
            j -= 1;
        }
        j
    }

    /// The index of the line's newline, or the end of the text.
    fn line_end(&self, i: usize) -> usize {
        let mut j = i;
        while j < self.len() && !self.is_newline(j) {
            j += 1;
        }
        j
    }

    fn is_blank_line(&self, i: usize) -> bool {
        let (start, end) = (self.line_start(i), self.line_end(i));
        (start..end).all(|j| self.ch(j).is_some_and(char::is_whitespace))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    Punct,
    Word,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_apostrophe(c: char) -> bool {
    c == '\'' || c == '’'
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// One character left or right, within the line.
    Left,
    Right,
    /// `w` and `W`: the start of the next word.
    NextWordStart,
    NextLongWordStart,
    /// `b` and `B`: the start of this or the previous word.
    PrevWordStart,
    PrevLongWordStart,
    /// `e` and `E`: the last character of this or the next word.
    NextWordEnd,
    NextLongWordEnd,
    /// `)` and `(`.
    NextSentence,
    PrevSentence,
    /// `}` and `{`.
    NextParagraph,
    PrevParagraph,
    /// `0`, `^` and `$`.
    LineStart,
    FirstNonBlank,
    LineEnd,
    /// `gg` and `G`: the first and the last line.
    DocumentStart,
    DocumentEnd,
}

impl Motion {
    /// Whether an operator over this motion includes the character it lands
    /// on (`de` deletes the word's last letter; `dw` stops before the next word).
    pub fn inclusive(self) -> bool {
        matches!(self, Self::NextWordEnd | Self::NextLongWordEnd | Self::LineEnd)
    }
}

/// Where `motion`, repeated `count` times, takes the cursor at byte `from`.
pub fn apply(text: &Text, from: usize, motion: Motion, count: usize) -> usize {
    let mut i = text.index(from);
    for _ in 0..count.max(1) {
        let next = step(text, i, motion);
        if next == i {
            break;
        }
        i = next;
    }
    text.byte(i)
}

fn step(t: &Text, i: usize, motion: Motion) -> usize {
    let n = t.len();
    match motion {
        Motion::Left => {
            if i > t.line_start(i) {
                i - 1
            } else {
                i
            }
        }
        Motion::Right => {
            if i < t.line_end(i) {
                i + 1
            } else {
                i
            }
        }
        Motion::NextWordStart | Motion::NextLongWordStart => {
            let long = motion == Motion::NextLongWordStart;
            let mut j = i;
            let class = t.class(j, long);
            if class != Class::Space {
                while j < n && t.class(j, long) == class {
                    j += 1;
                }
            }
            while j < n && t.class(j, long) == Class::Space {
                j += 1;
            }
            j
        }
        Motion::PrevWordStart | Motion::PrevLongWordStart => {
            let long = motion == Motion::PrevLongWordStart;
            if i == 0 {
                return 0;
            }
            let mut j = i - 1;
            while j > 0 && t.class(j, long) == Class::Space {
                j -= 1;
            }
            let class = t.class(j, long);
            while j > 0 && t.class(j - 1, long) == class {
                j -= 1;
            }
            j
        }
        Motion::NextWordEnd | Motion::NextLongWordEnd => {
            let long = motion == Motion::NextLongWordEnd;
            let mut j = i + 1;
            while j < n && t.class(j, long) == Class::Space {
                j += 1;
            }
            if j >= n {
                return i;
            }
            let class = t.class(j, long);
            while j + 1 < n && t.class(j + 1, long) == class {
                j += 1;
            }
            j
        }
        Motion::NextSentence => {
            sentences(t).into_iter().map(|s| s.start).find(|&s| s > i).unwrap_or(i)
        }
        Motion::PrevSentence => {
            sentences(t).into_iter().map(|s| s.start).rfind(|&s| s < i).unwrap_or(i)
        }
        Motion::NextParagraph => {
            paragraphs(t).into_iter().map(|p| p.start).find(|&p| p > i).unwrap_or(i)
        }
        Motion::PrevParagraph => {
            paragraphs(t).into_iter().map(|p| p.start).rfind(|&p| p < i).unwrap_or(i)
        }
        Motion::LineStart => t.line_start(i),
        Motion::FirstNonBlank => first_non_blank(t, t.line_start(i)),
        Motion::LineEnd => {
            let end = t.line_end(i);
            if end > t.line_start(i) { end - 1 } else { end }
        }
        Motion::DocumentStart => 0,
        Motion::DocumentEnd => first_non_blank(t, t.line_start(n)),
    }
}

/// `f`, `F`, `t` and `T`: the `count`th `target` character on the line
/// after (or before) byte `from`. With `till`, the character next to it on
/// this side. `None` if the line doesn't have that many.
pub fn find(text: &Text, from: usize, target: char, forward: bool, till: bool, count: usize) -> Option<usize> {
    let i = text.index(from);
    let (start, end) = (text.line_start(i), text.line_end(i));
    let mut found = i;
    for n in 0..count.max(1) {
        // `t` repeated from its own result would find the same character;
        // look past it, as Vim does.
        let skip = usize::from(till && n == 0);
        found = if forward {
            (found + 1 + skip..end).find(|&j| text.ch(j) == Some(target))?
        } else {
            (start..found.saturating_sub(skip)).rev().find(|&j| text.ch(j) == Some(target))?
        };
    }
    let found = match (till, forward) {
        (false, _) => found,
        (true, true) => found - 1,
        (true, false) => found + 1,
    };
    Some(text.byte(found))
}

fn first_non_blank(t: &Text, line_start: usize) -> usize {
    let mut j = line_start;
    while matches!(t.ch(j), Some(' ' | '\t')) {
        j += 1;
    }
    j
}

/// The byte range of the line(s) from the one containing `from` to the one
/// `count` lines up or down, including the final newline: what `dj` and `dk`
/// delete.
pub fn lines(text: &Text, from: usize, count: usize, down: bool) -> Range<usize> {
    let i = text.index(from);
    let (mut first, mut last) = (text.line_start(i), text.line_end(i));
    for _ in 0..count {
        if down {
            if last >= text.len() {
                break;
            }
            last = text.line_end(last + 1);
        } else {
            if first == 0 {
                break;
            }
            first = text.line_start(first - 1);
        }
    }
    line_range(text, first, last)
}

/// Lines `first..=last` (indices of the first line's start and the last
/// line's end), with a newline so deleting them leaves no blank line: the
/// one after them, or before them at the end of the text.
fn line_range(text: &Text, first: usize, last: usize) -> Range<usize> {
    if last < text.len() {
        text.byte(first)..text.byte_after(last)
    } else if first > 0 {
        text.byte(first - 1)..text.byte(last)
    } else {
        text.byte(first)..text.byte(last)
    }
}

mod objects;

pub use objects::{Object, around_cursor, object};
use objects::{paragraphs, sentences};

#[cfg(test)]
mod tests;
