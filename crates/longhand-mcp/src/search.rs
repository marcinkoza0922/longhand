//! `search`: case-insensitive full text over documents and entity sheets, with
//! a fuzzy fallback; or, with Find in Project's options, the app's exact
//! search (`exact`). Projects are small (a novel), so it scans the text in
//! memory on every call.

use std::fmt::Write as _;
use std::ops::Range;

use longhand_core::Project;
use longhand_core::text::paragraphs;

use crate::read::{one_line, reading_order, truncate};

mod exact;
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};

const DEFAULT_LIMIT: usize = 30;
/// Characters of context on each side of a match in a snippet.
const CONTEXT: usize = 60;

pub fn search(server: &mut Server, args: &Args) -> ToolResult {
    let limit = args.positive("limit")?.unwrap_or(DEFAULT_LIMIT);
    if exact::KEYS.iter().any(|key| args.raw().get(*key).is_some_and(|v| !v.is_null())) {
        return exact::search(server, args, limit);
    }
    let query = args.required_str("query")?;
    let scope = args.str("in")?.unwrap_or("all");
    let (documents, entities) = match scope {
        "all" => (true, true),
        "scenes" => (true, false),
        "entities" => (false, true),
        other => return Err(format!("`in` must be `all`, `scenes` or `entities`, not `{other}`")),
    };
    let needle = fold(query).text.trim().to_owned();
    if needle.is_empty() {
        return Err("`query` is empty".into());
    }

    let units = units(&server.project, documents, entities);
    let folded: Vec<Folded> = units.iter().map(|u| fold(&u.text)).collect();
    let words = words_of(&needle);
    type Matcher<'a> = Box<dyn Fn(&Folded) -> Option<Range<usize>> + 'a>;
    let tiers: [(&str, Matcher); 3] = [
        ("", Box::new(|f: &Folded| f.text.find(&needle).map(|at| f.original(at..at + needle.len())))),
        (
            "No exact matches for the phrase; these contain all its words. ",
            Box::new(|f: &Folded| all_words(f, &words)),
        ),
        (
            "No exact matches; these are approximate (similar spelling). ",
            Box::new(|f: &Folded| approximate(f, &words)),
        ),
    ];
    for (ix, (preface, matcher)) in tiers.iter().enumerate() {
        // The word tiers only add something when there are several words or
        // the spelling may be off.
        if ix == 1 && words.len() < 2 {
            continue;
        }
        let hits: Vec<(&Unit, Range<usize>)> =
            units.iter().zip(&folded).filter_map(|(unit, f)| matcher(f).map(|r| (unit, r))).collect();
        if hits.is_empty() {
            continue;
        }
        let mut out = format!("{preface}{} match{} for \"{query}\":\n\n", hits.len(), if hits.len() == 1 { "" } else { "es" });
        for (unit, range) in hits.iter().take(limit) {
            // Writing to a `String` can't fail, here and throughout this file.
            writeln!(out, "- {}: {}", unit.place, snippet(&unit.text, range.clone())).ok();
        }
        if hits.len() > limit {
            let more = hits.len() - limit;
            writeln!(out, "\n{more} more result{} not shown; narrow the query or raise `limit`.", plural(more)).ok();
        }
        return Ok(out);
    }
    Ok(format!("No matches for \"{query}\" in {}.\n", match scope {
        "scenes" => "the scenes",
        "entities" => "the entity sheets",
        _ => "the scenes or entity sheets",
    }))
}

/// A searchable piece of text and where it is.
struct Unit {
    place: String,
    text: String,
}

/// Documents in reading order (title, synopsis, paragraphs), then entities
/// by type and name (name, aliases, fields, paragraphs).
fn units(project: &Project, documents: bool, entities: bool) -> Vec<Unit> {
    let mut out = Vec::new();
    if documents {
        for id in reading_order(project) {
            let Some(document) = project.document(&id) else { continue };
            let meta = document.meta();
            out.push(Unit { place: format!("scene `{id}` title"), text: meta.title.clone() });
            if !meta.synopsis.trim().is_empty() {
                out.push(Unit { place: format!("scene `{id}` synopsis"), text: meta.synopsis.clone() });
            }
            let prose = document.prose();
            for (n, range) in paragraphs(prose).into_iter().enumerate() {
                let text = prose.get(range).unwrap_or_default().to_owned();
                out.push(Unit { place: format!("scene `{id}` ¶{}", n + 1), text });
            }
        }
    }
    if entities {
        for (kind, _) in project.entity_types() {
            for entity in project.entities_of(kind) {
                let meta = entity.meta();
                let at = |what: &str| format!("entity `{}` ({kind}) {what}", meta.id);
                out.push(Unit { place: at("name"), text: meta.name.clone() });
                for alias in &meta.aliases {
                    out.push(Unit { place: at("alias"), text: alias.clone() });
                }
                for (key, value) in &meta.extra {
                    out.push(Unit { place: at(&format!("field `{key}`")), text: value_text(value) });
                }
                let prose = entity.prose();
                for (n, range) in paragraphs(prose).into_iter().enumerate() {
                    let text = prose.get(range).unwrap_or_default().to_owned();
                    out.push(Unit { place: at(&format!("¶{}", n + 1)), text });
                }
            }
        }
    }
    out
}

fn value_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(items) => items.iter().map(value_text).collect::<Vec<_>>().join(", "),
        serde_json::Value::Object(map) => map.values().map(value_text).collect::<Vec<_>>().join(", "),
        serde_json::Value::Null => String::new(),
        other @ (serde_json::Value::Bool(_) | serde_json::Value::Number(_)) => other.to_string(),
    }
}

/// Text folded for matching: lowercase, curly quotes straightened,
/// Markdown emphasis (`*`, `_`) dropped and whitespace runs made one space,
/// with the original byte offset of every folded byte.
struct Folded {
    text: String,
    orig: Vec<usize>,
    orig_len: usize,
}

impl Folded {
    /// The original range for a folded one.
    fn original(&self, range: Range<usize>) -> Range<usize> {
        let start = self.orig.get(range.start).copied().unwrap_or(self.orig_len);
        let end = self.orig.get(range.end).copied().unwrap_or(self.orig_len);
        start..end.max(start)
    }
}

fn fold(text: &str) -> Folded {
    let mut out = Folded { text: String::with_capacity(text.len()), orig: Vec::with_capacity(text.len()), orig_len: text.len() };
    let mut space = false;
    for (at, c) in text.char_indices() {
        let folded = match c {
            '*' | '_' => continue,
            c if c.is_whitespace() => {
                if space {
                    continue;
                }
                ' '
            }
            '\u{2018}' | '\u{2019}' | '\u{02BC}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            c => c.to_lowercase().next().unwrap_or(c),
        };
        space = folded == ' ';
        out.text.push(folded);
        out.orig.extend(std::iter::repeat_n(at, folded.len_utf8()));
    }
    out
}

/// The words of folded text, with their byte ranges in it: runs of
/// letters, digits and inner apostrophes.
fn word_ranges(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices() {
        if c.is_alphanumeric() || (c == '\'' && start.is_some()) {
            start.get_or_insert(at);
        } else if let Some(s) = start.take() {
            out.push(s..at);
        }
    }
    if let Some(s) = start {
        out.push(s..text.len());
    }
    out.into_iter()
        .map(|r| {
            let trimmed = text.get(r.clone()).unwrap_or_default().trim_end_matches('\'').len();
            r.start..r.start + trimmed
        })
        .filter(|r| !r.is_empty())
        .collect()
}

fn words_of(text: &str) -> Vec<String> {
    word_ranges(text).into_iter().filter_map(|r| text.get(r)).map(str::to_owned).collect()
}

/// Every word somewhere in the text: the range of the first.
fn all_words(f: &Folded, words: &[String]) -> Option<Range<usize>> {
    let mut first: Option<Range<usize>> = None;
    for word in words {
        let at = f.text.find(word.as_str())?;
        let range = at..at + word.len();
        if first.as_ref().is_none_or(|r| range.start < r.start) {
            first = Some(range);
        }
    }
    first.map(|r| f.original(r))
}

/// Every word, or one spelled like it (words of four or more letters may be
/// off by about one letter in four): the range of the first.
fn approximate(f: &Folded, words: &[String]) -> Option<Range<usize>> {
    if words.is_empty() {
        return None;
    }
    let candidates = word_ranges(&f.text);
    let mut first: Option<Range<usize>> = None;
    for word in words {
        let len = word.chars().count();
        let found = if len < 4 {
            f.text.find(word.as_str()).map(|at| at..at + word.len())
        } else {
            let max = (len / 4).max(1);
            candidates.iter().find(|r| f.text.get((*r).clone()).is_some_and(|w| edit_distance(w, word) <= max)).cloned()
        };
        let range = found?;
        if first.as_ref().is_none_or(|r| range.start < r.start) {
            first = Some(range);
        }
    }
    first.map(|r| f.original(r))
}

/// Levenshtein distance between two strings, by chars.
pub fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    // `row[j]`: the distance from the chars of `a` so far to the first `j` of `b`.
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        // The previous row's `row[j]`, and the new row's `row[j]`, for each `j`.
        let mut diagonal = i;
        let mut left = i + 1;
        if let Some(first) = row.first_mut() {
            *first = left;
        }
        for (cb, cell) in b.iter().zip(row.iter_mut().skip(1)) {
            let up = *cell;
            let next = (diagonal + usize::from(ca != *cb)).min(left + 1).min(up + 1);
            diagonal = up;
            left = next;
            *cell = next;
        }
    }
    row.last().copied().unwrap_or_default()
}

/// The match with up to [`CONTEXT`] characters on each side, on one line.
fn snippet(text: &str, range: Range<usize>) -> String {
    // Ranges come from `Folded::original`, on char boundaries; anything else
    // shows the start of the text.
    let (Some(before), Some(after)) = (text.get(..range.start), text.get(range.end..)) else {
        return truncate(&one_line(text), 2 * CONTEXT);
    };
    let start = before.char_indices().rev().nth(CONTEXT - 1).map_or(0, |(i, _)| i);
    let end = after.char_indices().nth(CONTEXT).map_or(text.len(), |(i, _)| range.end + i);
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.push_str(&one_line(text.get(start..end).unwrap_or_default()));
    if end < text.len() {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_case_quotes_and_emphasis() {
        let text = "Mara’s *ship*  came\nIN";
        let f = fold(text);
        assert_eq!(f.text, "mara's ship came in");
        let at = f.text.find("ship came").unwrap();
        assert_eq!(&text[f.original(at..at + "ship came".len())], "ship*  came");
    }

    #[test]
    fn matches_words_and_approximate_spellings() {
        let f = fold("The harbourmaster had gone home.");
        assert!(all_words(&f, &words_of("home harbourmaster")).is_some());
        assert!(all_words(&f, &words_of("home harbor")).is_none());
        let range = approximate(&f, &words_of("harbormaster")).unwrap();
        assert_eq!(&"The harbourmaster had gone home."[range], "harbourmaster");
        assert!(approximate(&f, &words_of("lighthouse")).is_none());
    }

    #[test]
    fn distances_and_snippets() {
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("", "abc"), 3);
        let long = format!("{}needle{}", "a".repeat(100), "b".repeat(100));
        let s = snippet(&long, 100..106);
        assert!(s.starts_with('…') && s.ends_with('…') && s.contains("needle"));
        assert_eq!(s.chars().count(), 2 + 6 + 2 * CONTEXT);
        // A range off a char boundary (inside `é`) shows the text, not a panic.
        assert_eq!(snippet("é needle", 1..3), "é needle");
        assert_eq!(edit_distance("café", "cafe"), 1);
    }
}
