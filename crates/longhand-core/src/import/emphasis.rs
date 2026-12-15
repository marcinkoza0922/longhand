//! Where the RTF and DOCX importers write emphasis markers. Each character
//! comes with its style, and Markdown only reads `*` as a marker in some
//! places: not after a space, and not between punctuation and a letter on
//! the wrong side (`*wait—*he said` is plain text). So markers sit tight
//! around words, and punctuation that would stop one from counting is left
//! outside the emphasis: `*wait*—he said`.

use std::sync::LazyLock;

use regex::Regex;

/// Character formatting that survives into Markdown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Style {
    pub bold: bool,
    pub italic: bool,
}

impl Style {
    /// What two styles have in common.
    fn and(self, other: Style) -> Style {
        Style { bold: self.bold && other.bold, italic: self.italic && other.italic }
    }
}

/// What a line is made of, as far as markers are concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    Char(char),
    /// Markdown written as is, starting and ending with punctuation: a
    /// footnote reference. Its own style is ignored.
    Opaque,
    /// A line break: emphasis doesn't go across it.
    Break,
}

/// What a marker sees on one side of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Space,
    Punctuation,
    Word,
}

impl Unit {
    fn side(self) -> Side {
        match self {
            Unit::Char(c) if c.is_whitespace() => Side::Space,
            Unit::Char(c) if is_punctuation(c) => Side::Punctuation,
            Unit::Char(_) => Side::Word,
            Unit::Opaque => Side::Punctuation,
            Unit::Break => Side::Space,
        }
    }

    /// Whether the unit is part of a word, with a style of its own.
    fn is_text(self) -> bool {
        match self {
            Unit::Char(c) => !c.is_whitespace(),
            Unit::Opaque | Unit::Break => false,
        }
    }
}

/// Punctuation to CommonMark: Unicode's punctuation and symbols.
fn is_punctuation(c: char) -> bool {
    static PUNCTUATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{P}\p{S}]").expect("a valid pattern"));
    if c.is_ascii() {
        return c.is_ascii_punctuation();
    }
    !c.is_alphanumeric() && PUNCTUATION.is_match(c.encode_utf8(&mut [0; 4]))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Bold,
    Italic,
}

impl Marker {
    const ALL: [Marker; 2] = [Marker::Bold, Marker::Italic];

    fn text(self) -> &'static str {
        match self {
            Marker::Bold => "**",
            Marker::Italic => "*",
        }
    }

    fn on(self, style: Style) -> bool {
        match self {
            Marker::Bold => style.bold,
            Marker::Italic => style.italic,
        }
    }

    fn remove_from(self, style: &mut Style) {
        match self {
            Marker::Bold => style.bold = false,
            Marker::Italic => style.italic = false,
        }
    }
}

/// The markers written before a unit (or at the end): first those that
/// close, then those that open.
#[derive(Debug, Default)]
struct Boundary {
    at: usize,
    close: Vec<Marker>,
    open: Vec<Marker>,
}

/// The markers that give `line` its emphasis, each with the index of the
/// unit it goes before (the line's length for the end), in order.
pub(super) fn markers(line: &[(Unit, Style)]) -> Vec<(usize, String)> {
    let units: Vec<Unit> = line.iter().map(|(unit, _)| *unit).collect();
    let mut styles: Vec<Style> = line.iter().map(|(_, style)| *style).collect();
    let boundaries = loop {
        let boundaries = boundaries(&units, &tighten(&units, &styles));
        // Every round takes formatting off a character, so this ends.
        if !leave_out_punctuation(&units, &mut styles, &boundaries) {
            break boundaries;
        }
    };
    let text = |b: Boundary| (b.at, b.close.iter().chain(&b.open).map(|m| m.text()).collect());
    boundaries.into_iter().map(text).collect()
}

/// The styles with everything between words taking only what the words on
/// both sides of it share, so emphasis starts and ends on a word.
fn tighten(units: &[Unit], styles: &[Style]) -> Vec<Style> {
    let mut out = Vec::with_capacity(units.len());
    // The style of the word before.
    let mut before = Style::default();
    let mut ahead = units.iter().zip(styles).peekable();
    while let Some((unit, style)) = ahead.next() {
        if unit.is_text() {
            before = *style;
            out.push(before);
            continue;
        }
        let mut run = 1;
        let mut broken = *unit == Unit::Break;
        while let Some((unit, _)) = ahead.next_if(|(unit, _)| !unit.is_text()) {
            run += 1;
            broken |= *unit == Unit::Break;
        }
        let after = ahead.peek().map_or(Style::default(), |(_, style)| **style);
        let shared = if broken { Style::default() } else { before.and(after) };
        out.extend(std::iter::repeat_n(shared, run));
    }
    out
}

/// Where markers open and close for `styles`. Of two opened together, the
/// one that lasts longer goes outside, so the other can close without
/// reopening it. One that has to be closed because the one around it ends
/// is opened again at the next word.
fn boundaries(units: &[Unit], styles: &[Style]) -> Vec<Boundary> {
    let mut out = Vec::new();
    let mut opened: Vec<Marker> = Vec::new();
    for (at, (unit, style)) in units.iter().zip(styles).enumerate() {
        let mut boundary = Boundary { at, ..Boundary::default() };
        if let Some(first) = opened.iter().position(|m| !m.on(*style)) {
            boundary.close = opened.drain(first..).rev().collect();
        }
        if unit.is_text() {
            boundary.open = Marker::ALL.into_iter().filter(|m| m.on(*style) && !opened.contains(m)).collect();
            if boundary.open.len() > 1 {
                let rest = styles.get(at..).unwrap_or_default();
                boundary.open.sort_by_key(|m| std::cmp::Reverse(rest.iter().take_while(|s| m.on(**s)).count()));
            }
            opened.extend(&boundary.open);
        }
        if !boundary.close.is_empty() || !boundary.open.is_empty() {
            out.push(boundary);
        }
    }
    if !opened.is_empty() {
        opened.reverse();
        out.push(Boundary { at: units.len(), close: opened, open: Vec::new() });
    }
    out
}

/// Take the emphasis off punctuation that would stop a marker beside it
/// from counting. Whether there was any.
fn leave_out_punctuation(units: &[Unit], styles: &mut [Style], boundaries: &[Boundary]) -> bool {
    let mut changed = false;
    for Boundary { at, close, open } in boundaries {
        let previous = at.checked_sub(1);
        let before = previous.and_then(|i| units.get(i)).map_or(Side::Space, |u| u.side());
        let after = units.get(*at).map_or(Side::Space, |u| u.side());
        let (index, markers) = match (before, after) {
            // `*wait—*he`: nothing closes here.
            (Side::Punctuation, Side::Word) => (previous, close),
            // `he*—wait*`: nothing opens here.
            (Side::Word, Side::Punctuation) => (Some(*at), open),
            _ => continue,
        };
        let style_after = styles.get(*at).copied().unwrap_or_default();
        let Some(style) = index.and_then(|i| styles.get_mut(i)) else { continue };
        for marker in markers {
            // Closed only to be opened again: it isn't what ends here.
            if index == previous && marker.on(style_after) {
                continue;
            }
            changed |= marker.on(*style);
            marker.remove_from(style);
        }
    }
    changed
}

#[cfg(test)]
mod tests;
