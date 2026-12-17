//! Automatic entity links (`docs/design/editor/entity-links.md`): finding
//! entity names and aliases in prose, and the index of which scenes mention
//! which entities.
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
//!
//! `link` and `no-link` annotations override the matching ([`LinkOverride`],
//! [`Linker::find_with`]):
//! - An override claims its range first; automatic matching then runs on
//!   the rest of the text, so no automatic or ambiguous mention overlaps an
//!   override. (A `no-link` on "Mara" in "Mara Voss" leaves "Voss" free to
//!   link on its own.)
//! - A `link` is a mention of its target, whatever the text says, so it
//!   also settles an ambiguous name. A `link` to an entity that no longer
//!   exists is not a mention (the app shows it as broken), but it still
//!   keeps automatic links out of its range.
//! - Overlapping overrides resolve like names: leftmost, then longest.
//!   Empty ones are ignored.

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
/// (`crate::annotation::SceneAnnotations::link_overrides`). See the module
/// docs for how they apply.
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

/// Finds entity names in prose. Built once from the Codex and reused for
/// every scene; rebuild it when an entity's name or aliases change.
#[derive(Debug, Clone, Default)]
pub struct Linker {
    /// Matches every pattern, linked and ambiguous alike. `None` when there
    /// are no patterns.
    matcher: Option<AhoCorasick>,
    /// What each pattern of `matcher` stands for, by pattern id.
    targets: Vec<Target>,
    ambiguous: Vec<Ambiguous>,
    /// Every entity the linker was built from, names or not, so that a
    /// `link` override to a deleted entity can be told apart.
    entities: BTreeSet<Slug>,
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
        let mut known = BTreeSet::new();
        for (id, name, aliases) in entities {
            known.insert(id.clone());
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
        Self { matcher, targets, ambiguous, entities: known }
    }

    /// Linked mentions in `text`, sorted by start and non-overlapping.
    pub fn find(&self, text: &str) -> Vec<Mention> {
        self.find_with(text, &[])
    }

    /// Occurrences of ambiguous names in `text`, sorted and non-overlapping
    /// with each other and with [`Self::find`]'s results.
    pub fn find_ambiguous(&self, text: &str) -> Vec<AmbiguousMention> {
        self.find_ambiguous_with(text, &[])
    }

    /// Like [`Self::find`], with `link` and `no-link` overrides applied (in
    /// any order): automatic matching skips the overrides' ranges, and each
    /// `link` to an entity the linker knows is a mention of it. Sorted by
    /// start and non-overlapping.
    pub fn find_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<Mention> {
        let overrides = resolve(overrides);
        let claimed: Vec<Range<usize>> = overrides.iter().map(|o| o.range.clone()).collect();
        let mut out: Vec<Mention> = self.linked(text, &claimed);
        out.extend(overrides.into_iter().filter_map(|o| {
            let entity = o.target.filter(|t| self.entities.contains(t))?;
            Some(Mention { range: o.range, entity })
        }));
        out.sort_by_key(|m| (m.range.start, m.range.end));
        out
    }

    /// Like [`Self::find_ambiguous`], with overrides applied: an override
    /// (`link` or `no-link`) settles any ambiguous name it overlaps.
    pub fn find_ambiguous_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<AmbiguousMention> {
        if self.ambiguous.is_empty() {
            return Vec::new();
        }
        let mut claimed: Vec<Range<usize>> = resolve(overrides).into_iter().map(|o| o.range).collect();
        let linked = self.linked(text, &claimed);
        claimed.extend(linked.into_iter().map(|m| m.range));
        claimed.sort_by_key(|r| r.start);
        self.select(text, true, &claimed)
            .into_iter()
            .map(|(range, target)| match target {
                Target::Ambiguous(name) => AmbiguousMention { range, name: *name },
                Target::Entity(_) => unreachable!("only ambiguous targets selected"),
            })
            .collect()
    }

    /// Whether the linker was built with this entity: a `link` override to
    /// an entity it doesn't know is broken.
    pub fn has_entity(&self, id: &Slug) -> bool {
        self.entities.contains(id)
    }

    /// Automatic mentions outside `claimed` (sorted, non-overlapping).
    fn linked(&self, text: &str, claimed: &[Range<usize>]) -> Vec<Mention> {
        self.select(text, false, claimed)
            .into_iter()
            .map(|(range, target)| match target {
                Target::Entity(entity) => Mention { range, entity: entity.clone() },
                Target::Ambiguous(_) => unreachable!("only linked targets selected"),
            })
            .collect()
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
        let projection = crate::draft::projection::Projection::new(text);
        let text = projection.text.as_ref();
        let mut candidates: Vec<(Range<usize>, &Target)> = matcher
            .find_overlapping_iter(text)
            .filter_map(|m| {
                let target = self.targets.get(m.pattern().as_usize())?;
                let wanted = matches!(target, Target::Ambiguous(_)) == ambiguous;
                (wanted && at_word_boundaries(text, m.start(), m.end())).then(|| (projection.source(m.range()), target))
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
/// are not letters or digits. Offsets inside a character are not.
fn at_word_boundaries(text: &str, start: usize, end: usize) -> bool {
    let (Some(before), Some(after)) = (text.get(..start), text.get(end..)) else { return false };
    let (before, after) = (before.chars().next_back(), after.chars().next());
    !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
}

/// Overrides that apply, sorted and non-overlapping: empty ones dropped,
/// overlaps resolved leftmost, then longest.
fn resolve(overrides: &[LinkOverride]) -> Vec<LinkOverride> {
    let mut sorted: Vec<&LinkOverride> = overrides.iter().filter(|o| !o.range.is_empty()).collect();
    sorted.sort_by(|a, b| a.range.start.cmp(&b.range.start).then(b.range.end.cmp(&a.range.end)));
    let mut out: Vec<LinkOverride> = Vec::with_capacity(sorted.len());
    for o in sorted {
        if out.last().is_none_or(|last| o.range.start >= last.range.end) {
            out.push(o.clone());
        }
    }
    out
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
mod tests;

pub mod rename;
