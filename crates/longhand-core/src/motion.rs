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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Object {
    Word,
    LongWord,
    Sentence,
    Paragraph,
    /// A quoted span: “…” or "…".
    Dialogue,
    Line,
    /// The whole scene.
    Scene,
}

/// The byte range of `object` at byte `at`. *Inner* is the thing itself;
/// *around* adds the space after it (or before it, when there is none after),
/// or for dialogue, the quotation marks.
pub fn object(text: &Text, at: usize, object: Object, around: bool) -> Option<Range<usize>> {
    let i = text.index(at);
    let chars = match object {
        Object::Word | Object::LongWord => word_object(text, i, object == Object::LongWord, around),
        Object::Sentence => {
            let all = sentences(text);
            let span = all.iter().find(|s| s.contains(&i) || s.end == i && i == text.len())?.clone();
            if around { with_space(text, span) } else { span }
        }
        Object::Paragraph => {
            let span = paragraphs(text).into_iter().find(|p| p.contains(&i)).or_else(|| {
                // On a blank line: the blank lines themselves.
                text.is_blank_line(i).then(|| blank_run(text, i))
            })?;
            if around { with_blank_lines(text, span) } else { span }
        }
        Object::Dialogue => dialogue(text, i, around)?,
        Object::Line => {
            let (start, end) = (text.line_start(i), text.line_end(i));
            if around {
                return Some(line_range(text, start, end));
            }
            let mut s = start;
            let mut e = end;
            while s < e && text.ch(s).is_some_and(char::is_whitespace) {
                s += 1;
            }
            while e > s && text.ch(e - 1).is_some_and(char::is_whitespace) {
                e -= 1;
            }
            s..e
        }
        Object::Scene => {
            if around {
                0..text.len()
            } else {
                let mut s = 0;
                let mut e = text.len();
                while s < e && text.ch(s).is_some_and(char::is_whitespace) {
                    s += 1;
                }
                while e > s && text.ch(e - 1).is_some_and(char::is_whitespace) {
                    e -= 1;
                }
                s..e
            }
        }
    };
    Some(text.range(chars))
}

/// The sentence or paragraph the cursor at byte `at` is in, as focus mode
/// lights it (`docs/design/editor/writing-aids.md`). Unlike [`object`], a
/// cursor just after one (typing at its end) is in it. `None` on a blank
/// line or between sentences. Other objects are as [`object`] gives them.
pub fn around_cursor(text: &Text, at: usize, object: Object) -> Option<Range<usize>> {
    let i = text.index(at);
    let spans = match object {
        Object::Sentence => sentences(text),
        Object::Paragraph => paragraphs(text),
        other => return self::object(text, at, other, false),
    };
    let span = spans.iter().find(|s| s.contains(&i)).or_else(|| spans.iter().find(|s| s.end == i))?;
    Some(text.range(span.clone()))
}

fn word_object(t: &Text, i: usize, long: bool, around: bool) -> Range<usize> {
    let n = t.len();
    let i = i.min(n.saturating_sub(1));
    let class = t.class(i, long);
    let mut s = i;
    let mut e = i;
    // On a newline, the word is the newline's run of space only up to it.
    let same = |j: usize| t.class(j, long) == class && !(class == Class::Space && t.is_newline(j));
    while s > 0 && same(s - 1) {
        s -= 1;
    }
    while e < n && same(e) {
        e += 1;
    }
    if around && class != Class::Space {
        with_space(t, s..e)
    } else {
        s..e
    }
}

/// Extend a span over the spaces after it on the same line or, if there are
/// none, the spaces before it.
fn with_space(t: &Text, span: Range<usize>) -> Range<usize> {
    let is_space = |j: usize| matches!(t.ch(j), Some(' ' | '\t'));
    let mut e = span.end;
    while e < t.len() && is_space(e) {
        e += 1;
    }
    if e > span.end {
        return span.start..e;
    }
    let mut s = span.start;
    while s > 0 && is_space(s - 1) {
        s -= 1;
    }
    s..span.end
}

/// Sentences as ranges of visible-character indices. A sentence never
/// crosses a line break, so headings and scene breaks are sentences of their
/// own; trailing spaces aren't part of it.
fn sentences(t: &Text) -> Vec<Range<usize>> {
    let n = t.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        while i < n && t.ch(i).is_some_and(char::is_whitespace) {
            i += 1;
        }
        if i >= n {
            break;
        }
        let start = i;
        let mut end = n;
        let mut j = i;
        while j < n {
            let c = t.ch(j).unwrap_or(' ');
            if c == '\n' {
                end = j;
                break;
            }
            if matches!(c, '.' | '!' | '?' | '…') {
                let mut k = j + 1;
                while k < n && matches!(t.ch(k), Some('.' | '!' | '?' | '…')) {
                    k += 1;
                }
                while k < n && matches!(t.ch(k), Some('”' | '’' | '"' | '\'' | ')' | ']' | '*' | '_')) {
                    k += 1;
                }
                let at_break = k >= n || t.ch(k).is_some_and(char::is_whitespace);
                // “Is she here?” he asked. — a lowercase word after the
                // break continues the sentence (dialogue tags, "e.g. this").
                let mut next = k;
                while next < n && matches!(t.ch(next), Some(' ' | '\t')) {
                    next += 1;
                }
                let continues = t.ch(next).is_some_and(char::is_lowercase);
                if at_break && !continues && !(c == '.' && ends_with_abbreviation(t, start, j)) {
                    end = k;
                    break;
                }
                j = k;
                continue;
            }
            j += 1;
        }
        // Trim trailing spaces before a line break.
        let mut e = end;
        while e > start && t.ch(e - 1).is_some_and(char::is_whitespace) {
            e -= 1;
        }
        out.push(start..e);
        i = end.max(start + 1);
    }
    out
}

const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "st", "jr", "sr", "prof", "capt", "col", "gen", "lt", "sgt", "rev", "hon", "vs", "etc",
    "e.g", "i.e", "no", "vol", "ch", "fig", "mt", "ft",
];

/// Whether the word ending at the period `dot` is an abbreviation.
fn ends_with_abbreviation(t: &Text, start: usize, dot: usize) -> bool {
    let mut s = dot;
    while s > start && t.ch(s - 1).is_some_and(|c| !c.is_whitespace() && !matches!(c, '“' | '"' | '(' | '*' | '_')) {
        s -= 1;
    }
    let word: String = (s..dot).filter_map(|j| t.ch(j)).collect::<String>().to_lowercase();
    // A single capital letter is an initial: "J. R. Hale".
    ABBREVIATIONS.contains(&word.as_str()) || (word.chars().count() == 1 && word.chars().all(char::is_alphabetic))
}

/// Paragraphs: runs of non-blank lines, without the final newline.
fn paragraphs(t: &Text) -> Vec<Range<usize>> {
    let n = t.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if t.is_blank_line(i) {
            i = t.line_end(i) + 1;
            continue;
        }
        let start = i;
        let mut end = t.line_end(i);
        while end < n && !t.is_blank_line(end + 1) && end + 1 < n {
            end = t.line_end(end + 1);
        }
        out.push(start..end);
        i = end + 1;
    }
    out
}

/// The blank lines around blank line `i`, as a span from the first one's
/// start to the last one's end.
fn blank_run(t: &Text, i: usize) -> Range<usize> {
    let mut start = t.line_start(i);
    while start > 0 && t.is_blank_line(start - 1) {
        start = t.line_start(start - 1);
    }
    let mut end = t.line_end(i);
    while end < t.len() && end + 1 < t.len() && t.is_blank_line(end + 1) {
        end = t.line_end(end + 1);
    }
    start..end
}

/// Extend a paragraph over the blank lines after it, or before it at the end.
fn with_blank_lines(t: &Text, span: Range<usize>) -> Range<usize> {
    let n = t.len();
    let mut e = span.end;
    while e < n && t.ch(e).is_some_and(char::is_whitespace) {
        e += 1;
    }
    if e < n {
        return span.start..e;
    }
    let mut s = span.start;
    while s > 0 && t.ch(s - 1).is_some_and(char::is_whitespace) {
        s -= 1;
    }
    s..n
}

/// The quoted span around `i`, within its paragraph line. An opening quote
/// with no closing one runs to the end of the paragraph, as in speech that
/// continues into the next paragraph. Off any quote, the next one on the
/// line.
fn dialogue(t: &Text, i: usize, around: bool) -> Option<Range<usize>> {
    let (start, end) = (t.line_start(i), t.line_end(i));
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut open_curly: Vec<usize> = Vec::new();
    let mut open_straight: Option<usize> = None;
    for j in start..end {
        match t.ch(j) {
            Some('“') => open_curly.push(j),
            Some('”') => {
                if let Some(o) = open_curly.pop() {
                    pairs.push((o, j));
                }
            }
            Some('"') => match open_straight.take() {
                Some(o) => pairs.push((o, j)),
                None => open_straight = Some(j),
            },
            _ => {}
        }
    }
    // Unclosed quotes run to the end of the paragraph.
    let close_at_end = |o: usize| (o, end);
    pairs.extend(open_curly.into_iter().map(close_at_end));
    pairs.extend(open_straight.map(close_at_end));

    let containing = pairs.iter().filter(|(o, c)| *o <= i && i <= *c).min_by_key(|(o, c)| c - o);
    let (open, close) = *containing.or_else(|| pairs.iter().filter(|(o, _)| *o > i).min_by_key(|(o, _)| *o))?;
    let has_close = close < end;
    Some(if around {
        open..if has_close { close + 1 } else { close }
    } else {
        open + 1..close
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run a motion on `text` where `|` marks the cursor; return the text
    /// with `|` at the result.
    fn go(marked: &str, motion: Motion) -> String {
        go_n(marked, motion, 1)
    }

    fn go_n(marked: &str, motion: Motion, count: usize) -> String {
        let at = marked.find('|').unwrap();
        let text = marked.replacen('|', "", 1);
        let to = apply(&Text::new(&text, &[]), at, motion, count);
        format!("{}|{}", &text[..to], &text[to..])
    }

    /// The object at `|`, shown with brackets.
    fn obj(marked: &str, object: Object, around: bool) -> String {
        let at = marked.find('|').unwrap();
        let text = marked.replacen('|', "", 1);
        let r = super::object(&Text::new(&text, &[]), at, object, around).unwrap();
        format!("{}[{}]{}", &text[..r.start], &text[r.start..r.end], &text[r.end..])
    }

    #[test]
    fn word_motions() {
        use Motion::*;
        assert_eq!(go("|The ship came in.", NextWordStart), "The |ship came in.");
        assert_eq!(go("The ship came |in.", NextWordStart), "The ship came in|.");
        assert_eq!(go("The ship came |in.", NextLongWordStart), "The ship came in.|");
        assert_eq!(go("The ship |came in.", PrevWordStart), "The |ship came in.");
        assert_eq!(go("The sh|ip came in.", PrevWordStart), "The |ship came in.");
        assert_eq!(go("The |ship came in.", NextWordEnd), "The shi|p came in.");
        assert_eq!(go("The shi|p came in.", NextWordEnd), "The ship cam|e in.");
        assert_eq!(go_n("|The ship came in.", NextWordStart, 3), "The ship came |in.");
        // Across paragraphs, without stopping on the blank line.
        assert_eq!(go("One |two.\n\nThree.", NextLongWordStart), "One two.\n\n|Three.");
    }

    #[test]
    fn apostrophes_belong_to_words() {
        use Motion::*;
        assert_eq!(go("|Mara's ship", NextWordStart), "Mara's |ship");
        assert_eq!(go("|Mara’s ship", NextWordStart), "Mara’s |ship");
        // A closing quote is not an apostrophe.
        assert_eq!(go("'|Yes' she", NextWordStart), "'Yes|' she");
    }

    #[test]
    fn hidden_markers_are_skipped() {
        let text = "A *quiet* day.";
        let t = Text::new(text, &[2..3, 8..9]);
        assert_eq!(apply(&t, 0, Motion::NextWordStart, 1), 3, "lands on q, not on *");
        assert_eq!(apply(&t, 3, Motion::NextWordStart, 1), 10, "then on day");
        assert_eq!(apply(&t, 3, Motion::NextWordEnd, 1), 7, "the t of quiet");
        // Without hiding, the marker is punctuation, as in Vim.
        assert_eq!(apply(&Text::new(text, &[]), 0, Motion::NextWordStart, 1), 2);
    }

    #[test]
    fn line_motions() {
        use Motion::*;
        assert_eq!(go("One.\n  Two th|ree.\nFour.", LineStart), "One.\n|  Two three.\nFour.");
        assert_eq!(go("One.\n  Two th|ree.\nFour.", FirstNonBlank), "One.\n  |Two three.\nFour.");
        assert_eq!(go("One.\n  Two th|ree.\nFour.", LineEnd), "One.\n  Two three|.\nFour.");
        assert_eq!(go("One.\n|\nFour.", LineEnd), "One.\n|\nFour.", "an empty line stays put");
        assert_eq!(go("One.\n\nTw|o.", DocumentStart), "|One.\n\nTwo.");
        assert_eq!(go("O|ne.\n\nTwo.", DocumentEnd), "One.\n\n|Two.");
        assert_eq!(go("Ab|c\nd", Right), "Abc|\nd");
        assert_eq!(go("Abc|\nd", Right), "Abc|\nd", "h and l stay on the line");
        assert_eq!(go("Abc\n|d", Left), "Abc\n|d");
    }

    #[test]
    fn sentence_motions() {
        use Motion::*;
        let text = "|Mr. Hale came in. “Is she here?” he asked. Nobody answered…\n\nLater.";
        assert_eq!(go(text, NextSentence), "Mr. Hale came in. |“Is she here?” he asked. Nobody answered…\n\nLater.");
        assert_eq!(
            go_n(text, NextSentence, 2),
            "Mr. Hale came in. “Is she here?” he asked. |Nobody answered…\n\nLater.",
            "a question inside a quote followed by a lowercase tag still ends the sentence"
        );
        assert_eq!(go_n(text, NextSentence, 4), "Mr. Hale came in. “Is she here?” he asked. Nobody answered…\n\n|Later.");
        assert_eq!(go("One. Two. Thr|ee.", PrevSentence), "One. Two. |Three.");
        assert_eq!(go("One. Two. |Three.", PrevSentence), "One. |Two. Three.");
    }

    #[test]
    fn paragraph_motions() {
        use Motion::*;
        let text = "One a.\nOne b.\n\n\nT|wo.\n\nThree.";
        assert_eq!(go(text, NextParagraph), "One a.\nOne b.\n\n\nTwo.\n\n|Three.");
        assert_eq!(go(text, PrevParagraph), "One a.\nOne b.\n\n\n|Two.\n\nThree.", "first to this paragraph's start");
        assert_eq!(go("One a.\nOne b.\n\n\n|Two.", PrevParagraph), "|One a.\nOne b.\n\n\nTwo.");
        assert_eq!(go("One.\n\n|Two.", PrevParagraph), "|One.\n\nTwo.");
    }

    #[test]
    fn find_on_the_line() {
        let text = "|She said, “No, no.” Then\nno.";
        let at = 0;
        let plain = text.replace('|', "");
        let t = Text::new(&plain, &[]);
        let find = |c, fwd, till, n| super::find(&t, at, c, fwd, till, n).map(|b| &plain[b..]);
        assert_eq!(find(',', true, false, 1), Some(", “No, no.” Then\nno."));
        assert_eq!(find(',', true, false, 2), Some(", no.” Then\nno."));
        assert_eq!(find(',', true, true, 1), Some("d, “No, no.” Then\nno."));
        assert_eq!(find('.', true, false, 2), None, "not past the line");
        let back = |c, till, n| super::find(&t, plain.find("Then").unwrap(), c, false, till, n).map(|b| &plain[b..]);
        assert_eq!(back('o', false, 1), Some("o.” Then\nno."));
        assert_eq!(back('o', true, 1), Some(".” Then\nno."));
        // Repeating t doesn't get stuck next to the same character.
        assert_eq!(super::find(&t, 7, ',', true, true, 1).map(|b| &plain[b..]), Some("o, no.” Then\nno."));
    }

    #[test]
    fn word_objects() {
        assert_eq!(obj("The sh|ip came", Object::Word, false), "The [ship] came");
        assert_eq!(obj("The sh|ip came", Object::Word, true), "The [ship ]came");
        assert_eq!(obj("The ship ca|me", Object::Word, true), "The ship[ came]", "no space after: take the space before");
        assert_eq!(obj("The ship|, then", Object::Word, false), "The ship[,] then");
        assert_eq!(obj("The ship|, then", Object::LongWord, false), "The [ship,] then");
        assert_eq!(obj("A *qu|iet* day", Object::Word, false), "A *[quiet]* day");
    }

    #[test]
    fn sentence_objects() {
        let text = "Mr. Hale came in. He s|at down.  Then he left.";
        assert_eq!(obj(text, Object::Sentence, false), "Mr. Hale came in. [He sat down.]  Then he left.");
        assert_eq!(obj(text, Object::Sentence, true), "Mr. Hale came in. [He sat down.  ]Then he left.");
        assert_eq!(obj("First. La|st.", Object::Sentence, true), "First.[ Last.]");
        assert_eq!(obj("“Go|!” she said. Then.", Object::Sentence, false), "[“Go!” she said.] Then.");
    }

    #[test]
    fn paragraph_objects() {
        let text = "One.\n\nTw|o a.\nTwo b.\n\n\nThree.";
        assert_eq!(obj(text, Object::Paragraph, false), "One.\n\n[Two a.\nTwo b.]\n\n\nThree.");
        assert_eq!(obj(text, Object::Paragraph, true), "One.\n\n[Two a.\nTwo b.\n\n\n]Three.");
        assert_eq!(obj("One.\n\nTw|o.", Object::Paragraph, true), "One.[\n\nTwo.]", "the last paragraph takes the blank lines before it");
        assert_eq!(obj("One.\n|\n\nTwo.", Object::Paragraph, false), "One.\n[\n]\nTwo.");
    }

    #[test]
    fn dialogue_objects() {
        let text = "He said, “Come |here,” and left.";
        assert_eq!(obj(text, Object::Dialogue, false), "He said, “[Come here,]” and left.");
        assert_eq!(obj(text, Object::Dialogue, true), "He said, [“Come here,”] and left.");
        assert_eq!(obj("“A,” he |said, “B.”", Object::Dialogue, false), "“A,” he said, “[B.]”", "the next quote on the line");
        assert_eq!(obj("He said, \"Co|me.\" Then", Object::Dialogue, false), "He said, \"[Come.]\" Then");
        assert_eq!(obj("“It went on and o|n\n\n“And on.”", Object::Dialogue, false), "“[It went on and on]\n\n“And on.”", "unclosed quote runs to the paragraph's end");
        let none = "No quotes |here.".replace('|', "");
        assert_eq!(super::object(&Text::new(&none, &[]), 3, Object::Dialogue, false), None);
    }

    #[test]
    fn line_and_scene_objects() {
        assert_eq!(obj("One.\n  Tw|o.  \nThree.", Object::Line, false), "One.\n  [Two.]  \nThree.");
        assert_eq!(obj("One.\nTw|o.\nThree.", Object::Line, true), "One.\n[Two.\n]Three.");
        assert_eq!(obj("One.\nTh|ree.", Object::Line, true), "One.[\nThree.]");
        assert_eq!(obj("\n\nOne.\n\nTw|o.\n", Object::Scene, false), "\n\n[One.\n\nTwo.]\n");
    }

    #[test]
    fn line_ranges_for_operators() {
        let text = "One.\nTwo.\nThree.";
        let t = Text::new(text, &[]);
        assert_eq!(&text[lines(&t, 6, 0, true)], "Two.\n");
        assert_eq!(&text[lines(&t, 6, 1, true)], "\nTwo.\nThree.", "at the end, the newline before goes");
        assert_eq!(&text[lines(&t, 6, 1, false)], "One.\nTwo.\n");
        assert_eq!(&text[lines(&t, 0, 0, true)], "One.\n");
    }

    #[test]
    fn around_the_cursor_for_focus_mode() {
        let text = "One. Two is here.\n\nThird para.";
        let t = Text::new(text, &[]);
        let at = |s: &str| text.find(s).unwrap();
        let get = |at: usize, object| around_cursor(&t, at, object).map(|r| &text[r]);
        assert_eq!(get(at("Two"), Object::Sentence), Some("Two is here."));
        assert_eq!(get(at("Two") - 1, Object::Sentence), Some("One."), "just after one");
        let spaced = Text::new("One.  Two.", &[]);
        assert_eq!(around_cursor(&spaced, 5, Object::Sentence), None, "between sentences");
        assert_eq!(get(at("\n\n"), Object::Sentence), Some("Two is here."), "just after one");
        assert_eq!(get(3, Object::Sentence), Some("One."));
        assert_eq!(get(at("\n\n"), Object::Paragraph), Some("One. Two is here."));
        assert_eq!(get(at("\n\n") + 1, Object::Paragraph), None, "a blank line");
        assert_eq!(get(text.len(), Object::Paragraph), Some("Third para."));
        assert_eq!(get(text.len(), Object::Sentence), Some("Third para."));
        assert_eq!(get(0, Object::Paragraph), Some("One. Two is here."));
        assert_eq!(around_cursor(&Text::new("", &[]), 0, Object::Paragraph), None);
    }
}
