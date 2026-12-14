//! Automatic entity links (`docs/design.md` §5): finding entity names and
//! aliases in prose, and the index of which scenes mention which entities.
//!
//! Matching rules:
//! - A name or alias matches only at word boundaries: the characters before
//!   and after the match are not letters or digits. So possessives match
//!   ("Mara's", "Voss’"), and "Marabel" doesn't match "Mara".
//! - Matching is case-sensitive, except that a name written with a lowercase
//!   first letter ("the Voss girl") also matches with it capitalized, as at
//!   the start of a sentence ("The Voss girl").
//! - Overlapping matches resolve leftmost, then longest: "Mara Voss" wins over
//!   "Mara" at the same place.
//! - A name shared by two or more entities is never linked automatically; it
//!   is reported as [`Ambiguous`] instead.
//! - Names shorter than two characters are ignored.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use aho_corasick::{AhoCorasick, MatchKind};

use crate::Slug;

/// One linked occurrence of an entity in some prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// Byte range of the matched name in the prose (without a possessive `'s`).
    pub range: Range<usize>,
    pub entity: Slug,
}

/// A `link` or `no-link` annotation, as the linker sees it
/// (`crate::annotation::SceneAnnotations::link_overrides`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkOverride {
    /// Byte range in the prose.
    pub range: Range<usize>,
    /// `Some`: link this text to the entity. `None`: link nothing here.
    pub target: Option<Slug>,
}

/// A name that more than one entity uses, so it isn't linked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ambiguous {
    pub name: String,
    /// The entities that use the name, sorted.
    pub entities: Vec<Slug>,
}

/// An occurrence of an ambiguous name in some prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmbiguousMention {
    pub range: Range<usize>,
    /// Index into [`Linker::ambiguous`].
    pub name: usize,
}

/// Finds entity names in prose. Built once from the bible and reused for
/// every scene; rebuild it when an entity's name or aliases change.
#[derive(Debug, Clone, Default)]
pub struct Linker {
    /// Matches every pattern, linked and ambiguous alike. `None` when there
    /// are no patterns.
    matcher: Option<AhoCorasick>,
    /// What each pattern of `matcher` stands for, by pattern id.
    targets: Vec<Target>,
    ambiguous: Vec<Ambiguous>,
}

#[derive(Debug, Clone)]
enum Target {
    Entity(Slug),
    /// Index into `Linker::ambiguous`.
    Ambiguous(usize),
}

/// A pattern while building: the entities that produce it, and the name it
/// came from (the name itself, or the lowercase-initial name it capitalizes).
#[derive(Default)]
struct PatternInfo {
    entities: BTreeSet<Slug>,
    written: Option<String>,
    derived_from: Option<String>,
}

impl Linker {
    /// Build a linker from `(entity id, name, aliases)` triples.
    pub fn new<'a>(entities: impl IntoIterator<Item = (&'a Slug, &'a str, &'a [String])>) -> Self {
        let mut patterns: BTreeMap<String, PatternInfo> = BTreeMap::new();
        for (id, name, aliases) in entities {
            // pattern -> (the name as written, whether it is that name itself)
            let mut own: BTreeMap<String, (String, bool)> = BTreeMap::new();
            for raw in std::iter::once(name).chain(aliases.iter().map(String::as_str)) {
                let written = raw.trim();
                if written.chars().count() < 2 {
                    continue;
                }
                own.insert(written.to_owned(), (written.to_owned(), true));
                if let Some(capitalized) = capitalize_first(written) {
                    own.entry(capitalized).or_insert_with(|| (written.to_owned(), false));
                }
            }
            for (pattern, (written, is_written)) in own {
                let info = patterns.entry(pattern).or_default();
                info.entities.insert(id.clone());
                if is_written {
                    info.written = Some(written);
                } else if info.derived_from.is_none() {
                    info.derived_from = Some(written);
                }
            }
        }

        // Group ambiguous patterns by the name they are written as, so a
        // shared "the captain" is reported once, not again as "The captain".
        let mut ambiguous: BTreeMap<String, BTreeSet<Slug>> = BTreeMap::new();
        for info in patterns.values().filter(|i| i.entities.len() > 1) {
            let name = info.written.clone().or_else(|| info.derived_from.clone()).unwrap_or_default();
            ambiguous.entry(name).or_default().extend(info.entities.iter().cloned());
        }
        let ambiguous: Vec<Ambiguous> = ambiguous
            .into_iter()
            .map(|(name, entities)| Ambiguous { name, entities: entities.into_iter().collect() })
            .collect();

        let mut strings = Vec::with_capacity(patterns.len());
        let mut targets = Vec::with_capacity(patterns.len());
        for (pattern, info) in patterns {
            let target = if info.entities.len() == 1 {
                Target::Entity(info.entities.into_iter().next().expect("one entity"))
            } else {
                let name = info.written.or(info.derived_from).unwrap_or_default();
                let ix = ambiguous.iter().position(|a| a.name == name).expect("grouped above");
                Target::Ambiguous(ix)
            };
            strings.push(pattern);
            targets.push(target);
        }
        let matcher = (!strings.is_empty()).then(|| {
            AhoCorasick::builder()
                .match_kind(MatchKind::Standard)
                .build(&strings)
                .expect("patterns are plain strings")
        });
        Self { matcher, targets, ambiguous }
    }

    /// Linked mentions in `text`, sorted by start and non-overlapping.
    pub fn find(&self, text: &str) -> Vec<Mention> {
        self.select(text, false, &[])
            .into_iter()
            .map(|(range, target)| match target {
                Target::Entity(entity) => Mention { range, entity: entity.clone() },
                Target::Ambiguous(_) => unreachable!("only linked targets selected"),
            })
            .collect()
    }

    /// Occurrences of ambiguous names in `text`, sorted and non-overlapping
    /// with each other and with [`Self::find`]'s results.
    pub fn find_ambiguous(&self, text: &str) -> Vec<AmbiguousMention> {
        if self.ambiguous.is_empty() {
            return Vec::new();
        }
        let linked: Vec<Range<usize>> = self.find(text).into_iter().map(|m| m.range).collect();
        self.select(text, true, &linked)
            .into_iter()
            .map(|(range, target)| match target {
                Target::Ambiguous(name) => AmbiguousMention { range, name: *name },
                Target::Entity(_) => unreachable!("only ambiguous targets selected"),
            })
            .collect()
    }

    /// Like [`Self::find`], with `link` and `no-link` overrides applied
    /// (sorted by start): automatic mentions that overlap an override are
    /// dropped, and each `link` override is a mention of its target.
    pub fn find_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<Mention> {
        let ranges: Vec<Range<usize>> = overrides.iter().map(|o| o.range.clone()).collect();
        let mut out: Vec<Mention> = self.find(text).into_iter().filter(|m| !overlaps_any(&m.range, &ranges)).collect();
        out.extend(overrides.iter().filter_map(|o| Some(Mention { range: o.range.clone(), entity: o.target.clone()? })));
        out.sort_by_key(|m| (m.range.start, m.range.end));
        out
    }

    /// Like [`Self::find_ambiguous`], without those an override covers.
    pub fn find_ambiguous_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<AmbiguousMention> {
        let ranges: Vec<Range<usize>> = overrides.iter().map(|o| o.range.clone()).collect();
        self.find_ambiguous(text).into_iter().filter(|m| !overlaps_any(&m.range, &ranges)).collect()
    }

    /// Names shared by more than one entity, sorted by name.
    pub fn ambiguous(&self) -> &[Ambiguous] {
        &self.ambiguous
    }

    /// Whether the linker has no names at all.
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    /// Matches of linked (or, with `ambiguous`, ambiguous) patterns at word
    /// boundaries, resolved leftmost then longest, skipping any that overlap
    /// `exclude` (sorted, non-overlapping).
    fn select(&self, text: &str, ambiguous: bool, exclude: &[Range<usize>]) -> Vec<(Range<usize>, &Target)> {
        let Some(matcher) = &self.matcher else {
            return Vec::new();
        };
        let mut candidates: Vec<(Range<usize>, &Target)> = matcher
            .find_overlapping_iter(text)
            .filter_map(|m| {
                let target = &self.targets[m.pattern().as_usize()];
                let wanted = matches!(target, Target::Ambiguous(_)) == ambiguous;
                (wanted && at_word_boundaries(text, m.start(), m.end())).then(|| (m.range(), target))
            })
            .filter(|(range, _)| !overlaps_any(range, exclude))
            .collect();
        candidates.sort_by(|a, b| a.0.start.cmp(&b.0.start).then(b.0.end.cmp(&a.0.end)));
        let mut out: Vec<(Range<usize>, &Target)> = Vec::new();
        for (range, target) in candidates {
            if out.last().is_none_or(|(last, _)| range.start >= last.end) {
                out.push((range, target));
            }
        }
        out
    }
}

/// `name` with its first character uppercased, if that character is lowercase.
fn capitalize_first(name: &str) -> Option<String> {
    let mut chars = name.chars();
    let first = chars.next()?;
    if !first.is_lowercase() {
        return None;
    }
    let mut out: String = first.to_uppercase().collect();
    out.push_str(chars.as_str());
    (out != name).then_some(out)
}

/// Whether the characters just before `start` and just after `end` (if any)
/// are not letters or digits.
fn at_word_boundaries(text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].chars().next_back();
    let after = text[end..].chars().next();
    !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
}

fn overlaps_any(range: &Range<usize>, sorted: &[Range<usize>]) -> bool {
    // First excluded range that ends after this one starts.
    let ix = sorted.partition_point(|r| r.end <= range.start);
    sorted.get(ix).is_some_and(|r| r.start < range.end)
}

/// Which scenes mention which entities, with counts. Always rebuilt from
/// the files; never stored.
#[derive(Debug, Clone, Default)]
pub struct MentionIndex {
    /// scene → entity → number of mentions.
    by_scene: BTreeMap<Slug, BTreeMap<Slug, usize>>,
}

impl MentionIndex {
    /// Replace the counts for one scene from its prose and its `link` and
    /// `no-link` annotations.
    pub fn update_scene(&mut self, linker: &Linker, scene: &Slug, prose: &str, overrides: &[LinkOverride]) {
        let mut counts: BTreeMap<Slug, usize> = BTreeMap::new();
        for mention in linker.find_with(prose, overrides) {
            *counts.entry(mention.entity).or_default() += 1;
        }
        if counts.is_empty() {
            self.by_scene.remove(scene);
        } else {
            self.by_scene.insert(scene.clone(), counts);
        }
    }

    pub fn remove_scene(&mut self, scene: &Slug) {
        self.by_scene.remove(scene);
    }

    /// Entities mentioned in a scene with their counts, most mentioned first,
    /// then by id.
    pub fn entities_in(&self, scene: &Slug) -> Vec<(Slug, usize)> {
        let mut out: Vec<(Slug, usize)> = self
            .by_scene
            .get(scene)
            .map(|counts| counts.iter().map(|(e, n)| (e.clone(), *n)).collect())
            .unwrap_or_default();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Scenes that mention an entity, with counts, sorted by scene id.
    /// (Callers order them by reading order.)
    pub fn scenes_mentioning(&self, entity: &Slug) -> Vec<(Slug, usize)> {
        self.by_scene
            .iter()
            .filter_map(|(scene, counts)| counts.get(entity).map(|n| (scene.clone(), *n)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slug(s: &str) -> Slug {
        Slug::new(s).unwrap()
    }

    /// A linker from `(id, name, aliases)`.
    fn linker(entities: &[(&str, &str, &[&str])]) -> Linker {
        let owned: Vec<(Slug, String, Vec<String>)> = entities
            .iter()
            .map(|(id, name, aliases)| (slug(id), name.to_string(), aliases.iter().map(|a| a.to_string()).collect()))
            .collect();
        Linker::new(owned.iter().map(|(id, name, aliases)| (id, name.as_str(), aliases.as_slice())))
    }

    /// `(matched text, entity)` for each mention.
    fn found<'t>(linker: &Linker, text: &'t str) -> Vec<(&'t str, String)> {
        linker.find(text).into_iter().map(|m| (&text[m.range], m.entity.to_string())).collect()
    }

    #[test]
    fn possessives_match() {
        let l = linker(&[("mara-voss", "Mara Voss", &["Mara", "Voss"])]);
        let text = "Mara's coat. Mara’s hat. The Voss’ house. Voss's.";
        let got: Vec<_> = found(&l, text).into_iter().map(|(t, _)| t).collect();
        assert_eq!(got, vec!["Mara", "Mara", "Voss", "Voss"]);
    }

    #[test]
    fn no_match_inside_words() {
        let l = linker(&[("mara", "Mara", &[]), ("ash", "Ash", &[])]);
        assert!(l.find("Marabel and Ashford met InMara.").is_empty());
        assert!(l.find("Mara2 and _Mara").iter().all(|m| m.range.start > 0));
        assert_eq!(found(&l, "(Mara) Ash."), vec![("Mara", "mara".into()), ("Ash", "ash".into())]);
    }

    #[test]
    fn longest_wins_at_the_same_place() {
        let l = linker(&[("mara-voss", "Mara Voss", &["Mara"]), ("voss-senior", "Voss", &[])]);
        assert_eq!(
            found(&l, "Mara Voss saw Mara and Voss."),
            vec![
                ("Mara Voss", "mara-voss".into()),
                ("Mara", "mara-voss".into()),
                ("Voss", "voss-senior".into()),
            ]
        );
    }

    #[test]
    fn leftmost_wins_over_longer_later_match() {
        let l = linker(&[("a", "Port Calder", &[]), ("b", "Calder Bay", &[])]);
        assert_eq!(found(&l, "Port Calder Bay"), vec![("Port Calder", "a".into())]);
    }

    #[test]
    fn longest_wins_even_if_shorter_ends_at_a_word_boundary_inside() {
        // "the Voss girl" and "the Voss" both start at the same place.
        let l = linker(&[("mara", "Mara", &["the Voss girl"]), ("house", "the Voss", &[])]);
        assert_eq!(found(&l, "I saw the Voss girl."), vec![("the Voss girl", "mara".into())]);
        assert_eq!(found(&l, "I saw the Voss house."), vec![("the Voss", "house".into())]);
    }

    #[test]
    fn case_sensitive_except_capitalized_lowercase_names() {
        let l = linker(&[("mara", "Mara Voss", &["the Voss girl"])]);
        assert_eq!(
            found(&l, "The Voss girl left. Then the Voss girl came back."),
            vec![("The Voss girl", "mara".into()), ("the Voss girl", "mara".into())]
        );
        assert!(l.find("mara voss and THE VOSS GIRL").is_empty());
    }

    #[test]
    fn ambiguous_names_are_not_linked() {
        let l = linker(&[
            ("reyes", "Captain Reyes", &["the captain"]),
            ("holt", "Captain Holt", &["the captain"]),
            ("ship", "Gull", &[]),
        ]);
        assert_eq!(
            l.ambiguous(),
            &[Ambiguous { name: "the captain".into(), entities: vec![slug("holt"), slug("reyes")] }]
        );
        let text = "The captain met the captain and Captain Reyes on the Gull.";
        assert_eq!(found(&l, text), vec![("Captain Reyes", "reyes".into()), ("Gull", "ship".into())]);
        let amb: Vec<_> = l.find_ambiguous(text).into_iter().map(|a| (&text[a.range], a.name)).collect();
        assert_eq!(amb, vec![("The captain", 0), ("the captain", 0)]);
    }

    #[test]
    fn ambiguous_matches_skip_linked_mentions() {
        let l = linker(&[("a", "Reyes", &[]), ("b", "Reyes", &[]), ("c", "Captain Reyes", &[])]);
        assert_eq!(l.ambiguous()[0].name, "Reyes");
        let text = "Captain Reyes and Reyes.";
        assert_eq!(found(&l, text), vec![("Captain Reyes", "c".into())]);
        let amb: Vec<_> = l.find_ambiguous(text).into_iter().map(|a| &text[a.range]).collect();
        assert_eq!(amb, vec!["Reyes"]);
    }

    #[test]
    fn name_repeated_within_one_entity_is_not_ambiguous() {
        let l = linker(&[("mara", "Mara", &["Mara", " Mara ", "M"])]);
        assert!(l.ambiguous().is_empty());
        assert_eq!(found(&l, "M. Mara"), vec![("Mara", "mara".into())]);
    }

    #[test]
    fn multibyte_text_around_matches() {
        let l = linker(&[("zoe", "Zoë", &["Ångström"]), ("mara", "Mara", &[])]);
        let text = "«Zoë» — Ångström’s; éMara Mara… 日本Mara 日本 Mara";
        let got: Vec<_> = found(&l, text).into_iter().map(|(t, _)| t).collect();
        // "éMara" and "日本Mara" are inside words (é and 日 are letters).
        assert_eq!(got, vec!["Zoë", "Ångström", "Mara", "Mara"]);
    }

    #[test]
    fn empty_linker() {
        let l = Linker::new(std::iter::empty());
        assert!(l.is_empty());
        assert!(l.find("Anything at all").is_empty());
        assert!(l.find_ambiguous("Anything at all").is_empty());
        assert!(l.ambiguous().is_empty());
        assert!(Linker::default().find("x").is_empty());
        let short = linker(&[("x", "X", &[" ", "Y"])]);
        assert!(short.is_empty());
    }

    #[test]
    fn mention_index_counts() {
        let l = linker(&[("mara", "Mara", &[]), ("tobin", "Tobin", &[])]);
        let (a, b) = (slug("a"), slug("b"));
        let mut index = MentionIndex::default();
        index.update_scene(&l, &a, "Mara and Tobin. Mara again.", &[]);
        index.update_scene(&l, &b, "Tobin alone.", &[]);
        assert_eq!(index.entities_in(&a), vec![(slug("mara"), 2), (slug("tobin"), 1)]);
        assert_eq!(index.scenes_mentioning(&slug("tobin")), vec![(a.clone(), 1), (b.clone(), 1)]);

        index.update_scene(&l, &b, "Nobody here.", &[]);
        assert!(index.entities_in(&b).is_empty());
        assert!(!index.by_scene.contains_key(&b), "scenes without mentions are dropped");
        index.remove_scene(&a);
        assert!(index.scenes_mentioning(&slug("mara")).is_empty());
    }
}
