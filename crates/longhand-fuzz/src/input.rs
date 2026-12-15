//! Reading a fuzzer's bytes: a few choices and numbers from the front, the
//! rest as text. The choices are readable characters (`0` is the first), so
//! seeds and regressions can be written by hand.

use std::ops::Range;

/// Separates the texts of an input that holds several.
pub const SEPARATOR: &str = "\n=====\n";

pub struct Input<'a> {
    data: &'a [u8],
}

impl<'a> Input<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    /// The next byte; 0 at the end.
    pub fn byte(&mut self) -> u8 {
        let Some((first, rest)) = self.data.split_first() else { return 0 };
        self.data = rest;
        *first
    }

    /// A number below `n` (0 if `n` is 0): the characters `0`, `1`… are 0, 1…
    pub fn choice(&mut self, n: usize) -> usize {
        usize::from(self.byte().wrapping_sub(b'0')).checked_rem(n).unwrap_or(0)
    }

    pub fn flag(&mut self) -> bool {
        self.choice(2) == 1
    }

    /// One of `items`.
    pub fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        let ix = self.choice(items.len());
        items.get(ix).copied()
    }

    /// A position in `text`, on a char boundary.
    pub fn position(&mut self, text: &str) -> usize {
        let n = usize::from(self.byte()) << 8 | usize::from(self.byte());
        let at = n.checked_rem(text.len() + 1).unwrap_or(0);
        (0..=at).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0)
    }

    /// A range of `text`, on char boundaries.
    pub fn range(&mut self, text: &str) -> Range<usize> {
        let (a, b) = (self.position(text), self.position(text));
        a.min(b)..a.max(b)
    }

    /// Up to `n` bytes as an input of their own, for choices that depend on
    /// the text that follows them.
    pub fn header(&mut self, n: usize) -> Input<'a> {
        let (head, rest) = self.data.split_at_checked(n).unwrap_or((self.data, &[]));
        self.data = rest;
        Input { data: head }
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn bytes(self) -> &'a [u8] {
        self.data
    }

    /// The rest as text, if it is UTF-8 (other input isn't worth repairing:
    /// the fuzzer soon learns).
    pub fn text(self) -> Option<&'a str> {
        std::str::from_utf8(self.data).ok()
    }
}
