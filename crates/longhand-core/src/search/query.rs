//! What to find: the pattern and its options ([`Options`]), compiled into a
//! [`Query`] that finds matches in a text and works out each one's
//! replacement.

use std::fmt;
use std::ops::Range;

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

/// Find in Project's options (`docs/design/editor/find-replace.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Match case exactly; otherwise case is ignored (Unicode-aware).
    pub match_case: bool,
    /// Only matches that aren't part of a longer word.
    pub whole_word: bool,
    /// The pattern is a regular expression (Rust `regex` syntax); `$1` and
    /// `${name}` in the replacement are its groups.
    pub regex: bool,
    /// Give a replacement the case of what it replaces (in capitals,
    /// capitalised). Only applies while Match case is off.
    pub preserve_case: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { match_case: false, whole_word: false, regex: false, preserve_case: true }
    }
}

/// Why a pattern can't be searched for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryError {
    /// Nothing to search for.
    Empty,
    /// The regular expression doesn't parse: why, in one line.
    Invalid(String),
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("nothing to search for"),
            Self::Invalid(why) => write!(f, "not a valid regular expression: {why}"),
        }
    }
}

impl std::error::Error for QueryError {}

/// A compiled pattern with its options.
#[derive(Debug, Clone)]
pub struct Query {
    pattern: String,
    options: Options,
    regex: Regex,
}

impl Query {
    pub fn new(pattern: &str, options: Options) -> Result<Self, QueryError> {
        if pattern.is_empty() {
            return Err(QueryError::Empty);
        }
        let source = if options.regex { pattern.to_owned() } else { regex::escape(pattern) };
        let regex = RegexBuilder::new(&source)
            .case_insensitive(!options.match_case)
            .multi_line(true)
            .build()
            .map_err(|e| QueryError::Invalid(one_line_error(&e)))?;
        Ok(Self { pattern: pattern.to_owned(), options, regex })
    }

    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    pub fn options(&self) -> Options {
        self.options
    }

    /// Every match in `text`, in order, as byte ranges. Empty matches (a
    /// regular expression like `a*` matches nothing everywhere) are left
    /// out; with Whole word, so are matches inside a longer word.
    pub fn find(&self, text: &str) -> Vec<Range<usize>> {
        self.find_ranges(text, false)
    }

    /// Repetition windows count every starting word. Replacements still
    /// use disjoint ranges, so they never change the same byte twice.
    pub(crate) fn overlapping(&self, text: &str) -> Vec<Range<usize>> {
        self.find_ranges(text, true)
    }

    fn find_ranges(&self, text: &str, overlapping: bool) -> Vec<Range<usize>> {
        let projection = crate::draft::projection::Projection::new(text);
        let text = projection.text.as_ref();
        let mut out = Vec::new();
        let mut at = 0;
        while at <= text.len() {
            let Some(m) = self.regex.find_at(text, at) else { break };
            if m.is_empty() || (self.options.whole_word && !whole_word(text, m.range())) {
                // Try again from the next character: a match starting
                // inside this one may still be whole.
                at = next_boundary(text, m.start());
                continue;
            }
            out.push(projection.source(m.range()));
            at = if overlapping { next_boundary(text, m.start()) } else { m.end() };
        }
        out
    }

    /// What replaces the match at `range` of `text` (found by [`Self::find`])
    /// given the replacement `with`: with a regular expression, its groups
    /// expanded (`$1`, `${name}`, `$$` for a dollar sign); with Matching case
    /// (and Match case off), in the match's case.
    pub fn replacement(&self, text: &str, range: &Range<usize>, with: &str) -> String {
        let slice = text.get(range.clone()).unwrap_or_default();
        if slice.contains("]{.") || slice.contains('[') && text.contains("]{.") {
            let projection = crate::draft::projection::Projection::new(text);
            let visible = projection.visible(range.start)..projection.visible(range.end);
            if visible.len() < range.len() {
                return self.expand(&projection.text, &visible, with);
            }
        }
        self.expand(text, range, with)
    }

    fn expand(&self, text: &str, range: &Range<usize>, with: &str) -> String {
        let mut out = String::new();
        let expanded = self.options.regex
            && match self.regex.captures_at(text, range.start) {
                Some(caps) if caps.get(0).is_some_and(|m| m.range() == *range) => {
                    caps.expand(with, &mut out);
                    true
                }
                _ => false,
            };
        if !expanded {
            out = with.to_owned();
        }
        match (self.options.preserve_case && !self.options.match_case, text.get(range.clone())) {
            (true, Some(found)) => matching_case(found, &out),
            (true, None) | (false, _) => out,
        }
    }
}

/// `with` in the case of `found`: in capitals if `found` is (two letters or
/// more, all capitals), capitalised if `found` is, otherwise as typed.
/// `harbour` → `port`: `HARBOUR` → `PORT`, `Harbour` → `Port`.
pub fn matching_case(found: &str, with: &str) -> String {
    let mut letters = found.chars().filter(|c| c.is_alphabetic());
    let Some(first) = letters.next() else { return with.to_owned() };
    let rest: Vec<char> = letters.collect();
    if first.is_uppercase() && !rest.is_empty() && rest.iter().all(|c| c.is_uppercase()) {
        return with.to_uppercase();
    }
    if !first.is_uppercase() {
        return with.to_owned();
    }
    // Capitalise the first letter, keeping what comes before it.
    let mut out = String::with_capacity(with.len());
    let mut done = false;
    for c in with.chars() {
        if !done && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            done = true;
        } else {
            out.push(c);
        }
    }
    out
}

/// A letter or digit: what a whole word may not continue into. Not `_`,
/// which is Markdown emphasis in prose (`_Mara_`).
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

/// Whether the match at `range` is not part of a longer word: where it
/// starts (or ends) with a letter or digit, the character before (or
/// after) isn't one.
fn whole_word(text: &str, range: Range<usize>) -> bool {
    let (Some(before), Some(matched), Some(after)) =
        (text.get(..range.start), text.get(range.clone()), text.get(range.end..))
    else {
        return false;
    };
    let starts_word = matched.chars().next().is_some_and(is_word_char);
    let ends_word = matched.chars().next_back().is_some_and(is_word_char);
    let open = !starts_word || !before.chars().next_back().is_some_and(is_word_char);
    let close = !ends_word || !after.chars().next().is_some_and(is_word_char);
    open && close
}

/// The char boundary after the one at `at` (past the end if `at` is the end).
fn next_boundary(text: &str, at: usize) -> usize {
    text.get(at..).and_then(|rest| rest.chars().next()).map_or(text.len() + 1, |c| at + c.len_utf8())
}

/// The regex crate's message is several lines (the pattern, a caret, then
/// `error: why`); the why.
fn one_line_error(e: &regex::Error) -> String {
    let message = e.to_string();
    let why = message.lines().find_map(|line| line.trim().strip_prefix("error: ")).map(str::to_owned);
    why.or_else(|| message.lines().map(str::trim).rfind(|l| !l.is_empty()).map(str::to_owned)).unwrap_or(message)
}
