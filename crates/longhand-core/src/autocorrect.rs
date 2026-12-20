//! Typographic autocorrect as the writer types
//! (`docs/design/editor/writing-aids.md`): curly quotes, apostrophes,
//! em dashes and ellipses.
//!
//! [`correct`] is given the text and the cursor just after a typed
//! character, and says what to replace, if anything. It works on the
//! Markdown source with UTF-8 byte offsets, like the editor.
//!
//! The rules:
//!
//! - `"` and `'` open (`“`, `‘`) at the start of the text or a line, after a
//!   space, an opening bracket or another opening quote, and close (`”`,
//!   `’`) after anything else. Emphasis markers (`*`, `_`) are looked past:
//!   `*"` at the start of a line opens, `word*"` closes.
//! - After an em or en dash, a quote closes if one of its kind is open in
//!   the paragraph (“I was going to—” she broke off), and opens otherwise
//!   (He stopped—“No!”).
//! - An apostrophe is the closing single quote: `'` after a letter or digit
//!   is `’` (don’t, Mara’s, the boys’).
//! - An apostrophe can't be told from an opening quote while it is typed at
//!   the start of a word, so it opens; when the word ends (a space or
//!   punctuation is typed), a few known elisions turn it into an
//!   apostrophe: ’tis, ’twas, ’twere, ’twould, ’twill, ’twixt (any case),
//!   ’em, ’til, ’cause, ’bout, rock ’n’ roll (lowercase), and two digits
//!   with an optional `s` (’90s, ’05). So a single-quoted ‘90 days’ comes
//!   out as ’90 days’: Backspace right after fixes it.
//! - `--` becomes `—`, except in `<!--`. A `—` alone on its line followed by
//!   a `-` becomes `---`, so a thematic break or a YAML fence can still be
//!   typed.
//! - `...` becomes `…`.
//! - A character escaped with a backslash (`\"`) is left as typed.
//! - Nothing is corrected in frontmatter, code blocks (fenced or indented),
//!   inline code (from an opening backtick on, even before it is closed)
//!   or HTML comments.

use std::ops::Range;

/// A replacement for the text before the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    /// Byte range to replace; it ends at the cursor.
    pub range: Range<usize>,
    /// What replaces it.
    pub text: String,
}

/// The correction to make after the character ending at `cursor` was typed
/// into `text`, if any.
pub fn correct(text: &str, cursor: usize) -> Option<Correction> {
    let upto = text.get(..cursor)?;
    let typed = upto.chars().next_back()?;
    let at = cursor - typed.len_utf8();
    let before = text.get(..at)?;

    // Replacements, in order, each a range of `text` and its new text.
    let mut edits: Vec<(Range<usize>, &str)> = Vec::new();
    if ends_word(typed)
        && let Some(quote) = elision(before)
    {
        edits.push((quote..quote + '‘'.len_utf8(), "’"));
    }
    match typed {
        '"' => edits.push((at..cursor, if opens(before, Quote::Double) { "“" } else { "”" })),
        '\'' => edits.push((at..cursor, if opens(before, Quote::Single) { "‘" } else { "’" })),
        '-' if before.strip_suffix('-').is_some_and(|rest| !escaped(rest)) && !before.ends_with("<!-") => {
            edits.push((at - 1..cursor, "—"));
        }
        '-' if before.ends_with('—') && line_before(before) == "—" => {
            edits.push((at - '—'.len_utf8()..cursor, "---"));
        }
        '.' if before.strip_suffix("..").is_some_and(|rest| !escaped(rest)) => edits.push((at - 2..cursor, "…")),
        _ => {}
    }
    let start = edits.first()?.0.start;
    // Check the surrounding Markdown only for an actual correction. Finding
    // open comments and code fences can scan the entire scene up to the key.
    if escaped(before) || !is_prose(text, at) {
        return None;
    }
    let mut out = String::new();
    let mut pos = start;
    for (range, new) in edits {
        out.push_str(text.get(pos..range.start)?);
        out.push_str(new);
        pos = range.end;
    }
    out.push_str(text.get(pos..cursor)?);
    Some(Correction { range: start..cursor, text: out })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Quote {
    Double,
    Single,
}

/// Whether a quote typed after `before` opens.
fn opens(before: &str, quote: Quote) -> bool {
    // Look past emphasis markers: `*"` opens at a line's start, `word*"` closes.
    let trimmed = before.trim_end_matches(['*', '_']);
    match trimmed.chars().next_back() {
        None => true,
        Some(c) if c.is_whitespace() => true,
        Some('(' | '[' | '{' | '<' | '“' | '‘') => true,
        Some('—' | '–') => !open_in_paragraph(paragraph_before(before), quote),
        Some(_) => false,
    }
}

/// Whether a quote of this kind is left open in `paragraph`.
fn open_in_paragraph(paragraph: &str, quote: Quote) -> bool {
    match quote {
        Quote::Double => {
            let opened = paragraph.matches('“').count();
            let closed = paragraph.matches('”').count();
            opened > closed
        }
        Quote::Single => {
            // `’` is also the apostrophe; one between letters (don’t)
            // closes nothing.
            let chars: Vec<char> = paragraph.chars().collect();
            let mut open = false;
            for (i, &c) in chars.iter().enumerate() {
                if c == '‘' {
                    open = true;
                } else if c == '’' {
                    let letter = |j: Option<usize>| j.and_then(|j| chars.get(j)).is_some_and(|c| c.is_alphanumeric());
                    if !(letter(i.checked_sub(1)) && letter(Some(i + 1))) {
                        open = false;
                    }
                }
            }
            open
        }
    }
}

/// Whether typing `c` ends the word before it.
fn ends_word(c: char) -> bool {
    !c.is_alphanumeric() && c != '\'' && c != '’'
}

/// Elisions written with a leading apostrophe, which typing opens as a
/// quote: matched in any case.
const ELISIONS_ANY_CASE: &[&str] = &["tis", "twas", "twere", "twould", "twill", "twixt"];
/// Matched only in lowercase, since a quotation may start with the word.
const ELISIONS_LOWERCASE: &[&str] = &["em", "til", "cause", "bout", "n’"];

/// If `before` ends with a word that is an elision opened as a quote
/// (`‘tis`), where that `‘` is.
fn elision(before: &str) -> Option<usize> {
    let word_start =
        before.char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '’').last().map(|(i, _)| i)?;
    let (head, word) = before.split_at_checked(word_start)?;
    let rest = head.strip_suffix('‘')?;
    let quote = rest.len();
    let after_boundary = match rest.chars().next_back() {
        None => true,
        Some(c) => c.is_whitespace() || matches!(c, '(' | '[' | '{' | '“' | '—' | '–' | '*' | '_'),
    };
    if !after_boundary {
        return None;
    }
    let digits = word.trim_end_matches('s');
    let year = digits.len() == 2 && digits.chars().all(|c| c.is_ascii_digit()) && word.len() <= 3;
    let known = ELISIONS_ANY_CASE.iter().any(|e| word.eq_ignore_ascii_case(e)) || ELISIONS_LOWERCASE.contains(&word);
    (year || known).then_some(quote)
}

/// Whether the character before `before`'s end is escaped with a backslash.
fn escaped(before: &str) -> bool {
    let slashes = before.len() - before.trim_end_matches('\\').len();
    slashes % 2 == 1
}

/// The part of `before` on its last line.
fn line_before(before: &str) -> &str {
    before.rsplit_once('\n').map_or(before, |(_, line)| line)
}

/// The part of `before` in its last paragraph: after the last blank line.
fn paragraph_before(before: &str) -> &str {
    let mut start = 0;
    let mut pos = 0;
    for line in before.split_inclusive('\n') {
        pos += line.len();
        if line.ends_with('\n') && line.trim().is_empty() {
            start = pos;
        }
    }
    before.get(start..).unwrap_or(before)
}

/// Whether byte `at` of `text` is prose: not in frontmatter, a code block,
/// inline code or an HTML comment.
fn is_prose(text: &str, at: usize) -> bool {
    let body_start = match frontmatter_end(text) {
        Some(end) if at < end => return false,
        Some(end) => end,
        None => 0,
    };
    let Some(before) = text.get(body_start..at) else {
        return false;
    };
    if in_html_comment(before) {
        return false;
    }
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let (lines, line) = before.split_at_checked(line_start).unwrap_or(("", before));
    if in_fenced_code(lines) || fence(line).is_some() {
        return false;
    }
    let block = paragraph_before(before);
    if indented(block.lines().next().unwrap_or("")) {
        return false;
    }
    !in_inline_code(block)
}

/// Where the frontmatter ends (after its closing line), if `text` starts
/// with some. An unclosed `---` block counts as frontmatter to the end.
fn frontmatter_end(text: &str) -> Option<usize> {
    let rest = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n"))?;
    let mut pos = text.len() - rest.len();
    for line in rest.split_inclusive('\n') {
        pos += line.len();
        if matches!(line.trim_end(), "---" | "...") {
            return Some(pos);
        }
    }
    Some(text.len() + 1)
}

/// Whether `before` ends inside an HTML comment.
fn in_html_comment(before: &str) -> bool {
    match (before.rfind("<!--"), before.rfind("-->")) {
        (Some(open), Some(close)) => open > close,
        (Some(_), None) => true,
        _ => false,
    }
}

/// A code fence at the start of `line`: its character and length.
fn fence(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let c = trimmed.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let n = trimmed.len() - trimmed.trim_start_matches(c).len();
    (n >= 3).then_some((c, n))
}

/// Whether a fenced code block is open after the whole lines of `lines`.
fn in_fenced_code(lines: &str) -> bool {
    let mut open: Option<(char, usize)> = None;
    for line in lines.lines() {
        match (open, fence(line)) {
            (None, Some(f)) => open = Some(f),
            (Some((c, n)), Some((c2, n2))) if c == c2 && n2 >= n && line.trim().trim_start_matches(c).is_empty() => {
                open = None
            }
            _ => {}
        }
    }
    open.is_some()
}

/// Whether a line is indented as a code block (four spaces or a tab).
fn indented(line: &str) -> bool {
    line.starts_with('\t') || line.starts_with("    ")
}

/// Whether `block` ends inside a code span: a backtick run is open, even
/// if its closing run hasn't been typed yet.
fn in_inline_code(block: &str) -> bool {
    let bytes = block.as_bytes();
    let mut open: Option<usize> = None;
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b'\\' if open.is_none() => i += 2,
            b'`' => {
                let run = bytes.iter().skip(i).take_while(|&&b| b == b'`').count();
                open = match open {
                    None => Some(run),
                    Some(n) if n == run => None,
                    other => other,
                };
                i += run;
            }
            _ => i += 1,
        }
    }
    open.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type `typed` at the end of `before`, applying corrections as the
    /// editor does, and return the text.
    fn typing(before: &str, typed: &str) -> String {
        let mut text = before.to_owned();
        for c in typed.chars() {
            text.push(c);
            if let Some(fix) = correct(&text, text.len()) {
                text.replace_range(fix.range, &fix.text);
            }
        }
        text
    }

    /// What one typed character becomes after `before`.
    fn after(before: &str, typed: char) -> String {
        typing(before, &typed.to_string())[before.len()..].to_owned()
    }

    #[test]
    fn double_quotes_open_and_close() {
        assert_eq!(typing("", "\"Hello,\" she said."), "“Hello,” she said.");
        assert_eq!(typing("He said, ", "\"Go.\""), "He said, “Go.”");
        assert_eq!(typing("A\n", "\"B\""), "A\n“B”");
        assert_eq!(typing("(", "\"x\")"), "(“x”)");
        assert_eq!(typing("[", "\"x\"]"), "[“x”]");
        assert_eq!(typing("", "\"Really?\" \"Yes!\""), "“Really?” “Yes!”");
        assert_eq!(after("word", '"'), "”");
        assert_eq!(after("5 feet 10", '"'), "”");
        assert_eq!(after("tab\t", '"'), "“");
    }

    #[test]
    fn emphasis_markers_are_looked_past() {
        assert_eq!(typing("", "*\"Stop!\"*"), "*“Stop!”*");
        assert_eq!(typing("He said **", "\"no\"**"), "He said **“no”**");
        assert_eq!(typing("_word_", "\""), "_word_”");
    }

    #[test]
    fn quotes_after_a_dash_close_what_is_open() {
        // Interrupted speech: the quote is open, so it closes.
        assert_eq!(typing("“I was going to—", "\""), "“I was going to—”");
        assert_eq!(typing("“I—", "\" she said"), "“I—” she said");
        // No quote open: it opens.
        assert_eq!(typing("He stopped—", "\"No!\""), "He stopped—“No!”");
        assert_eq!(typing("He stopped –", "\"No!\""), "He stopped –“No!”");
        // A quote closed in an earlier paragraph doesn't count.
        assert_eq!(typing("“Wait.”\n\nThen—", "\""), "“Wait.”\n\nThen—“");
        // Single quotes: an apostrophe doesn't close one.
        assert_eq!(typing("‘I don’t—", "'"), "‘I don’t—’");
        assert_eq!(typing("I don’t—", "'"), "I don’t—‘");
    }

    #[test]
    fn nested_quotes() {
        assert_eq!(typing("", "\"She said 'go' to me.\""), "“She said ‘go’ to me.”");
        assert_eq!(typing("", "\"'Tis true,' he wrote.\""), "“’Tis true,’ he wrote.”");
        assert_eq!(typing("", "'He said \"no\".'"), "‘He said “no”.’");
        // An opening quote of the other kind right before.
        assert_eq!(after("“", '\''), "‘");
        assert_eq!(after("‘", '"'), "“");
        // Closing both at once.
        assert_eq!(typing("“She said ‘go", "'\""), "“She said ‘go’”");
    }

    #[test]
    fn apostrophes() {
        assert_eq!(typing("", "don't"), "don’t");
        assert_eq!(typing("", "Mara's ship"), "Mara’s ship");
        assert_eq!(typing("the boys", "' toys"), "the boys’ toys");
        assert_eq!(typing("", "rock 'n' roll"), "rock ’n’ roll");
        assert_eq!(typing("", "in the '90s, "), "in the ’90s, ");
        assert_eq!(typing("", "class of '05."), "class of ’05.");
        assert_eq!(typing("", "'Tis the season"), "’Tis the season");
        assert_eq!(typing("", "'twas"), "‘twas", "not until the word ends");
        assert_eq!(typing("", "'twas."), "’twas.");
        assert_eq!(typing("", "give 'em hell"), "give ’em hell");
        assert_eq!(typing("", "'til dawn"), "’til dawn");
        assert_eq!(typing("", "'cause I said so"), "’cause I said so");
    }

    #[test]
    fn single_quotes_that_are_quotations_stay_quotes() {
        assert_eq!(typing("", "'Tilly is here,' she said."), "‘Tilly is here,’ she said.");
        assert_eq!(typing("", "'Em is here.'"), "‘Em is here.’", "a capitalized Em is a name");
        assert_eq!(typing("", "'Cause and effect.'"), "‘Cause and effect.’");
        assert_eq!(typing("", "'1999 was a year.'"), "‘1999 was a year.’");
        // A two-digit number reads as a year: the documented casualty.
        assert_eq!(typing("", "'90 days'"), "’90 days’");
        // Not at a word's start: no elision.
        assert_eq!(typing("x", "'tis "), "x’tis ");
    }

    #[test]
    fn dashes() {
        assert_eq!(typing("", "Wait--no."), "Wait—no.");
        assert_eq!(typing("", "a -- b"), "a — b");
        assert_eq!(typing("", "--Hola"), "—Hola", "a dialogue dash at the start of a line");
        assert_eq!(typing("", "---"), "---", "a thematic break or YAML fence");
        assert_eq!(typing("text\n", "---\n"), "text\n---\n");
        assert_eq!(typing("", "a - b"), "a - b");
        assert_eq!(typing("", "well-known"), "well-known");
        // A third dash after an em dash in a sentence is kept as typed.
        assert_eq!(typing("", "a---"), "a—-");
        assert_eq!(typing("", "<!-- note --> after--"), "<!-- note --> after—");
    }

    #[test]
    fn ellipses() {
        assert_eq!(typing("", "Wait..."), "Wait…");
        assert_eq!(typing("", "...and then"), "…and then");
        assert_eq!(typing("", "Wait...."), "Wait….");
        assert_eq!(typing("", "a.b"), "a.b");
        assert_eq!(typing("", "\"Well...\""), "“Well…”");
    }

    #[test]
    fn escaped_characters_are_left() {
        assert_eq!(typing("", "\\\"x\\\""), "\\\"x\\\"");
        assert_eq!(typing("\\\\", "\""), "\\\\”", "an escaped backslash escapes nothing");
        assert_eq!(typing("", "a\\--"), "a\\--");
    }

    #[test]
    fn not_in_inline_code() {
        assert_eq!(typing("Type `", "say \"hi\"` then"), "Type `say \"hi\"` then");
        assert_eq!(typing("Type `say` ", "\"hi\""), "Type `say` “hi”");
        assert_eq!(typing("``a ` ", "--"), "``a ` --", "a run of two needs two to close");
        assert_eq!(typing("``a `` ", "--"), "``a `` —");
        assert_eq!(typing("\\`not code ", "\"x\""), "\\`not code “x”");
        // A backtick in an earlier paragraph doesn't open code here.
        assert_eq!(typing("`stray\n\n", "\"x\""), "`stray\n\n“x”");
    }

    #[test]
    fn not_in_code_blocks() {
        assert_eq!(typing("```\n", "x = \"a\" -- b..."), "```\nx = \"a\" -- b...");
        assert_eq!(typing("```rust\nlet s = 1;\n```\n", "\"x\""), "```rust\nlet s = 1;\n```\n“x”");
        assert_eq!(typing("", "```\"info"), "```\"info");
        assert_eq!(typing("~~~~\na\n~~~\n", "\""), "~~~~\na\n~~~\n\"", "a shorter fence doesn't close");
        assert_eq!(typing("Para\n\n    ", "\"code\""), "Para\n\n    \"code\"");
        assert_eq!(typing("\tx", "\""), "\tx\"");
        // A line indented inside a paragraph continues it: prose.
        assert_eq!(typing("Para\n    ", "\"x\""), "Para\n    “x”");
    }

    #[test]
    fn not_in_frontmatter_or_comments() {
        assert_eq!(typing("---\ntitle: ", "\"A\"\n"), "---\ntitle: \"A\"\n");
        assert_eq!(typing("---\ntitle: a\n---\n\n", "\"A\""), "---\ntitle: a\n---\n\n“A”");
        assert_eq!(typing("<!-- ", "\"x\" -- y"), "<!-- \"x\" -- y");
        assert_eq!(typing("<!-- a -->\n", "\"x\""), "<!-- a -->\n“x”");
    }

    #[test]
    fn ranges_are_bytes_and_end_at_the_cursor() {
        let text = "“Ünïcödé…—'";
        let fix = correct(text, text.len()).unwrap();
        assert_eq!(fix, Correction { range: text.len() - 1..text.len(), text: "‘".into() });
        let text = "‘tis ";
        let fix = correct(text, text.len()).unwrap();
        assert_eq!(fix, Correction { range: 0..text.len(), text: "’tis ".into() });
        let text = "‘90s\"";
        assert_eq!(correct(text, text.len()).unwrap().text, "’90s”");
        // In the middle of the text: only what is before the cursor counts.
        let text = "a--b";
        assert_eq!(correct(text, 3), Some(Correction { range: 1..3, text: "—".into() }));
    }

    #[test]
    fn other_characters_change_nothing() {
        for text in ["", "a", "Hello world", "x.", "x-", "“", "a\n", "é"] {
            assert_eq!(correct(text, text.len()), None, "{text:?}");
        }
        assert_eq!(correct("abc", 10), None);
    }
}
