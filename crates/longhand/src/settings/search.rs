//! Searching settings (`docs/design/ui/settings.md#search`): fuzzy, with
//! [`crate::fuzzy`], over each setting's name, its page, group and key, and
//! its keywords; and by words over its description. A match on the name
//! ranks above one on the page, group or key, which ranks above one on a
//! keyword, which ranks above one on the description.

use std::collections::HashSet;

use super::registry::Setting;
use crate::fuzzy;

/// What a setting matched on, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Name,
    /// Its page, group or TOML key.
    Place,
    Keyword,
    Description,
}

/// A setting that matched the query.
#[derive(Debug, Clone)]
pub struct Hit {
    pub setting: &'static Setting,
    #[cfg_attr(not(test), expect(dead_code, reason = "what the hit matched on; the view needs only the order"))]
    pub tier: Tier,
    /// Byte offsets of the matched characters in the name, for a name match.
    pub positions: Vec<usize>,
}

/// The settings that match `query`, best first. An empty query matches
/// nothing: the page is shown instead.
pub fn search(query: &str, settings: &'static [Setting]) -> Vec<Hit> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |ix: usize, tier: Tier, positions: Vec<usize>, hits: &mut Vec<Hit>| {
        if let Some(setting) = settings.get(ix)
            && seen.insert(ix)
        {
            hits.push(Hit { setting, tier, positions });
        }
    };
    for ranked in fuzzy::rank(query, settings.iter().map(|s| s.name)) {
        add(ranked.index, Tier::Name, ranked.positions, &mut hits);
    }
    let places: Vec<String> = settings.iter().map(|s| format!("{} {} {}", s.page, s.group, s.key)).collect();
    for ranked in fuzzy::rank(query, places.iter().map(String::as_str)) {
        add(ranked.index, Tier::Place, Vec::new(), &mut hits);
    }
    let keywords: Vec<(usize, &str)> =
        settings.iter().enumerate().flat_map(|(ix, s)| s.keywords.iter().map(move |k| (ix, *k))).collect();
    for ranked in fuzzy::rank(query, keywords.iter().map(|(_, k)| *k)) {
        if let Some((ix, _)) = keywords.get(ranked.index) {
            add(*ix, Tier::Keyword, Vec::new(), &mut hits);
        }
    }
    // Descriptions are sentences: fuzzy matching would find almost any
    // query in them, so every word must be there.
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    for (ix, setting) in settings.iter().enumerate() {
        let description = setting.description.to_lowercase();
        if words.iter().all(|w| description.contains(w.as_str())) {
            add(ix, Tier::Description, Vec::new(), &mut hits);
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::{Tier, search};
    use crate::settings::registry::{Scope, settings};

    fn names(query: &str) -> Vec<&'static str> {
        search(query, settings(Scope::Config)).iter().map(|h| h.setting.name).collect()
    }

    #[test]
    fn names_rank_above_keywords_above_descriptions() {
        assert_eq!(names("line").first().copied(), Some("Line height"));
        assert!(names("line")[..2].contains(&"Line length"));
        assert_eq!(names("leading").first().copied(), Some("Line height"), "a keyword");
        assert_eq!(names("smart quotes").first().copied(), Some("Autocorrect"));
        assert_eq!(names("curly").first().copied(), Some("Autocorrect"));
        assert_eq!(names("typeface").first().copied(), Some("Prose font"));
        // "ellipsis" is a keyword of Autocorrect's and in its description.
        let hits = search("ellipsis", settings(Scope::Config));
        assert_eq!(hits.iter().filter(|h| h.setting.name == "Autocorrect").count(), 1, "each setting once");
        assert_eq!(hits.first().map(|h| h.tier), Some(Tier::Keyword));
    }

    #[test]
    fn pages_groups_and_keys_match() {
        assert!(names("prose.size").contains(&"Size"));
        assert!(names("focus mode").contains(&"Undimmed text"));
        assert!(names("what stays bright").contains(&"Undimmed text"));
        let images = names("images");
        assert!(["Format", "Downscaling", "Quality"].iter().all(|n| images.contains(n)), "{images:?}");
    }

    #[test]
    fn descriptions_need_every_word() {
        assert!(names("middle editor").contains(&"Typewriter scrolling"));
        assert!(names("zzzz").is_empty());
        assert!(names("  ").is_empty(), "an empty query shows the page");
    }
}
