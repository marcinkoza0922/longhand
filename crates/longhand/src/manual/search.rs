//! Ranked fuzzy search across the entire manual (`docs/design/ui/help.md`):
//! matches section titles, then keywords, then sections whose text has every
//! word of the query. Follows the same ranking and highlighting model as
//! [`crate::settings::search`].

use std::collections::HashSet;

use gpui_kit::App;

use super::{chapters, expand, search_text, section_keywords, sections};
use crate::fuzzy;

/// What a manual section matched on, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Title,
    Keyword,
    Text,
}

/// One searchable section of the manual, expanded for the active keymap.
#[derive(Debug, Clone)]
pub struct Entry {
    pub chapter: usize,
    /// Empty for the chapter's opening part.
    pub anchor: String,
    /// `Chapter › Section`, or `Chapter` for the opening part.
    pub label: String,
    pub keywords: Vec<String>,
    /// Plain body text without Markdown marks, for every-word matching.
    pub text: String,
    /// Lowercased `text`, precomputed for faster filtering while typing.
    text_lower: String,
}

/// A section that matched the query.
#[derive(Debug, Clone)]
pub struct Hit {
    pub chapter: usize,
    pub anchor: String,
    pub label: String,
    #[cfg_attr(not(test), expect(dead_code, reason = "what the hit matched on; the view needs only the order"))]
    pub tier: Tier,
    /// Byte offsets of the matched characters in [`Self::label`], for a title match.
    pub positions: Vec<usize>,
    /// Matched keyword for [`Tier::Keyword`], or an excerpt for [`Tier::Text`].
    pub detail: Option<String>,
}

/// Build the searchable index of every chapter and section for the active keymap.
pub fn index(cx: &App) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (chapter_ix, chapter) in chapters().iter().enumerate() {
        let mut keywords = section_keywords(chapter.source);
        for section in sections(&expand(chapter.source, cx)) {
            let label = if section.anchor.is_empty() {
                chapter.title.clone()
            } else {
                format!("{} › {}", chapter.title, section.title)
            };
            let entry_keywords = keywords
                .iter()
                .position(|(anchor, _)| *anchor == section.anchor)
                .map_or_else(Vec::new, |ix| keywords.swap_remove(ix).1);
            let text = search_text(&section);
            let text_lower = text.to_lowercase();
            entries.push(Entry {
                chapter: chapter_ix,
                anchor: section.anchor,
                label,
                keywords: entry_keywords,
                text,
                text_lower,
            });
        }
    }
    entries
}

/// Sections matching `query`, best first. An empty query returns nothing so
/// the current chapter is shown instead.
pub fn search(query: &str, entries: &[Entry]) -> Vec<Hit> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |ix: usize, tier: Tier, positions: Vec<usize>, detail: Option<String>, hits: &mut Vec<Hit>| {
        if let Some(entry) = entries.get(ix)
            && seen.insert(ix)
        {
            hits.push(Hit {
                chapter: entry.chapter,
                anchor: entry.anchor.clone(),
                label: entry.label.clone(),
                tier,
                positions,
                detail,
            });
        }
    };
    for ranked in fuzzy::rank(query, entries.iter().map(|e| e.label.as_str())) {
        add(ranked.index, Tier::Title, ranked.positions, None, &mut hits);
    }
    let keywords: Vec<(usize, &str)> =
        entries.iter().enumerate().flat_map(|(ix, e)| e.keywords.iter().map(move |k| (ix, k.as_str()))).collect();
    for ranked in fuzzy::rank(query, keywords.iter().map(|(_, k)| *k)) {
        if let Some(&(ix, keyword)) = keywords.get(ranked.index) {
            add(ix, Tier::Keyword, Vec::new(), Some(keyword.to_owned()), &mut hits);
        }
    }
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    for (ix, entry) in entries.iter().enumerate() {
        if words.iter().all(|w| entry.text_lower.contains(w.as_str())) {
            let at = words.first().and_then(|w| entry.text_lower.find(w.as_str())).unwrap_or(0);
            add(ix, Tier::Text, Vec::new(), Some(snippet(&entry.text, at)), &mut hits);
        }
    }
    hits
}

/// Some words of `text` around byte `at`.
fn snippet(text: &str, at: usize) -> String {
    let at = text.floor_char_boundary(at);
    let mut start = text.floor_char_boundary(at.saturating_sub(30));
    if start > 0 {
        start = text.get(start..at).and_then(|t| t.find(' ')).map_or(start, |space| start + space + 1);
    }
    let mut end = text.floor_char_boundary(at.saturating_add(90));
    if end < text.len() {
        end = text.get(at..end).and_then(|t| t.rfind(' ')).map_or(end, |space| at + space);
    }
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.push_str(text.get(start..end).unwrap_or_default().trim());
    if end < text.len() {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(label: &str, keywords: &[&str], text: &str) -> Entry {
        let anchor = match label.split_once(" › ") {
            Some((_, s)) => super::super::slug(s),
            None => String::new(),
        };
        Entry {
            chapter: 0,
            anchor,
            label: label.to_owned(),
            keywords: keywords.iter().map(|k| (*k).to_owned()).collect(),
            text: text.to_owned(),
            text_lower: text.to_lowercase(),
        }
    }

    #[test]
    fn empty_query_returns_no_hits() {
        let entries = [entry("Getting started", &[], "Welcome to Longhand.")];
        assert!(search("", &entries).is_empty());
        assert!(search("   ", &entries).is_empty());
    }

    #[test]
    fn titles_rank_above_keywords_above_text() {
        let entries = [
            entry("Appearance › Prose typography", &["typeface"], "Choose the font for your prose."),
            entry("Appearance › Themes", &["palette"], "A typeface is not a theme."),
            entry("Writing › Autocorrect", &["smart quotes"], "Straight quotes become curly."),
            entry("Keyboard › Pickers", &[], "Fuzzy search everywhere."),
        ];
        let hits = search("typeface", &entries);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].label, "Appearance › Prose typography");
        assert_eq!(hits[0].tier, Tier::Keyword);
        assert_eq!(hits[0].detail.as_deref(), Some("typeface"));
        assert_eq!(hits[1].label, "Appearance › Themes");
        assert_eq!(hits[1].tier, Tier::Text);

        let hits = search("smart quotes", &entries);
        assert_eq!(hits.first().map(|h| h.label.as_str()), Some("Writing › Autocorrect"));
        assert_eq!(hits.first().map(|h| h.tier), Some(Tier::Keyword));

        let hits = search("pick", &entries);
        assert_eq!(hits.first().map(|h| h.label.as_str()), Some("Keyboard › Pickers"));
        assert_eq!(hits.first().map(|h| h.tier), Some(Tier::Title));
        assert!(!hits[0].positions.is_empty());
    }

    #[test]
    fn text_search_requires_every_word() {
        let entries = [
            entry("Writing › Scenes", &[], "Each scene is a Markdown file in the manuscript."),
            entry("Files", &[], "Plain files on disk."),
        ];
        let hits = search("markdown manuscript", &entries);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].label, "Writing › Scenes");
        assert!(hits[0].detail.as_deref().is_some_and(|d| d.contains("Markdown")));
        assert!(search("markdown disk", &entries).is_empty());
    }
}
