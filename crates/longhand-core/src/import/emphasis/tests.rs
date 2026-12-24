//! Tests for where emphasis markers go, read back with the app's parser.
use super::*;
use crate::manuscript::{self, Block, Inline};

const PLAIN: Style = Style { bold: false, italic: false };
const BOLD: Style = Style { bold: true, italic: false };
const ITALIC: Style = Style { bold: false, italic: true };
const BOTH: Style = Style { bold: true, italic: true };

/// `runs` with their markers, nothing escaped.
fn write(runs: &[(&str, Style)]) -> String {
    let line: Vec<(char, Style)> = runs.iter().flat_map(|(text, s)| text.chars().map(|c| (c, *s))).collect();
    write_chars(&line)
}

fn write_chars(line: &[(char, Style)]) -> String {
    let units: Vec<(Unit, Style)> = line.iter().map(|(c, s)| (Unit::Char(*c), *s)).collect();
    let mut markers = markers(&units).into_iter().peekable();
    let mut out = String::new();
    for i in 0..=line.len() {
        out.extend(markers.next_if(|(at, _)| *at == i).map(|(_, marker)| marker));
        out.extend(line.get(i).map(|(c, _)| *c));
    }
    out
}

#[test]
fn punctuation_that_would_stop_a_marker_goes_outside() {
    assert_eq!(write(&[("wait—", ITALIC), ("he said", PLAIN)]), "*wait*—he said");
    assert_eq!(write(&[("he said", PLAIN), ("—wait", ITALIC)]), "he said—*wait*");
    assert_eq!(write(&[("no!", BOLD), ("he said", PLAIN)]), "**no**!he said");
    assert_eq!(write(&[("no", PLAIN), ("€5", BOLD)]), "no€**5**");
    // Only as much as needed.
    assert_eq!(write(&[("what?!", ITALIC), ("he said", PLAIN)]), "*what?*!he said");
    // A dash on its own can't be emphasized inside a word.
    assert_eq!(write(&[("a", PLAIN), ("—", ITALIC), ("b", PLAIN)]), "a—b");
    assert_eq!(write(&[("wait —", ITALIC), ("he said", PLAIN)]), "*wait* —he said");
    // What goes on around it stays.
    assert_eq!(write(&[("so ", BOLD), ("wait—", BOTH), ("he said", BOLD)]), "**so *wait*—he said**");
    assert_eq!(write(&[("wait—", BOTH), ("he said", ITALIC)]), "***wait**—he said*");
}

#[test]
fn punctuation_stays_inside_where_it_can() {
    assert_eq!(write(&[("wait—", ITALIC), (" he said", PLAIN)]), "*wait—* he said");
    assert_eq!(write(&[("“", PLAIN), ("Wait!", ITALIC), ("” he said", PLAIN)]), "“*Wait!*” he said");
    assert_eq!(write(&[("“Wait!”", ITALIC)]), "*“Wait!”*");
    assert_eq!(write(&[("un", PLAIN), ("believ", ITALIC), ("able", PLAIN)]), "un*believ*able");
}

/// The text and style of every character, as the app's parser reads it.
fn read(markdown: &str) -> Vec<(char, Style)> {
    fn inlines(content: &[Inline], style: Style, out: &mut Vec<(char, Style)>) {
        for inline in content {
            match inline {
                Inline::Text(t) | Inline::Raw(t) => out.extend(t.chars().map(|c| (c, style))),
                Inline::Emphasis(c) => inlines(c, Style { italic: true, ..style }, out),
                Inline::Strong(c) => inlines(c, Style { bold: true, ..style }, out),
                Inline::Styled(..) | Inline::SmallCaps(_) | Inline::Image(_) | Inline::Note(_) | Inline::LineBreak => panic!("{inline:?}"),
            }
        }
    }
    let mut out = Vec::new();
    for block in manuscript::parse(markdown).blocks {
        let Block::Paragraph(content) = block else { panic!("{block:?}") };
        inlines(&content, PLAIN, &mut out);
    }
    out
}

/// Every line of five characters, in nearly every combination of styles: the
/// text is kept, letters have their emphasis, and nothing has more than it had.
#[test]
fn every_short_line_reads_back() {
    let mut cells = vec![(' ', PLAIN)];
    cells.extend(['a', '—'].iter().flat_map(|c| [PLAIN, BOLD, ITALIC, BOTH].map(|s| (*c, s))));
    let mut wrong = Vec::new();
    let mut lines = 0;
    for n in 0..cells.len().pow(5) {
        let line: Vec<(char, Style)> = (0..5).map(|i| cells[n / cells.len().pow(i) % cells.len()]).collect();
        if line[0].0 == ' ' || line[4].0 == ' ' || line.windows(2).any(|w| w[0].0 == ' ' && w[1].0 == ' ') {
            continue;
        }
        // Markdown itself can't always tell where `*` or `**` ends when only
        // one of the two stops or starts inside a word (`*a **b*****c**`).
        let one_of_both = |a: Style, b: Style| a != b && (a == BOTH || b == BOTH) && a != PLAIN && b != PLAIN;
        if line.windows(2).any(|w| w[0].0 != ' ' && w[1].0 != ' ' && one_of_both(w[0].1, w[1].1)) {
            continue;
        }
        lines += 1;
        let markdown = write_chars(&line);
        let back = read(&markdown);
        let same = back.len() == line.len()
            && back.iter().zip(&line).all(|((c, s), (was, style))| {
                c == was && (*c == ' ' || s == style || (*c == '—' && s.and(*style) == *s))
            });
        if !same {
            wrong.push(markdown);
        }
    }
    assert!(wrong.is_empty(), "{} of {lines}: {:?}", wrong.len(), &wrong[..wrong.len().min(40)]);
}
