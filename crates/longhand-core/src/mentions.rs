//! Automatic entity links (`docs/design/editor/entity-links.md`): finding
//! entity names and aliases in prose, attributing matches to fields,
//! consolidating adjacent same-entity links, and the mention index.
//!
//! Matching rules:
//! - A name, structured name part, or alias matches only at word boundaries:
//!   the characters before and after the match are not letters or digits.
//! - Matching is case-sensitive, except that a name written with a lowercase
//!   first letter ("the Voss girl") also matches with it capitalized.
//! - Overlapping matches resolve leftmost, then longest: "Mara Voss" wins over
//!   "Mara" at the same place. When a composed `first_name` + `last_name`
//!   matches, it disambiguates as one span and decomposes into two adjacent
//!   field-attributed mentions (`first_name` and `last_name`).
//! - A name shared by two or more entities is never linked automatically; it
//!   is reported as [`Ambiguous`] instead.
//! - Names shorter than two characters are ignored.
//!
//! `link` and `no-link` annotations override the matching ([`LinkOverride`],
//! [`Linker::find_with`]):
//! - An override claims its range first; automatic matching then runs on
//!   the rest of the text, so no automatic or ambiguous mention overlaps an
//!   override.
//! - A `link` may point to the entry as a whole (`field: None`) or to a
//!   specific field (`field: Some("born")`, `field: Some("aliases")`, …).

use std::collections::BTreeMap;
use std::ops::Range;

use crate::Slug;
use crate::draft::projection::Projection;

mod linker;
pub mod rename;
#[cfg(test)]
mod tests;

pub use linker::{LinkEntity, Linker, capitalize_first};

/// One linked occurrence of an entity (or one of its fields) in some prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// Byte range of the matched text in the prose (without a possessive `'s`).
    pub range: Range<usize>,
    pub entity: Slug,
    /// Codex field key this mention points to (`"name"`, `"first_name"`,
    /// `"last_name"`, `"aliases"`, `"born"`, …), or `None` for a general entry link.
    pub field: Option<String>,
    /// For list fields such as `aliases`, the specific item value matched or targeted.
    pub field_value: Option<String>,
    /// Whether this mention came from a manual `link` annotation.
    pub manual: bool,
}

impl Mention {
    /// A general automatic mention of `entity` at `range`.
    pub fn auto(range: Range<usize>, entity: Slug) -> Self {
        Self { range, entity, field: None, field_value: None, manual: false }
    }
}

/// A `link` or `no-link` annotation, as the linker sees it
/// (`crate::annotation::DocumentAnnotations::link_overrides`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkOverride {
    /// Byte range in the prose.
    pub range: Range<usize>,
    /// `Some`: link this text to the entity. `None`: link nothing here.
    pub target: Option<Slug>,
    /// Optional Codex field key (`"first_name"`, `"born"`, …).
    pub field: Option<String>,
    /// Optional list-item discriminator (e.g. an alias spelling).
    pub field_value: Option<String>,
}

impl LinkOverride {
    pub fn link(range: Range<usize>, target: Slug) -> Self {
        Self { range, target: Some(target), field: None, field_value: None }
    }

    pub fn field_link(range: Range<usize>, target: Slug, field: impl Into<String>, value: Option<String>) -> Self {
        Self { range, target: Some(target), field: Some(field.into()), field_value: value }
    }

    pub fn no_link(range: Range<usize>) -> Self {
        Self { range, target: None, field: None, field_value: None }
    }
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

/// Whether two consecutive sorted mentions point to the same entity with only
/// whitespace (ignoring inline draft formatting markers) between them.
pub fn mentions_adjacent(prev: &Mention, next: &Mention, text: &str) -> bool {
    if prev.entity != next.entity || next.range.start < prev.range.end {
        return false;
    }
    let Some(between) = text.get(prev.range.end..next.range.start) else {
        return false;
    };
    if between.chars().all(char::is_whitespace) {
        return true;
    }
    // Check visible text when inline formatting/draft markers sit between spans.
    let projection = Projection::new(text);
    let vis_start = projection.visible(prev.range.end);
    let vis_end = projection.visible(next.range.start);
    projection
        .text
        .get(vis_start..vis_end)
        .is_some_and(|vis| vis.chars().all(char::is_whitespace))
}

/// Expand `index` in a sorted, non-overlapping `mentions` slice to the range of
/// mention indices belonging to the same consolidated adjacent same-entity group.
pub fn consolidate_adjacent_range(mentions: &[Mention], text: &str, index: usize) -> Range<usize> {
    if index >= mentions.len() {
        return index..index;
    }
    let mut start = index;
    while start > 0 {
        let (Some(prev), Some(curr)) = (mentions.get(start - 1), mentions.get(start)) else { break };
        if mentions_adjacent(prev, curr, text) {
            start -= 1;
        } else {
            break;
        }
    }
    let mut end = index + 1;
    while end < mentions.len() {
        let (Some(curr), Some(next)) = (mentions.get(end - 1), mentions.get(end)) else { break };
        if mentions_adjacent(curr, next, text) {
            end += 1;
        } else {
            break;
        }
    }
    start..end
}

/// Partition sorted, non-overlapping `mentions` into consolidated adjacent
/// same-entity index ranges.
pub fn consolidated_groups(mentions: &[Mention], text: &str) -> Vec<Range<usize>> {
    let mut groups = Vec::new();
    let mut i = 0;
    while i < mentions.len() {
        let mut end = i + 1;
        while end < mentions.len() {
            let (Some(prev), Some(next)) = (mentions.get(end - 1), mentions.get(end)) else { break };
            if mentions_adjacent(prev, next, text) {
                end += 1;
            } else {
                break;
            }
        }
        groups.push(i..end);
        i = end;
    }
    groups
}

/// Mention counts by document and Codex entry. Rebuilt from project files.
#[derive(Debug, Clone, Default)]
pub struct MentionIndex {
    /// Document ID → entry ID → number of consolidated mentions.
    by_scene: BTreeMap<Slug, BTreeMap<Slug, usize>>,
}

impl MentionIndex {
    /// Replace the counts for one document from its prose and its `link` and
    /// `no-link` annotations.
    pub fn update_document(&mut self, linker: &Linker, document_id: &Slug, prose: &str, overrides: &[LinkOverride]) {
        self.insert_counts(document_id.clone(), Self::counts(linker, prose, overrides));
    }

    pub(crate) fn counts(linker: &Linker, prose: &str, overrides: &[LinkOverride]) -> BTreeMap<Slug, usize> {
        let mentions = linker.find_with(prose, overrides);
        let mut counts: BTreeMap<Slug, usize> = BTreeMap::new();
        for group in consolidated_groups(&mentions, prose) {
            if let Some(first) = mentions.get(group.start) {
                *counts.entry(first.entity.clone()).or_default() += 1;
            }
        }
        counts
    }

    pub(crate) fn insert_counts(&mut self, document_id: Slug, counts: BTreeMap<Slug, usize>) {
        if counts.is_empty() {
            self.by_scene.remove(&document_id);
        } else {
            self.by_scene.insert(document_id, counts);
        }
    }

    pub fn remove_document(&mut self, document_id: &Slug) {
        self.by_scene.remove(document_id);
    }

    /// Entries mentioned in a document, most mentioned first, then by ID.
    pub fn entities_in(&self, document_id: &Slug) -> Vec<(Slug, usize)> {
        let mut out: Vec<(Slug, usize)> = self
            .by_scene
            .get(document_id)
            .map(|counts| counts.iter().map(|(e, n)| (e.clone(), *n)).collect())
            .unwrap_or_default();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Documents that mention an entry, with counts, sorted by document ID.
    /// Callers can put them in reading order.
    pub fn documents_mentioning(&self, entity: &Slug) -> Vec<(Slug, usize)> {
        self.by_scene
            .iter()
            .filter_map(|(id, counts)| counts.get(entity).map(|n| (id.clone(), *n)))
            .collect()
    }
}
