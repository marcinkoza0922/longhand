//! Text objects: the word, sentence, paragraph, dialogue, line or scene
//! around a position, inner or with the space around it, and how prose
//! splits into sentences and paragraphs (which the motions use too).

use std::ops::Range;

use super::{Class, Text, line_range};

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
        other @ (Object::Word | Object::LongWord | Object::Dialogue | Object::Line | Object::Scene) => {
            return self::object(text, at, other, false);
        }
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
pub(super) fn sentences(t: &Text) -> Vec<Range<usize>> {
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
pub(super) fn paragraphs(t: &Text) -> Vec<Range<usize>> {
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
