//! Which of a picker's items match what is typed, and in what order.

use gpui_kit::SharedString;

use super::{Match, PickerItem};
use crate::fuzzy;

/// The items that match `query`, best first: fuzzy matches of the label
/// and detail, then fuzzy matches of a keyword, then items whose search text
/// has every word of the query; dimmed items after the others. An exact
/// alias comes first of all.
pub(super) fn find(items: &[PickerItem], haystacks: &[String], query: &str) -> Vec<Match> {
    let mut matches: Vec<Match> = fuzzy::rank(query, haystacks.iter().map(String::as_str))
        .into_iter()
        .map(|r| Match { item: r.index, positions: r.positions, snippet: None })
        .collect();
    if !query.trim().is_empty() {
        matches.extend(keyword_matches(items, &matches, query));
    }
    let words: Vec<String> = query.split_whitespace().map(str::to_ascii_lowercase).collect();
    if !words.is_empty() {
        let matched: std::collections::HashSet<usize> = matches.iter().map(|m| m.item).collect();
        for (ix, item) in items.iter().enumerate() {
            let Some(text) = item.search_text.as_ref().filter(|_| !matched.contains(&ix)) else { continue };
            let lower = text.to_ascii_lowercase();
            if words.iter().all(|w| lower.contains(w.as_str())) {
                let at = words.first().and_then(|w| lower.find(w.as_str())).unwrap_or(0);
                matches.push(Match { item: ix, positions: Vec::new(), snippet: Some(snippet(text, at).into()) });
            }
        }
    }
    // An explicit title or search term beats incidental letters in a
    // different command. Keep the fuzzy order for partial matches.
    // Preserve the picker's order for ties and keep dimmed entries last.
    matches.sort_by_key(|m| items.get(m.item).map(|item| {
        let term = query.trim();
        let title = item.label.trim_end_matches('…').eq_ignore_ascii_case(term.trim_end_matches('…'));
        let keyword = !term.is_empty() && item.keywords.iter().any(|k| k.eq_ignore_ascii_case(term));
        (item.dimmed, !title, !keyword)
    }));
    // An exact alias wins, typed with or without a leading `:`; even a dimmed
    // one, or Enter would run something the writer didn't name.
    let typed = query.trim().trim_start_matches(':');
    if let Some(item) = items.iter().position(|i| i.aliases.contains(&typed)) {
        matches.retain(|m| m.item != item);
        matches.insert(0, Match { item, positions: Vec::new(), snippet: None });
    }
    matches
}

/// Items not in `matched` with a keyword that fuzzy-matches `query`, best
/// match first; the keyword is shown beside the label (after the detail).
fn keyword_matches(items: &[PickerItem], matched: &[Match], query: &str) -> Vec<Match> {
    let matched: std::collections::HashSet<usize> = matched.iter().map(|m| m.item).collect();
    let keywords: Vec<(usize, &SharedString)> = (items.iter().enumerate())
        .filter(|(ix, _)| !matched.contains(ix))
        .flat_map(|(ix, item)| item.keywords.iter().map(move |k| (ix, k)))
        .collect();
    let mut seen = std::collections::HashSet::new();
    fuzzy::rank(query, keywords.iter().map(|(_, k)| k.as_ref()))
        .into_iter()
        .filter_map(|r| keywords.get(r.index))
        // The best of an item's keywords, once.
        .filter(|(ix, _)| seen.insert(*ix))
        .filter_map(|&(ix, keyword)| {
            let detail = items.get(ix)?.detail.as_ref();
            let snippet = detail.map_or_else(|| keyword.clone(), |d| format!("{d} · {keyword}").into());
            Some(Match { item: ix, positions: Vec::new(), snippet: Some(snippet) })
        })
        .collect()
}

/// Some words of `text` around byte `at`.
fn snippet(text: &str, at: usize) -> String {
    let at = text.floor_char_boundary(at);
    // Whole words: from after a space, to before one.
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
    use super::{PickerItem, find};

    #[test]
    fn search_text_matches_after_labels() {
        let items = vec![
            PickerItem::new("Keyboard › Pickers"),
            PickerItem::new("Writing › Scenes").search_text("Each scene is a file with a dialect of Markdown."),
            PickerItem::new("Annotations › Dialects").search_text("Spelling follows the project's dialect."),
        ];
        let haystacks: Vec<String> = items.iter().map(PickerItem::haystack).collect();
        let rows = |query| find(&items, &haystacks, query).iter().map(|m| m.item).collect::<Vec<_>>();
        assert_eq!(rows("dialect"), [2, 1], "the heading first, then the text");
        assert_eq!(rows("markdown file"), [1], "every word, in any order");
        assert_eq!(rows("pickers"), [0]);
        let found = find(&items, &haystacks, "markdown");
        assert_eq!(found[0].snippet.as_deref(), Some("…is a file with a dialect of Markdown."));
    }

    #[test]
    fn keywords_match_after_labels_and_before_text() {
        let items = vec![
            PickerItem::new("Appearance › Prose typography").search_text("The font of the prose."),
            PickerItem::new("Writing › Autocorrect").keywords(["smart quotes", "typographer"]),
            PickerItem::new("Typewriter scrolling").search_text("Keeps the cursor still."),
            PickerItem::new("Settings").detail("Manual").keywords(["preferences", "options"]),
            PickerItem::new("Appearance › Themes").keywords(["typeface"]).search_text("A typeface is not a theme."),
        ];
        let haystacks: Vec<String> = items.iter().map(PickerItem::haystack).collect();
        let rows = |query| find(&items, &haystacks, query).iter().map(|m| m.item).collect::<Vec<_>>();
        assert_eq!(rows("smart quotes"), [1], "a keyword the section doesn't use");
        let typ = rows("typ");
        let tier = |rows: &[usize]| {
            let mut rows = rows.to_vec();
            rows.sort_unstable();
            rows
        };
        assert_eq!((tier(&typ[..2]), tier(&typ[2..])), (vec![0, 2], vec![1, 4]), "titles first, then keywords");
        assert_eq!(rows("prefs"), [3], "keywords match fuzzily");
        let found = find(&items, &haystacks, "options");
        assert_eq!(found[0].snippet.as_deref(), Some("Manual · options"), "the keyword beside the detail");
        assert_eq!(rows("font"), [0], "then the text");
        assert_eq!(rows(""), [0, 1, 2, 3, 4], "no query: everything once");
    }

    #[test]
    fn dimmed_items_come_last_unless_named_exactly() {
        let items = vec![
            PickerItem::new("Add comment…").aliases(&["comment"]).dimmed(None),
            PickerItem::new("Next comment").dimmed(None),
            PickerItem::new("Show the comments of every scene"),
        ];
        let haystacks: Vec<String> = items.iter().map(PickerItem::haystack).collect();
        let rows = |query| find(&items, &haystacks, query).iter().map(|m| m.item).collect::<Vec<_>>();
        assert_eq!(rows(""), [2, 0, 1]);
        assert_eq!(rows("comm").first(), Some(&2), "what can run first, though it matches less well");
        assert_eq!(rows("comment").first(), Some(&0), "named exactly");
    }
}
