//! Smart title suggestions for new folders and documents by detecting numbering
//! patterns in existing titles, plus helpers for recognizing untouched default
//! titles.

use crate::text::roman;

/// Suggest a title for a new item of `level_name` given `existing` sibling (or
/// same-level) titles.
///
/// Follows an established pattern in `existing` when one is found:
/// - Arabic numerals (`"Act 1"`, `"Act 2"` → `"Act 3"`, zero-padding preserved)
/// - Roman numerals (`"Act I"`, `"Act II"` → `"Act III"`, case preserved)
/// - English number words (`"Part One"`, `"Part Two"` → `"Part Three"`)
/// - Alphabetic sequences (`"Part A"`, `"Part B"` → `"Part C"`, requires >= 2)
///
/// Subtitles after `:`, `—`, `–`, or ` - ` are ignored when detecting the
/// numbering prefix (e.g. `"Act 1: Setup"`, `"Act 2: Rising"` → `"Act 3"`).
///
/// When no pattern is found:
/// - If `number_by_default` is true, returns `"{level_name} {n}"` (or Roman if
///   `default_roman` is true) where `n = existing.len() + 1`.
/// - Otherwise returns an empty string (optional title).
pub fn suggest_next_title(
    existing: &[&str],
    level_name: &str,
    default_roman: bool,
    number_by_default: bool,
) -> String {
    suggest_next_title_with_count(existing, existing.len() + 1, level_name, default_roman, number_by_default)
}

/// Like [`suggest_next_title`], using `fallback_number` when no numbering
/// pattern is detected among `existing` (for example, continuous chapter
/// numbering across parts).
pub fn suggest_next_title_with_count(
    existing: &[&str],
    fallback_number: usize,
    level_name: &str,
    default_roman: bool,
    number_by_default: bool,
) -> String {
    let single_default_arabic = default_roman
        && existing.len() == 1
        && existing.first().is_some_and(|t| {
            let trimmed = t.trim();
            strip_prefix_ignore_ascii_case(trimmed, level_name)
                .and_then(|r| r.strip_prefix(' '))
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        });
    if !single_default_arabic && let Some(suggested) = detect_pattern(existing) {
        return suggested;
    }
    if !number_by_default {
        return String::new();
    }
    let next = fallback_number.max(1);
    if default_roman {
        let num = roman(next).unwrap_or_else(|| next.to_string());
        format!("{level_name} {num}")
    } else {
        format!("{level_name} {next}")
    }
}

/// Whether `title` looks like an untouched default title for `level_name`
/// (empty, `"Untitled scene"`, or `"{level_name} <num/roman/word>"`).
pub fn is_default_title(title: &str, level_name: &str) -> bool {
    let trimmed = title.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(crate::scene::UNTITLED) {
        return true;
    }
    let Some(rest) = strip_prefix_ignore_ascii_case(trimmed, level_name) else {
        return false;
    };
    let Some(tail) = rest.strip_prefix(' ') else {
        return false;
    };
    let tail = tail.trim();
    if tail.is_empty() {
        return false;
    }
    tail.chars().all(|c| c.is_ascii_digit())
        || parse_roman(tail).is_some()
        || parse_word_number(tail).is_some()
}

fn strip_prefix_ignore_ascii_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| text.get(prefix.len()..))?
}

/// Strip an optional subtitle separated by `:`, `—`, `–`, or ` - `.
fn strip_subtitle(title: &str) -> &str {
    let trimmed = title.trim();
    for sep in [":", " — ", " – ", " - "] {
        if let Some((head, _)) = trimmed.split_once(sep) {
            return head.trim_end();
        }
    }
    trimmed
}

/// Split a base title (without subtitle) into `(prefix_including_space, last_token)`.
fn split_last_token(base: &str) -> (&str, &str) {
    match base.rfind(char::is_whitespace) {
        Some(ix) => {
            let cut = ix + base.get(ix..).and_then(|s| s.chars().next()).map_or(1, char::len_utf8);
            (base.get(..cut).unwrap_or(""), base.get(cut..).unwrap_or(""))
        }
        None => ("", base),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Case {
    Upper,
    Lower,
    Title,
}

fn detect_case(token: &str) -> Case {
    if token.chars().all(|c| !c.is_alphabetic() || c.is_uppercase()) {
        Case::Upper
    } else if token.chars().all(|c| !c.is_alphabetic() || c.is_lowercase()) {
        Case::Lower
    } else {
        Case::Title
    }
}

fn apply_case(word: &str, case: Case) -> String {
    match case {
        Case::Upper => word.to_ascii_uppercase(),
        Case::Lower => word.to_ascii_lowercase(),
        Case::Title => {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str().to_ascii_lowercase()),
                None => String::new(),
            }
        }
    }
}

fn detect_pattern(existing: &[&str]) -> Option<String> {
    let bases: Vec<&str> = existing
        .iter()
        .map(|t| strip_subtitle(t))
        .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(crate::scene::UNTITLED))
        .collect();
    if bases.is_empty() {
        return None;
    }

    // 1. Arabic numerals (e.g. "Act 1", "Act 2", "Chapter 01", "1", "2").
    if let Some(next) = detect_arabic(&bases) {
        return Some(next);
    }

    // 2. Alphabetic sequences (require >= 2 matching items so "Part I" isn't
    //    mistaken for a letter unless preceded by "Part A".."Part H").
    if let Some(next) = detect_alpha(&bases) {
        return Some(next);
    }

    // 3. Roman numerals (e.g. "Act I", "Act II", "Part IV", "scene i").
    if let Some(next) = detect_roman(&bases) {
        return Some(next);
    }

    // 4. English number words (e.g. "Part One", "Part Two").
    if let Some(next) = detect_word_number(&bases) {
        return Some(next);
    }

    None
}

fn detect_arabic(bases: &[&str]) -> Option<String> {
    let mut matches: Vec<(&str, usize, usize)> = Vec::new();
    for base in bases {
        let (prefix, token) = split_last_token(base);
        if !token.is_empty() && token.chars().all(|c| c.is_ascii_digit())
            && let Ok(num) = token.parse::<usize>()
            && (num > 0 || token.len() > 1)
        {
            let width = if token.starts_with('0') && token.len() > 1 { token.len() } else { 0 };
            matches.push((prefix, num, width));
        }
    }
    let &(last_prefix, _, _) = matches.last()?;
    // Require standalone numbers to have at least 2 entries, or any prefixed entry.
    let same: Vec<_> = matches.iter().filter(|(p, _, _)| p.eq_ignore_ascii_case(last_prefix)).collect();
    if last_prefix.is_empty() && same.len() < 2 {
        return None;
    }
    let max = same.iter().map(|(_, n, _)| *n).max()?;
    let width = same.iter().map(|(_, _, w)| *w).max().unwrap_or(0);
    let next = max.saturating_add(1);
    if width > 0 {
        Some(format!("{last_prefix}{next:0width$}"))
    } else {
        Some(format!("{last_prefix}{next}"))
    }
}

fn detect_alpha(bases: &[&str]) -> Option<String> {
    let mut matches: Vec<(&str, u8, bool)> = Vec::new();
    for base in bases {
        let (prefix, token) = split_last_token(base);
        if prefix.is_empty() {
            continue;
        }
        let mut chars = token.chars();
        if let (Some(ch), None) = (chars.next(), chars.next())
            && ch.is_ascii_alphabetic()
            && let Ok(byte) = u8::try_from(ch.to_ascii_uppercase())
        {
            let upper = ch.is_ascii_uppercase();
            let ord = byte.saturating_sub(b'A');
            matches.push((prefix, ord, upper));
        }
    }
    let &(last_prefix, _, last_upper) = matches.last()?;
    let same: Vec<_> = matches
        .iter()
        .filter(|(p, _, u)| p.eq_ignore_ascii_case(last_prefix) && *u == last_upper)
        .collect();
    // Need >= 2 distinct letters, and at least one non-Roman letter (e.g. A/B/C)
    // so ["Act I", "Act V"] isn't treated as alphabetic.
    if same.len() < 2 {
        return None;
    }
    let has_non_roman = same.iter().any(|(_, ord, _)| !matches!(ord + b'A', b'I' | b'V' | b'X' | b'L' | b'C' | b'D' | b'M'));
    if !has_non_roman {
        return None;
    }
    let max = same.iter().map(|(_, ord, _)| *ord).max()?;
    if max >= 25 {
        return None;
    }
    let next_ch = char::from(b'A' + max + 1);
    let next_ch = if last_upper { next_ch } else { next_ch.to_ascii_lowercase() };
    Some(format!("{last_prefix}{next_ch}"))
}

fn detect_roman(bases: &[&str]) -> Option<String> {
    let mut matches: Vec<(&str, usize, bool)> = Vec::new();
    for base in bases {
        let (prefix, token) = split_last_token(base);
        if let Some((val, upper)) = parse_roman(token) {
            matches.push((prefix, val, upper));
        }
    }
    let &(last_prefix, _, last_upper) = matches.last()?;
    let same: Vec<_> = matches
        .iter()
        .filter(|(p, _, u)| p.eq_ignore_ascii_case(last_prefix) && *u == last_upper)
        .collect();
    if last_prefix.is_empty() && same.len() < 2 {
        return None;
    }
    let max = same.iter().map(|(_, v, _)| *v).max()?;
    let next = roman(max.saturating_add(1))?;
    let next = if last_upper { next } else { next.to_ascii_lowercase() };
    Some(format!("{last_prefix}{next}"))
}

/// Parse a canonical Roman numeral (all-uppercase or all-lowercase).
/// Returns `(value, is_uppercase)`.
pub(crate) fn parse_roman(token: &str) -> Option<(usize, bool)> {
    if token.is_empty() {
        return None;
    }
    let upper = token.chars().all(|c| c.is_ascii_uppercase());
    let lower = token.chars().all(|c| c.is_ascii_lowercase());
    if !upper && !lower {
        return None;
    }
    let mut total: usize = 0;
    let mut prev: usize = 0;
    for ch in token.chars().rev() {
        let val = match ch.to_ascii_uppercase() {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            'D' => 500,
            'M' => 1000,
            _ => return None,
        };
        if val < prev {
            total = total.checked_sub(val)?;
        } else {
            total = total.checked_add(val)?;
            prev = val;
        }
    }
    if total == 0 {
        return None;
    }
    let canonical = roman(total)?;
    if canonical.eq_ignore_ascii_case(token) { Some((total, upper)) } else { None }
}

const NUMBER_WORDS: [&str; 20] = [
    "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve", "Thirteen",
    "Fourteen", "Fifteen", "Sixteen", "Seventeen", "Eighteen", "Nineteen", "Twenty",
];

fn parse_word_number(token: &str) -> Option<(usize, Case)> {
    let idx = NUMBER_WORDS.iter().position(|w| w.eq_ignore_ascii_case(token))?;
    Some((idx + 1, detect_case(token)))
}

fn detect_word_number(bases: &[&str]) -> Option<String> {
    let mut matches: Vec<(&str, usize, Case)> = Vec::new();
    for base in bases {
        let (prefix, token) = split_last_token(base);
        if let Some((val, case)) = parse_word_number(token) {
            matches.push((prefix, val, case));
        }
    }
    let &(last_prefix, _, last_case) = matches.last()?;
    let same: Vec<_> = matches.iter().filter(|(p, _, _)| p.eq_ignore_ascii_case(last_prefix)).collect();
    if last_prefix.is_empty() && same.len() < 2 {
        return None;
    }
    let max = same.iter().map(|(_, v, _)| *v).max()?;
    let next_word = NUMBER_WORDS.get(max)?; // max is 1-based, so index `max` is `max + 1`
    Some(format!("{last_prefix}{}", apply_case(next_word, last_case)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_arabic_patterns_and_padding() {
        assert_eq!(suggest_next_title(&["Act 1", "Act 2"], "Act", false, true), "Act 3");
        assert_eq!(suggest_next_title(&["Act 1"], "Act", false, true), "Act 2");
        assert_eq!(suggest_next_title(&["Chapter 01", "Chapter 02"], "Chapter", false, true), "Chapter 03");
        assert_eq!(
            suggest_next_title(&["Act 1: Setup", "Act 2: Confrontation"], "Act", false, true),
            "Act 3"
        );
        assert_eq!(suggest_next_title(&["1", "2"], "Chapter", false, true), "3");
    }

    #[test]
    fn detects_roman_patterns_with_case() {
        assert_eq!(suggest_next_title(&["Act I", "Act II"], "Act", false, true), "Act III");
        assert_eq!(suggest_next_title(&["Act I"], "Act", false, true), "Act II");
        assert_eq!(suggest_next_title(&["Part IV"], "Part", false, true), "Part V");
        assert_eq!(suggest_next_title(&["Book I: Dawn", "Book II: Dusk"], "Book", false, true), "Book III");
        assert_eq!(suggest_next_title(&["scene i", "scene ii"], "Scene", false, false), "scene iii");
        assert_eq!(suggest_next_title(&["I", "II"], "Act", false, true), "III");
    }

    #[test]
    fn detects_word_and_alpha_patterns() {
        assert_eq!(suggest_next_title(&["Part One", "Part Two"], "Part", false, true), "Part Three");
        assert_eq!(suggest_next_title(&["PART ONE", "PART TWO"], "Part", false, true), "PART THREE");
        assert_eq!(suggest_next_title(&["part one"], "Part", false, true), "part two");
        assert_eq!(suggest_next_title(&["Part A", "Part B"], "Part", false, true), "Part C");
        // Single "Part I" is Roman (not alphabetic), whereas Part A..Part I continues alphabetic.
        assert_eq!(suggest_next_title(&["Part I"], "Part", false, true), "Part II");
        assert_eq!(suggest_next_title(&["Part A", "Part B", "Part I"], "Part", false, true), "Part J");
    }

    #[test]
    fn falls_back_cleanly_when_no_pattern() {
        assert_eq!(suggest_next_title(&[], "Act", false, true), "Act 1");
        assert_eq!(suggest_next_title(&[], "Chapter", true, true), "Chapter I");
        assert_eq!(suggest_next_title(&["The Harbour", "The Storm"], "Chapter", false, true), "Chapter 3");
        assert_eq!(suggest_next_title(&["The Harbour", "The Storm"], "Scene", false, false), "");
        assert_eq!(suggest_next_title(&[], "Scene", false, false), "");
    }

    #[test]
    fn recognizes_default_titles() {
        assert!(is_default_title("", "Scene"));
        assert!(is_default_title("Untitled scene", "Scene"));
        assert!(is_default_title("Chapter 1", "Chapter"));
        assert!(is_default_title("Act III", "Act"));
        assert!(is_default_title("Part Two", "Part"));
        assert!(!is_default_title("The Harbour", "Chapter"));
        assert!(!is_default_title("Chapter 1: Arrival", "Chapter"));
    }
}
