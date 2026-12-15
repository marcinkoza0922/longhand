//! The RTF reader's first step: `Parser` tokenizes the RTF (control words,
//! control symbols, groups, text) and keeps a state per group, producing
//! the flat list of `Atom`s that `dialect` and `markdown` work on. What
//! each control word means is in `words`; decoding text into atoms is in
//! `text`.

use std::collections::HashMap;

use encoding_rs::Encoding;

use super::{Atom, Dropped};
use crate::num::LossyFrom;

mod text;
mod words;

/// Where a group's text goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dest {
    /// The document's text.
    Text,
    /// Nowhere: a destination we skip, with everything inside it.
    Skip,
    /// The font table, read for each font's character set.
    FontTable,
    /// A field's instruction (`HYPERLINK "…"`), read to recognize
    /// Scrivener's comment links, then dropped.
    FieldInst,
}

/// The state a group starts with, restored when it ends.
#[derive(Debug, Clone, Copy)]
struct Group {
    dest: Dest,
    bold: bool,
    italic: bool,
    /// Tracked, but plain text in Markdown.
    underline: bool,
    /// Hidden text (`\v`) is dropped.
    hidden: bool,
    /// How many fallback characters follow a `\uN` (`\ucN`, default 1).
    uc: u32,
    /// The current font (`\fN`), for its character set.
    font: Option<i32>,
    /// A Cocoa attachment's group (`\NeXTGraphic`): the `¬` written right
    /// after it stands for the picture and is dropped too.
    attachment: bool,
}

/// Groups nest at most this deep; deeper braces are counted but their state
/// isn't kept.
const MAX_DEPTH: usize = 1000;
/// A field instruction longer than this is cut (Scrivener's are short).
const MAX_FIELD_INSTRUCTION: usize = 1024;

pub(super) struct Parser<'a> {
    input: &'a [u8],
    pos: usize,
    state: Group,
    stack: Vec<Group>,
    /// Groups opened beyond [`MAX_DEPTH`], still to close.
    overflow: usize,
    /// The document's outermost group has ended: the rest is ignored.
    done: bool,
    /// `\*` was just read: the next control word names a destination to
    /// skip unless we know it.
    ignorable: bool,
    /// Fallback characters still to skip after a `\uN`.
    skip: u32,
    /// The first half of a UTF-16 surrogate pair written as two `\uN`.
    high_surrogate: Option<u16>,
    /// Bytes from `\'hh` (or raw 8-bit text) not yet decoded: decoded
    /// together, so double-byte code pages work.
    bytes: Vec<u8>,
    /// The document's code page (`\ansicpg`, default 1252).
    ansi: &'static Encoding,
    /// The default font (`\deffN`).
    default_font: Option<i32>,
    /// Fonts whose character set implies another code page.
    font_encodings: HashMap<i32, &'static Encoding>,
    /// The font being defined in the font table.
    defining_font: Option<i32>,
    field_instruction: String,
    /// Drop the next character if it is the `¬` of a Cocoa attachment.
    drop_attachment_char: bool,
    pub(super) atoms: Vec<Atom>,
    pub(super) dropped: Dropped,
}

impl<'a> Parser<'a> {
    pub(super) fn new(input: &'a [u8]) -> Self {
        Self {
            input,
            pos: 0,
            state: Group {
                dest: Dest::Text,
                bold: false,
                italic: false,
                underline: false,
                hidden: false,
                uc: 1,
                font: None,
                attachment: false,
            },
            stack: Vec::new(),
            overflow: 0,
            done: false,
            ignorable: false,
            skip: 0,
            high_surrogate: None,
            bytes: Vec::new(),
            ansi: encoding_rs::WINDOWS_1252,
            default_font: None,
            font_encodings: HashMap::new(),
            defining_font: None,
            field_instruction: String::new(),
            drop_attachment_char: false,
            atoms: Vec::with_capacity(input.len() / 2),
            dropped: Dropped::default(),
        }
    }

    pub(super) fn run(&mut self) {
        // Skip to the document's first group.
        self.pos = self.input.iter().position(|&b| b == b'{').unwrap_or(self.input.len());
        while !self.done
            && let Some(&b) = self.input.get(self.pos)
        {
            match b {
                b'{' => {
                    self.pos += 1;
                    self.open_group();
                }
                b'}' => {
                    self.pos += 1;
                    self.close_group();
                }
                b'\\' => self.control(),
                // Line ends in RTF source are only for readability.
                b'\r' | b'\n' => self.pos += 1,
                _ => {
                    self.pos += 1;
                    self.text_byte(b);
                }
            }
        }
        self.flush_bytes();
    }

    fn open_group(&mut self) {
        self.flush_bytes();
        self.skip = 0;
        self.ignorable = false;
        if self.stack.len() >= MAX_DEPTH {
            self.overflow += 1;
            return;
        }
        self.stack.push(self.state);
        self.state.attachment = false;
    }

    fn close_group(&mut self) {
        self.flush_bytes();
        self.skip = 0;
        self.ignorable = false;
        if self.overflow > 0 {
            self.overflow -= 1;
            return;
        }
        // A stray closing brace (more `}` than `{`) is ignored.
        let Some(parent) = self.stack.pop() else { return };
        let ended = std::mem::replace(&mut self.state, parent);
        if ended.dest == Dest::FieldInst && parent.dest != Dest::FieldInst {
            self.end_field_instruction();
        }
        if ended.attachment {
            self.drop_attachment_char = true;
        }
        if self.stack.is_empty() {
            self.done = true;
        }
    }

    /// A backslash: a control word, a control symbol or `\'hh`.
    fn control(&mut self) {
        let Some(&next) = self.input.get(self.pos + 1) else {
            self.pos += 1;
            return;
        };
        if next.is_ascii_alphabetic() {
            self.control_word();
        } else if next == b'\'' {
            self.hex_byte();
        } else {
            self.pos += 2;
            self.control_symbol(next);
        }
    }

    fn control_word(&mut self) {
        self.flush_bytes();
        let input = self.input;
        let start = self.pos + 1;
        let letters = input.get(start..).unwrap_or_default();
        let letters = letters.get(..letters.iter().take_while(|b| b.is_ascii_alphabetic()).count()).unwrap_or_default();
        // Only ASCII letters: always valid UTF-8.
        let name = std::str::from_utf8(letters).unwrap_or("");
        let mut pos = start + letters.len();
        let negative = input.get(pos) == Some(&b'-') && input.get(pos + 1).is_some_and(u8::is_ascii_digit);
        if negative {
            pos += 1;
        }
        let digits_start = pos;
        let mut value: i64 = 0;
        while let Some(&digit) = input.get(pos).filter(|b| b.is_ascii_digit()) {
            // Absurdly long numbers are read to their end but saturate.
            value = (value * 10 + i64::from(digit - b'0')).min(i64::from(i32::MAX));
            pos += 1;
        }
        let param = (pos > digits_start).then(|| i32::lossy_from(if negative { -value } else { value }));
        // A space after a control word is its delimiter, not text.
        if input.get(pos) == Some(&b' ') {
            pos += 1;
        }
        self.pos = pos;
        if name == "bin" {
            // Raw binary data follows: skip it whatever the destination.
            let len = usize::try_from(param.unwrap_or(0)).unwrap_or(0);
            self.pos = self.pos.saturating_add(len).min(input.len());
            return;
        }
        self.word(name, param);
    }

    /// `\'hh`: a byte in the current code page.
    fn hex_byte(&mut self) {
        let hex = |b: Option<&u8>| b.and_then(|b| char::from(*b).to_digit(16)).and_then(|d| u8::try_from(d).ok());
        let high = hex(self.input.get(self.pos + 2));
        let low = hex(self.input.get(self.pos + 3));
        let (Some(high), Some(low)) = (high, low) else {
            // Malformed: skip the `\'` and whatever valid digit follows.
            self.pos += if high.is_some() { 3 } else { 2 };
            return;
        };
        self.pos += 4;
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        if self.state.dest == Dest::Text && !self.state.hidden {
            self.bytes.push(high * 16 + low);
        }
    }

    fn control_symbol(&mut self, symbol: u8) {
        if matches!(symbol, b'\\' | b'{' | b'}') && self.trail_byte(symbol) {
            return;
        }
        self.flush_bytes();
        if symbol == b'*' {
            self.ignorable = true;
            return;
        }
        if symbol == b'\n' || symbol == b'\r' {
            // Cocoa ends paragraphs with a backslash before the newline.
            self.paragraph();
            return;
        }
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        match symbol {
            b'\\' | b'{' | b'}' => self.literal(char::from(symbol)),
            b'~' => self.literal('\u{a0}'),
            // A non-breaking hyphen: a plain hyphen reads (and counts) better.
            b'_' => self.literal('-'),
            // An optional hyphen, and index or formula marks: nothing to show.
            _ => {}
        }
    }

    /// A character of text in the source.
    fn text_byte(&mut self, b: u8) {
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        if b >= 0x80 {
            // Raw 8-bit text, as some writers emit: a byte of the code page.
            if self.state.dest == Dest::Text && !self.state.hidden {
                self.bytes.push(b);
            }
            return;
        }
        if self.trail_byte(b) {
            return;
        }
        self.flush_bytes();
        match b {
            b'\t' => self.literal(' '),
            _ => self.literal(char::from(b)),
        }
    }
}
