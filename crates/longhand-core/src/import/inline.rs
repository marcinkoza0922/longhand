//! A paragraph's runs as Markdown: `*italic*` and `**bold**` placed
//! tightly around words, Markdown-significant characters escaped.

use crate::import::emphasis::{self, Unit};

pub(super) use crate::import::emphasis::Style as Fmt;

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

/// Keep the conventional centered block where alignment is its only
/// property. Other paragraphs use the editable draft prefix.
pub(super) fn block(
    kind: super::split::SourceKind,
    text: String,
    props: crate::draft::Properties,
) -> super::split::SourceBlock {
    use super::split::{SourceBlock, SourceKind};
    if matches!(kind, SourceKind::Paragraph | SourceKind::Centered) && !props.is_empty() {
        if props.attrs(true) == ".para align=center" {
            return SourceBlock::new(SourceKind::Centered, text);
        }
        SourceBlock::new(SourceKind::Paragraph, format!("{}{text}", props.prefix()))
    } else {
        SourceBlock::new(kind, text)
    }
}

/// The smallest parts a paragraph is written from.
#[derive(Debug, Clone, Copy)]
enum Atom<'a> {
    Char(char),
    /// White space between words.
    Space,
    Raw(&'a str),
    Break,
}

impl Atom<'_> {
    fn unit(self) -> Unit {
        match self {
            Atom::Char(c) => Unit::Char(c),
            Atom::Space => Unit::Char(' '),
            Atom::Raw(_) => Unit::Opaque,
            Atom::Break => Unit::Break,
        }
    }
}

/// Render `pieces` (with no page breaks among them) as Markdown.
///
/// Whitespace always lies outside the markers, and a format that goes on
/// across runs is written once, so the result is `*a b*`, never `*a* *b*`
/// or `*a**b*` (`emphasis`). A line break becomes `\` and a new line, or a
/// space in a heading (`one_line`).
pub(super) fn render(pieces: &[Piece], one_line: bool) -> String {
    let atoms = atoms(pieces, one_line);
    let units: Vec<(Unit, Fmt)> = atoms.iter().map(|(atom, fmt)| (atom.unit(), *fmt)).collect();
    let mut markers = emphasis::markers(&units).into_iter().peekable();
    let mut out = String::new();
    let mut ahead = atoms.as_slice();
    let mut at = 0;
    while let Some(((atom, _), after)) = ahead.split_first() {
        if let Some((_, marker)) = markers.next_if(|(i, _)| *i == at) {
            out.push_str(&marker);
        }
        match atom {
            Atom::Char(c) => {
                let next = after.first().and_then(|(next, _)| match next {
                    Atom::Char(next) => Some(*next),
                    Atom::Space | Atom::Raw(_) | Atom::Break => None,
                });
                if is_syntax(*c, next) {
                    out.push('\\');
                }
                out.push(*c);
            }
            Atom::Raw(raw) => out.push_str(raw),
            Atom::Space => {
                let skip = out.is_empty() || out.ends_with(['\n', ' ']);
                // Trailing spaces, before a line break or the end, are dropped.
                let trailing = after.first().is_none_or(|(a, _)| matches!(a, Atom::Break));
                if !skip && !trailing {
                    out.push(' ');
                }
            }
            Atom::Break => {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push_str("\\\n");
                }
            }
        }
        ahead = after;
        at += 1;
    }
    // Those that close at the end.
    out.extend(markers.map(|(_, marker)| marker));
    while let Some(rest) = out.strip_suffix("\\\n") {
        out.truncate(rest.len());
    }
    let out = out.trim_end();
    out.split('\n').map(escape_line_start).collect::<Vec<_>>().join("\n")
}

fn atoms(pieces: &[Piece], one_line: bool) -> Vec<(Atom<'_>, Fmt)> {
    let mut out = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Text(text, fmt) => {
                out.extend(text.chars().map(|c| (if is_space(c) { Atom::Space } else { Atom::Char(c) }, *fmt)));
            }
            Piece::Raw(raw) => out.push((Atom::Raw(raw), Fmt::default())),
            Piece::Break if one_line => out.push((Atom::Space, Fmt::default())),
            Piece::Break => out.push((Atom::Break, Fmt::default())),
            Piece::PageBreak => {}
        }
    }
    // Collapse runs once, including whitespace between HTML tags. Looking
    // ahead for the next word at every space is quadratic on large pastes.
    out.dedup_by(|(a, _), (b, _)| matches!((a, b), (Atom::Space, Atom::Space)));
    out
}

/// Whitespace between words: any run of it becomes one space. No-break
/// spaces are kept, as part of the words.
fn is_space(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{202f}' | '\u{2007}')
}

/// Whether `c`, before `next`, is Markdown syntax anywhere in a line.
fn is_syntax(c: char, next: Option<char>) -> bool {
    match c {
        '\\' | '*' | '_' | '`' | '[' | ']' => true,
        // `<` starts an autolink or HTML only before a letter, `/`, `!` or `?`.
        '<' => next.is_some_and(|n| n.is_ascii_alphabetic() || matches!(n, '/' | '!' | '?')),
        _ => false,
    }
}

/// Escape what would start a block at the start of a line: `#`, `>`, a
/// list marker, a setext underline, a fence.
fn escape_line_start(line: &str) -> String {
    let needs = line.starts_with(['#', '>'])
        || line.starts_with(":::")
        || line.starts_with("~~~")
        || line.strip_prefix(['-', '+']).is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
        || (!line.is_empty() && line.chars().all(|c| c == '-' || c == ' '))
        || (!line.is_empty() && line.chars().all(|c| c == '=' || c == ' '));
    if needs {
        return format!("\\{line}");
    }
    // "1984. It was cold": an ordered list to CommonMark.
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=9).contains(&digits)
        && let Some((number, rest)) = line.split_at_checked(digits)
        && rest.strip_prefix(['.', ')']).is_some_and(|after| after.is_empty() || after.starts_with([' ', '\t']))
    {
        return format!("{number}\\{rest}");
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
    fn punctuation_beside_a_letter_goes_outside() {
        assert_eq!(md(&[it("wait—"), text("he said")]), "*wait*—he said");
        assert_eq!(md(&[it("wait"), it("—"), text("he said")]), "*wait*—he said");
        assert_eq!(md(&[it("Wait!"), Piece::Raw("[^1]".into()), text("he said")]), "*Wait!*[^1]he said");
        assert_eq!(md(&[it("wait—"), Piece::Break, text("he said")]), "*wait—*\\\nhe said");
        assert_eq!(md(&[text("a"), it("\u{a0}b")]), "a\u{a0}*b*");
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
