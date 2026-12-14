//! A paragraph's runs as Markdown: `*italic*` and `**bold**` placed
//! tightly around words, Markdown-significant characters escaped.

/// The formatting of a piece of text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Fmt {
    pub bold: bool,
    pub italic: bool,
}

/// What a paragraph is made of, in order.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Piece {
    Text(String, Fmt),
    /// Markdown written as is: a footnote reference.
    Raw(String),
    /// A line break inside the paragraph.
    Break,
    PageBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Bold,
    Italic,
}

impl Marker {
    fn text(self) -> &'static str {
        match self {
            Self::Bold => "**",
            Self::Italic => "*",
        }
    }

    fn on(self, fmt: Fmt) -> bool {
        match self {
            Self::Bold => fmt.bold,
            Self::Italic => fmt.italic,
        }
    }
}

#[derive(Debug)]
enum Atom<'a> {
    /// Text without whitespace, escaped.
    Word(String, Fmt),
    Space,
    Raw(&'a str),
    Break,
}

/// Render `pieces` (with no page breaks among them) as Markdown.
///
/// Whitespace always lies outside the markers, and a format that goes on
/// across runs is written once, so the result is `*a b*`, never `*a* *b*`
/// or `*a**b*`. A line break becomes `\` and a new line, or a space in a
/// heading (`one_line`).
pub(super) fn render(pieces: &[Piece], one_line: bool) -> String {
    let atoms = atoms(pieces, one_line);
    let mut out = String::new();
    let mut open: Vec<Marker> = Vec::new();
    for (i, atom) in atoms.iter().enumerate() {
        match atom {
            Atom::Word(word, fmt) => {
                set_format(&mut out, &mut open, *fmt, &atoms[i..]);
                out.push_str(word);
            }
            Atom::Raw(raw) => {
                close_to(&mut out, &mut open, next_format(&atoms[i + 1..]).unwrap_or_default());
                out.push_str(raw);
            }
            Atom::Space => {
                // Close what the next word doesn't have before the space.
                let next = next_format(&atoms[i + 1..]);
                close_to(&mut out, &mut open, next.unwrap_or_default());
                let skip = out.is_empty() || out.ends_with(['\n', ' ']);
                // Trailing spaces, before a line break or the end, are dropped.
                let next = atoms[i + 1..].iter().find(|a| !matches!(a, Atom::Space));
                let trailing = next.is_none_or(|a| matches!(a, Atom::Break));
                if !skip && !trailing {
                    out.push(' ');
                }
            }
            Atom::Break => {
                close_to(&mut out, &mut open, Fmt::default());
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push_str("\\\n");
                }
            }
        }
    }
    close_to(&mut out, &mut open, Fmt::default());
    while let Some(rest) = out.strip_suffix("\\\n") {
        out.truncate(rest.len());
    }
    let out = out.trim_end();
    out.split('\n').map(escape_line_start).collect::<Vec<_>>().join("\n")
}

fn atoms(pieces: &[Piece], one_line: bool) -> Vec<Atom<'_>> {
    let mut out = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Text(text, fmt) => {
                let mut start = 0;
                let mut in_space = None;
                for (i, c) in text.char_indices() {
                    let space = is_space(c);
                    if in_space != Some(space) {
                        if i > start {
                            out.push(atom(&text[start..i], in_space == Some(true), *fmt));
                        }
                        start = i;
                        in_space = Some(space);
                    }
                }
                if start < text.len() {
                    out.push(atom(&text[start..], in_space == Some(true), *fmt));
                }
            }
            Piece::Raw(raw) => out.push(Atom::Raw(raw)),
            Piece::Break if one_line => out.push(Atom::Space),
            Piece::Break => out.push(Atom::Break),
            Piece::PageBreak => {}
        }
    }
    out
}

fn atom(text: &str, space: bool, fmt: Fmt) -> Atom<'_> {
    if space { Atom::Space } else { Atom::Word(escape(text), fmt) }
}

/// Whitespace between words: any run of it becomes one space. No-break
/// spaces are kept, as part of the words.
fn is_space(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{202f}' | '\u{2007}')
}

/// The format of the next word, unless a line break comes first.
fn next_format(ahead: &[Atom]) -> Option<Fmt> {
    ahead
        .iter()
        .find_map(|a| match a {
            Atom::Word(_, fmt) => Some(Some(*fmt)),
            Atom::Break => Some(None),
            _ => None,
        })
        .flatten()
}

/// Close the open markers `target` doesn't have, and the ones opened
/// inside them.
fn close_to(out: &mut String, open: &mut Vec<Marker>, target: Fmt) {
    if let Some(pos) = open.iter().position(|m| !m.on(target)) {
        for marker in open.drain(pos..).rev() {
            out.push_str(marker.text());
        }
    }
}

/// Make `fmt` the open format before the first of `ahead` (a word with
/// that format). Of two markers opened together, the one that lasts
/// longer goes outside, so the other can close without reopening it.
fn set_format(out: &mut String, open: &mut Vec<Marker>, fmt: Fmt, ahead: &[Atom]) {
    close_to(out, open, fmt);
    let lasts = |marker: Marker| {
        ahead
            .iter()
            .filter_map(|a| match a {
                Atom::Word(_, f) => Some(marker.on(*f)),
                Atom::Break => Some(false),
                _ => None,
            })
            .take_while(|on| *on)
            .count()
    };
    let mut missing: Vec<Marker> =
        [Marker::Bold, Marker::Italic].into_iter().filter(|m| m.on(fmt) && !open.contains(m)).collect();
    missing.sort_by_key(|m| std::cmp::Reverse(lasts(*m)));
    for marker in missing {
        out.push_str(marker.text());
        open.push(marker);
    }
}

/// Escape the characters that are Markdown syntax anywhere in a line.
pub(super) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' | '*' | '_' | '`' | '[' | ']' => {
                out.push('\\');
                out.push(c);
            }
            // `<` starts an autolink or HTML only before a letter, `/`, `!` or `?`.
            '<' if chars.peek().is_some_and(|n| n.is_ascii_alphabetic() || matches!(n, '/' | '!' | '?')) => {
                out.push_str("\\<");
            }
            c => out.push(c),
        }
    }
    out
}

/// Escape what would start a block at the start of a line: `#`, `>`, a
/// list marker, a setext underline, a fence.
fn escape_line_start(line: &str) -> String {
    let needs = line.starts_with(['#', '>'])
        || line.starts_with(":::")
        || line.starts_with("~~~")
        || (line.starts_with(['-', '+']) && line[1..].starts_with([' ', '\t']))
        || (line.starts_with(['-', '+']) && line.len() == 1)
        || (!line.is_empty() && line.chars().all(|c| c == '-' || c == ' '))
        || (!line.is_empty() && line.chars().all(|c| c == '=' || c == ' '));
    if needs {
        return format!("\\{line}");
    }
    // "1984. It was cold": an ordered list to CommonMark.
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=9).contains(&digits) {
        let rest = &line[digits..];
        if rest.starts_with(['.', ')']) && (rest.len() == 1 || rest[1..].starts_with([' ', '\t'])) {
            return format!("{}\\{rest}", &line[..digits]);
        }
    }
    line.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Piece {
        Piece::Text(s.into(), Fmt::default())
    }
    fn it(s: &str) -> Piece {
        Piece::Text(s.into(), Fmt { italic: true, bold: false })
    }
    fn bold(s: &str) -> Piece {
        Piece::Text(s.into(), Fmt { italic: false, bold: true })
    }
    fn both(s: &str) -> Piece {
        Piece::Text(s.into(), Fmt { italic: true, bold: true })
    }
    fn md(pieces: &[Piece]) -> String {
        render(pieces, false)
    }

    #[test]
    fn markers_hug_the_words() {
        assert_eq!(
            md(&[text("The ship came in "), it("on the "), it("evening "), text("tide.")]),
            "The ship came in *on the evening* tide."
        );
        assert_eq!(md(&[it(" spaced out ")]), "*spaced out*");
        assert_eq!(md(&[text("a"), bold(" b "), text("c")]), "a **b** c");
    }

    #[test]
    fn adjacent_runs_with_one_format_merge() {
        assert_eq!(md(&[it("a"), it("b")]), "*ab*");
        assert_eq!(md(&[it("one "), bold(" "), it("two")]), "*one two*");
    }

    #[test]
    fn nested_formats_close_without_reopening() {
        assert_eq!(md(&[it("very "), both("bold"), it(" words")]), "*very **bold** words*");
        assert_eq!(md(&[both("all"), it(" then")]), "***all** then*");
        assert_eq!(md(&[bold("Loud "), both("and slanted")]), "**Loud *and slanted***");
        assert_eq!(md(&[it("x"), both("y"), it("z")]), "*x**y**z*");
    }

    #[test]
    fn escapes_markdown_characters() {
        assert_eq!(
            md(&[text("2*3 = [six] and snake_case `code` \\ <b> a < b")]),
            "2\\*3 = \\[six\\] and snake\\_case \\`code\\` \\\\ \\<b> a < b"
        );
        assert_eq!(md(&[text("# not a heading")]), "\\# not a heading");
        assert_eq!(md(&[text("> not a quote")]), "\\> not a quote");
        assert_eq!(md(&[text("- not a list")]), "\\- not a list");
        assert_eq!(md(&[text("1984. It was cold")]), "1984\\. It was cold");
        assert_eq!(md(&[text("1984 was cold")]), "1984 was cold");
        assert_eq!(md(&[text("***")]), "\\*\\*\\*");
        assert_eq!(md(&[text("---")]), "\\---");
        assert_eq!(md(&[text("::: centered")]), "\\::: centered");
        assert_eq!(md(&[text("-dash")]), "-dash");
    }

    #[test]
    fn line_breaks_and_footnotes() {
        let pieces = [text("Dear Mara, "), Piece::Break, text("  # Come home."), Piece::Break];
        assert_eq!(md(&pieces), "Dear Mara,\\\n\\# Come home.");
        assert_eq!(render(&pieces, true), "Dear Mara, # Come home.");
        assert_eq!(md(&[it("so it was"), Piece::Raw("[^1]".into()), text(".")]), "*so it was*[^1].");
        assert_eq!(md(&[it("so "), Piece::Raw("[^1]".into()), it(" it was")]), "*so [^1] it was*");
        assert_eq!(md(&[Piece::Break, it("x"), Piece::Break, Piece::Break]), "*x*");
    }

    #[test]
    fn whitespace_is_one_space() {
        assert_eq!(md(&[text("\tIndented"), text("\tthen  and\nnow")]), "Indented then and now");
        assert_eq!(md(&[text("«\u{a0}Oui\u{a0}»")]), "«\u{a0}Oui\u{a0}»");
    }
}
