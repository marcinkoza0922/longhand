//! Atoms to Longhand's Markdown: paragraphs separated by blank lines, line
//! breaks as a backslash at the end of the line, `*italic*`, `**bold**`
//! and `***both***`, with the markers tight around the words. Characters
//! that would change the meaning of the text in Markdown are escaped, but
//! only where they would: the text should stay readable.

use super::{Atom, Style};
use crate::import::emphasis::{self, Unit};

/// Write `atoms` as Markdown, ending with a newline unless empty.
pub(super) fn write(atoms: &[Atom]) -> String {
    let mut blocks: Vec<String> = Vec::new();
    for paragraph in atoms.split(|a| *a == Atom::Par) {
        // Lines of the paragraph, trimmed; an empty line between two lines
        // splits the paragraph, since a blank line would in Markdown.
        let mut lines: Vec<Vec<(char, Style)>> = Vec::new();
        let mut flush = |lines: &mut Vec<Vec<(char, Style)>>| {
            if !lines.is_empty() {
                blocks.push(block(lines));
                lines.clear();
            }
        };
        for line in paragraph.split(|a| *a == Atom::Line) {
            let chars = trim(line);
            if chars.is_empty() {
                flush(&mut lines);
            } else {
                lines.push(chars);
            }
        }
        flush(&mut lines);
    }
    if blocks.is_empty() {
        return String::new();
    }
    let mut out = blocks.join("\n\n");
    out.push('\n');
    out
}

/// A line's characters without the whitespace at its ends.
fn trim(line: &[Atom]) -> Vec<(char, Style)> {
    let chars: Vec<(char, Style)> = line
        .iter()
        .filter_map(|a| match a {
            Atom::Char(c, s) => Some((*c, *s)),
            Atom::Line | Atom::Par => None,
        })
        .collect();
    let start = chars.iter().position(|(c, _)| !c.is_whitespace()).unwrap_or(chars.len());
    let end = chars.iter().rposition(|(c, _)| !c.is_whitespace()).map_or(start, |i| i + 1);
    chars.get(start..end).unwrap_or_default().to_vec()
}

/// A paragraph of one or more lines.
fn block(lines: &[Vec<(char, Style)>]) -> String {
    if let [line] = lines
        && is_scene_break(line) {
            return "***".into();
        }
    let lines: Vec<String> = lines.iter().map(|line| write_line(line)).collect();
    lines.join("\\\n")
}

/// A line that is only a scene-break ornament: `#`, `* * *`, `***`, `---`,
/// `~~~`, `⁂`. Kept as a scene break (`***`) rather than escaped.
fn is_scene_break(line: &[(char, Style)]) -> bool {
    let marks: Vec<char> = line.iter().map(|(c, _)| *c).filter(|c| !c.is_whitespace()).collect();
    match marks.as_slice() {
        ['#'] | ['⁂'] => true,
        marks => marks.len() >= 3 && marks.iter().all(|c| matches!(c, '*' | '-' | '_' | '~' | '=' | '#' | '•' | '·')),
    }
}

/// One line, trimmed and non-empty, with its emphasis and escapes.
fn write_line(line: &[(char, Style)]) -> String {
    let chars: Vec<char> = line.iter().map(|(c, _)| *c).collect();
    let units: Vec<(Unit, Style)> = line.iter().map(|(c, style)| (Unit::Char(*c), *style)).collect();
    let mut markers = emphasis::markers(&units).into_iter().peekable();
    let escapes = Escapes::new(&chars);

    let mut out = String::with_capacity(chars.len() + 8);
    // One past the end, for the markers that close there.
    for i in 0..=chars.len() {
        if let Some((_, marker)) = markers.next_if(|(at, _)| *at == i) {
            out.push_str(&marker);
        }
        escapes.write(&chars, i, &mut out);
    }
    out
}

/// What escaping a line needs, worked out once for the line.
struct Escapes {
    /// The index of the last `]` that could close a link or a span
    /// (followed by `(`, `[`, `{` or `:`): a `[` before it is escaped.
    last_link_close: Option<usize>,
    /// The first character of a line that would start a block: a heading,
    /// a quote, a list item, a thematic break, a fence.
    escape_first: bool,
    /// `1.` or `1)` at the start: the index of the `.` or `)` to escape.
    list_number_end: Option<usize>,
}

impl Escapes {
    fn new(chars: &[char]) -> Self {
        let last_link_close = chars.windows(2).rposition(|w| matches!(w, [']', '(' | '[' | '{' | ':']));
        let first = chars.first().copied().unwrap_or(' ');
        let second = chars.get(1).copied();
        let all_same = |c: char| chars.iter().all(|&x| x == c || x == ' ');
        let escape_first = match first {
            '#' | '>' => true,
            '+' | '-' => second.is_none_or(char::is_whitespace) || all_same(first),
            '=' => all_same('='),
            ':' => chars.starts_with(&[':', ':', ':']),
            _ => false,
        };
        let digits = chars.iter().take_while(|c| c.is_ascii_digit()).count();
        let list_number_end = (digits > 0
            && digits <= 9
            && matches!(chars.get(digits), Some('.' | ')'))
            && chars.get(digits + 1).is_none_or(|c| c.is_whitespace()))
        .then_some(digits);
        Self { last_link_close, escape_first, list_number_end }
    }

    fn write(&self, chars: &[char], i: usize, out: &mut String) {
        let Some(&c) = chars.get(i) else { return };
        let prev = i.checked_sub(1).and_then(|j| chars.get(j)).copied();
        let next = chars.get(i + 1).copied();
        let escape = match c {
            '\\' | '*' | '`' => true,
            // Inside a word, `_` can't start or end emphasis.
            '_' => !(prev.is_some_and(char::is_alphanumeric) && next.is_some_and(char::is_alphanumeric)),
            '<' => next.is_some_and(|n| n.is_ascii_alphabetic() || matches!(n, '/' | '!' | '?')),
            '&' => is_entity(chars.get(i + 1..).unwrap_or_default()),
            '[' => next == Some('^') || self.last_link_close.is_some_and(|j| j > i),
            '~' => prev == Some('~') || next == Some('~'),
            _ => false,
        } || (i == 0 && self.escape_first)
            || self.list_number_end == Some(i);
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
}

/// Whether the text after a `&` reads as an HTML entity (`&amp;`, `&#38;`).
fn is_entity(rest: &[char]) -> bool {
    let name_len = rest.iter().take(32).take_while(|c| c.is_ascii_alphanumeric() || **c == '#').count();
    name_len > 0 && rest.get(name_len) == Some(&';')
}
