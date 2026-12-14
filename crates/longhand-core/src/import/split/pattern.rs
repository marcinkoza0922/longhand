//! Chapter-line patterns such as "Chapter #", without a regex crate.
//!
//! A pattern is literal text, compared case-insensitively with flexible
//! whitespace, where `#` stands for a number: digits ("12"), Roman
//! numerals ("XII") or English words up to ninety-nine ("Twelve",
//! "Twenty-One").

/// How a line matched a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Match {
    /// The whole line is the pattern: "Chapter 12".
    Whole,
    /// The pattern, then a separator and a title: "Chapter 12: The Return".
    /// Only for patterns with letters, so a numbered list item ("1. Milk")
    /// isn't taken for a chapter by the pattern "#".
    WithTitle,
}

/// Lines longer than this are prose, never chapter lines.
const MAX_LINE: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Space,
    Number,
    Char(char),
}

/// Whether `line` (plain text, no Markdown) matches `pattern`.
pub(super) fn matches(pattern: &str, line: &str) -> Option<Match> {
    let line = line.trim();
    if line.is_empty() || line.chars().count() > MAX_LINE {
        return None;
    }
    let tokens = tokens(pattern);
    if tokens.is_empty() {
        return None;
    }
    let text: Vec<char> = line.chars().flat_map(char::to_lowercase).collect();
    let mut ends = Vec::new();
    match_from(&tokens, &text, 0, &mut ends);
    if ends.contains(&text.len()) {
        return Some(Match::Whole);
    }
    let has_letters = tokens.iter().any(|t| matches!(t, Token::Char(c) if c.is_alphabetic()));
    if has_letters && ends.iter().any(|&end| text.get(end..).is_some_and(is_title_after)) {
        return Some(Match::WithTitle);
    }
    None
}

fn tokens(pattern: &str) -> Vec<Token> {
    let mut out = Vec::new();
    for c in pattern.trim().chars() {
        if c.is_whitespace() {
            if out.last() != Some(&Token::Space) {
                out.push(Token::Space);
            }
        } else if c == '#' {
            out.push(Token::Number);
        } else {
            out.extend(c.to_lowercase().map(Token::Char));
        }
    }
    out
}

/// A separator (colon, period or dash) and then some text.
fn is_title_after(rest: &[char]) -> bool {
    let mut chars = rest.iter().skip_while(|c| c.is_whitespace());
    matches!(chars.next(), Some(':' | '.' | '-' | '–' | '—')) && chars.any(|c| c.is_alphanumeric())
}

/// Every position in `text` where `tokens`, matched from `pos`, can end.
fn match_from(tokens: &[Token], text: &[char], pos: usize, ends: &mut Vec<usize>) {
    let Some((&token, rest)) = tokens.split_first() else {
        if !ends.contains(&pos) {
            ends.push(pos);
        }
        return;
    };
    match token {
        Token::Space => {
            let n = text.get(pos..).unwrap_or_default().iter().take_while(|c| c.is_whitespace()).count();
            if n > 0 {
                match_from(rest, text, pos + n, ends);
            }
        }
        Token::Char(c) => {
            if text.get(pos) == Some(&c) {
                match_from(rest, text, pos + 1, ends);
            }
        }
        Token::Number => {
            for end in number_ends(text, pos) {
                match_from(rest, text, end, ends);
            }
        }
    }
}

/// Where a number starting at `pos` can end: after digits, a Roman
/// numeral, or number words ("twenty", "twenty-one").
fn number_ends(text: &[char], pos: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let ahead = text.get(pos..).unwrap_or_default();
    let digits = ahead.iter().take_while(|c| c.is_ascii_digit()).count();
    if (1..=4).contains(&digits) {
        out.push(pos + digits);
    }
    let letters = ahead.iter().take_while(|c| c.is_alphabetic()).count();
    if letters > 0 && ahead.get(..letters).and_then(roman_value).is_some() {
        out.push(pos + letters);
    }
    out.extend(word_number_ends(text, pos));
    out
}

const UNITS: &[&str] = &[
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: &[&str] = &["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// The end of `word` at `pos` if it's there as a whole word.
fn word_at(text: &[char], pos: usize, word: &str) -> Option<usize> {
    let mut i = pos;
    for c in word.chars() {
        if text.get(i) != Some(&c) {
            return None;
        }
        i += 1;
    }
    let boundary = text.get(i).is_none_or(|c| !c.is_alphabetic());
    boundary.then_some(i)
}

fn word_number_ends(text: &[char], pos: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for word in UNITS {
        if let Some(end) = word_at(text, pos, word) {
            out.push(end);
        }
    }
    for word in TENS {
        let Some(end) = word_at(text, pos, word) else { continue };
        out.push(end);
        // "twenty-one", "twenty one", "twenty–one"
        if matches!(text.get(end), Some('-' | ' ' | '‐' | '–')) {
            for unit in UNITS.iter().take(9) {
                if let Some(end) = word_at(text, end + 1, unit) {
                    out.push(end);
                }
            }
        }
    }
    out
}

/// The value of a Roman numeral from 1 to 399, written the usual way
/// ("xii", not "iiiiiiiiiiii"). Larger ones (with `d` or `m`) are left out:
/// chapters don't run that high, and words like "mix" or "dim" would match.
fn roman_value(s: &[char]) -> Option<u32> {
    let digit = |c: char| match c {
        'i' => Some(1),
        'v' => Some(5),
        'x' => Some(10),
        'l' => Some(50),
        'c' => Some(100),
        _ => None,
    };
    let values: Vec<u32> = s.iter().map(|&c| digit(c)).collect::<Option<_>>()?;
    let mut total = 0;
    for (i, &v) in values.iter().enumerate() {
        if values.get(i + 1).is_some_and(|&next| next > v) {
            total -= i64::from(v);
        } else {
            total += i64::from(v);
        }
    }
    let total = u32::try_from(total).ok().filter(|t| (1..400).contains(t))?;
    (to_roman(total).chars().eq(s.iter().copied())).then_some(total)
}

fn to_roman(mut n: u32) -> String {
    const TABLE: &[(u32, &str)] =
        &[(100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
    let mut out = String::new();
    for &(value, s) in TABLE {
        while n >= value {
            out.push_str(s);
            n -= value;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(pattern: &str, line: &str) -> bool {
        matches(pattern, line) == Some(Match::Whole)
    }

    #[test]
    fn chapter_with_any_kind_of_number() {
        for line in
            ["Chapter 12", "CHAPTER XII", "Chapter Twelve", "chapter  twenty-one", "Chapter Twenty One", "Chapter 1"]
        {
            assert!(whole("Chapter #", line), "{line}");
        }
        for line in
            ["Chapter", "Chapter Twelfth", "Chapters 12", "Chapter 12 and more", "The Chapter 12", "Chapter IIII"]
        {
            assert!(!whole("Chapter #", line), "{line}");
        }
    }

    #[test]
    fn bare_numbers() {
        for line in ["12", "XII", "xii", "Seven", "Ninety-Nine", "iv", "  3  "] {
            assert!(whole("#", line), "{line}");
        }
        for line in ["Mix", "dim", "One more", "12a", "", "Hundred", "#"] {
            assert!(matches("#", line).is_none(), "{line}");
        }
    }

    #[test]
    fn literal_text_and_whitespace() {
        assert!(whole("Part # .", "part 3 ."));
        assert!(whole("Book #", "Book\tTwo"));
        assert!(!whole("Book #", "Book2"));
        assert!(whole("#.", "12."));
        assert!(whole("Chapter #:", "Chapter IV:"));
    }

    #[test]
    fn a_title_after_the_number() {
        assert_eq!(matches("Chapter #", "Chapter 12: The Return"), Some(Match::WithTitle));
        assert_eq!(matches("Chapter #", "Chapter One — Arrival"), Some(Match::WithTitle));
        assert_eq!(matches("Chapter #", "Chapter Two. The Storm"), Some(Match::WithTitle));
        assert_eq!(matches("Chapter #", "Chapter Two and the rest of it"), None);
        assert_eq!(matches("Chapter #", "Chapter 3:"), None);
        // A pattern of only a number never takes a title, so lists aren't chapters.
        assert_eq!(matches("#", "1. Buy milk"), None);
    }

    #[test]
    fn long_lines_are_prose() {
        let line = format!("Chapter 1: {}", "word ".repeat(30));
        assert_eq!(matches("Chapter #", &line), None);
    }

    #[test]
    fn roman_numerals() {
        let r = |s: &str| roman_value(&s.chars().collect::<Vec<_>>());
        assert_eq!(r("xii"), Some(12));
        assert_eq!(r("xliv"), Some(44));
        assert_eq!(r("cccxcix"), Some(399));
        assert_eq!(r("iiii"), None);
        assert_eq!(r("ic"), None);
        assert_eq!(r("liv"), Some(54));
        assert_eq!(r("abc"), None);
    }
}
