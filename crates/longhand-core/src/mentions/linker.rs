//! Aho-Corasick entity linker with field-level attribution and composed-name
//! decomposition (`first_name` + `last_name`).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use aho_corasick::{AhoCorasick, MatchKind};

use super::{Ambiguous, AmbiguousMention, LinkOverride, Mention};
use crate::Slug;
use crate::draft::projection::Projection;
use crate::entity::{ALIASES_KEY, FIRST_NAME_KEY, LAST_NAME_KEY, NAME_KEY};

/// Structured name input for one Codex entity when building a [`Linker`].
#[derive(Debug, Clone, Copy)]
pub struct LinkEntity<'a> {
    pub id: &'a Slug,
    /// Display name (empty when `no_auto_link` is set on the entity type).
    pub name: &'a str,
    /// Base and timed `first_name` values (ignored when `name` is empty).
    pub first_names: &'a [String],
    /// Base and timed `last_name` values (ignored when `name` is empty).
    pub last_names: &'a [String],
    /// Base and timed `aliases`.
    pub aliases: &'a [String],
    /// Additional full names (e.g. timed `name` values; ignored when `name` is empty).
    pub extra_names: &'a [String],
}

/// Finds entity names in prose. Built once from the Codex and reused for
/// every document. Rebuild it when an entry's names or aliases change.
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
enum PatternSource {
    /// Composed `first_name` + `" "` + `last_name`, decomposed into two
    /// adjacent field mentions after disambiguation.
    Composed { first_len: usize, last_offset: usize },
    /// A single field (`"name"`, `"first_name"`, `"last_name"`, or `"aliases"`).
    Field { field: &'static str, value: Option<String> },
}

#[derive(Debug, Clone)]
enum Target {
    Entity { id: Slug, source: PatternSource },
    /// Index into `Linker::ambiguous`.
    Ambiguous(usize),
}

/// A pattern while building: the entities that produce it, its source on a
/// single entity, and the written spelling it came from.
#[derive(Default)]
struct PatternInfo {
    entities: BTreeSet<Slug>,
    source: Option<PatternSource>,
    written: Option<String>,
    derived_from: Option<String>,
}

impl Linker {
    /// Build a linker from `(entity id, name, aliases)` triples.
    pub fn new<'a>(entities: impl IntoIterator<Item = (&'a Slug, &'a str, &'a [String])>) -> Self {
        Self::from_entities(entities.into_iter().map(|(id, name, aliases)| LinkEntity {
            id,
            name,
            first_names: &[],
            last_names: &[],
            aliases,
            extra_names: &[],
        }))
    }

    /// Build a field-aware linker from structured [`LinkEntity`] records.
    pub fn from_entities<'a>(entities: impl IntoIterator<Item = LinkEntity<'a>>) -> Self {
        let mut patterns: BTreeMap<String, PatternInfo> = BTreeMap::new();
        let mut known = BTreeSet::new();

        for entry in entities {
            known.insert(entry.id.clone());
            // pattern -> (written spelling, is_written, source, priority)
            // Higher priority keeps the most specific attribution when the same
            // spelling appears in multiple fields on one entity.
            let mut own: BTreeMap<String, (String, bool, PatternSource, u8)> = BTreeMap::new();

            let mut register = |raw: &str, source: PatternSource, priority: u8| {
                let written = raw.trim();
                if written.chars().count() < 2 {
                    return;
                }
                let put = |map: &mut BTreeMap<String, (String, bool, PatternSource, u8)>,
                           pat: String,
                           written_s: String,
                           is_written: bool,
                           src: PatternSource,
                           prio: u8| {
                    match map.get_mut(&pat) {
                        Some(existing) if existing.3 >= prio => {
                            if is_written && !existing.1 {
                                existing.0 = written_s;
                                existing.1 = true;
                            }
                        }
                        Some(existing) => *existing = (written_s, is_written, src, prio),
                        None => {
                            map.insert(pat, (written_s, is_written, src, prio));
                        }
                    }
                };
                put(&mut own, written.to_owned(), written.to_owned(), true, source.clone(), priority);
                if let Some(capitalized) = capitalize_first(written) {
                    let cap_source = match source {
                        PatternSource::Composed { first_len, last_offset } => {
                            let diff = capitalized.len().saturating_sub(written.len());
                            PatternSource::Composed {
                                first_len: first_len + diff,
                                last_offset: last_offset + diff,
                            }
                        }
                        other => other,
                    };
                    put(&mut own, capitalized, written.to_owned(), false, cap_source, priority);
                }
            };

            let auto_name = !entry.name.trim().is_empty();
            if auto_name {
                // 1. Composed `first_name` + `last_name` (highest priority).
                for first in entry.first_names {
                    let f = first.trim();
                    if f.is_empty() {
                        continue;
                    }
                    for last in entry.last_names {
                        let l = last.trim();
                        if l.is_empty() {
                            continue;
                        }
                        let composed = format!("{f} {l}");
                        register(
                            &composed,
                            PatternSource::Composed { first_len: f.len(), last_offset: f.len() + 1 },
                            4,
                        );
                    }
                }
                // 2. Standalone `first_name` and `last_name`.
                for first in entry.first_names {
                    register(first, PatternSource::Field { field: FIRST_NAME_KEY, value: None }, 3);
                }
                for last in entry.last_names {
                    register(last, PatternSource::Field { field: LAST_NAME_KEY, value: None }, 3);
                }
                // 3. Top-level `name` and timed `extra_names`.
                register(entry.name, PatternSource::Field { field: NAME_KEY, value: None }, 2);
                for extra in entry.extra_names {
                    register(extra, PatternSource::Field { field: NAME_KEY, value: None }, 2);
                }
            }
            // 4. Explicit `aliases` (always linked, even when `no_auto_link` is set).
            for alias in entry.aliases {
                let trimmed = alias.trim();
                if !trimmed.is_empty() {
                    register(
                        trimmed,
                        PatternSource::Field { field: ALIASES_KEY, value: Some(trimmed.to_owned()) },
                        1,
                    );
                }
            }

            for (pattern, (written, is_written, source, _)) in own {
                let info = patterns.entry(pattern).or_default();
                info.entities.insert(entry.id.clone());
                if info.entities.len() == 1 {
                    info.source = Some(source);
                } else {
                    info.source = None;
                }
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
                let id = info.entities.into_iter().next().expect("one entity");
                let source = info.source.unwrap_or(PatternSource::Field { field: NAME_KEY, value: None });
                Target::Entity { id, source }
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

    /// Like [`Self::find`], with `link` and `no-link` overrides applied.
    pub fn find_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<Mention> {
        self.find_all_with(text, overrides).0
    }

    /// Both linked mentions and ambiguous names in a single Aho-Corasick pass.
    pub fn find_all_with(&self, text: &str, overrides: &[LinkOverride]) -> (Vec<Mention>, Vec<AmbiguousMention>) {
        let overrides = resolve(overrides);
        let mut claimed: Vec<Range<usize>> = overrides.iter().map(|o| o.range.clone()).collect();
        let Some(matcher) = &self.matcher else {
            let mut out: Vec<Mention> = overrides
                .into_iter()
                .filter_map(|o| self.override_to_mention(o))
                .collect();
            out.sort_by_key(|m| (m.range.start, m.range.end));
            return (out, Vec::new());
        };
        let projection = Projection::new(text);
        let projected = projection.text.as_ref();
        let mut linked_cand: Vec<(Range<usize>, Range<usize>, &Slug, &PatternSource)> = Vec::new();
        let mut ambig_cand: Vec<(Range<usize>, usize)> = Vec::new();
        for m in matcher.find_overlapping_iter(projected) {
            let Some(target) = self.targets.get(m.pattern().as_usize()) else { continue };
            if !at_word_boundaries(projected, m.start(), m.end()) {
                continue;
            }
            let vis = m.range();
            let range = projection.source(vis.clone());
            if overlaps_any(&range, &claimed) {
                continue;
            }
            match target {
                Target::Entity { id, source } => linked_cand.push((range, vis, id, source)),
                Target::Ambiguous(name) if !self.ambiguous.is_empty() => ambig_cand.push((range, *name)),
                Target::Ambiguous(_) => {}
            }
        }
        linked_cand.sort_by(|a, b| a.0.start.cmp(&b.0.start).then(b.0.end.cmp(&a.0.end)));
        let mut auto_linked: Vec<Mention> = Vec::new();
        let mut auto_spans: Vec<Range<usize>> = Vec::new();
        for (range, vis, slug, source) in linked_cand {
            if auto_spans.last().is_none_or(|last| range.start >= last.end) {
                auto_spans.push(range.clone());
                emit_mentions(&projection, range, vis, slug, source, &mut auto_linked);
            }
        }
        let ambiguous = if ambig_cand.is_empty() {
            Vec::new()
        } else {
            claimed.extend(auto_spans);
            claimed.sort_by_key(|r| r.start);
            ambig_cand.retain(|(range, _)| !overlaps_any(range, &claimed));
            ambig_cand.sort_by(|a, b| a.0.start.cmp(&b.0.start).then(b.0.end.cmp(&a.0.end)));
            let mut out: Vec<AmbiguousMention> = Vec::new();
            for (range, name) in ambig_cand {
                if out.last().is_none_or(|last| range.start >= last.range.end) {
                    out.push(AmbiguousMention { range, name });
                }
            }
            out
        };
        auto_linked.extend(overrides.into_iter().filter_map(|o| self.override_to_mention(o)));
        auto_linked.sort_by_key(|m| (m.range.start, m.range.end));
        (auto_linked, ambiguous)
    }

    /// Like [`Self::find_ambiguous`], with overrides applied: an override
    /// (`link` or `no-link`) settles any ambiguous name it overlaps.
    pub fn find_ambiguous_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<AmbiguousMention> {
        if self.ambiguous.is_empty() {
            return Vec::new();
        }
        self.find_all_with(text, overrides).1
    }

    /// Whether the linker was built with this entity: a `link` override to
    /// an entity it doesn't know is broken.
    pub fn has_entity(&self, id: &Slug) -> bool {
        self.entities.contains(id)
    }

    /// Names shared by more than one entity, sorted by name.
    pub fn ambiguous(&self) -> &[Ambiguous] {
        &self.ambiguous
    }

    /// Whether the linker has no names at all.
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    fn override_to_mention(&self, o: LinkOverride) -> Option<Mention> {
        let entity = o.target.filter(|t| self.entities.contains(t))?;
        Some(Mention {
            range: o.range,
            entity,
            field: o.field,
            field_value: o.field_value,
            manual: true,
        })
    }
}

fn emit_mentions(
    projection: &Projection<'_>,
    range: Range<usize>,
    vis: Range<usize>,
    slug: &Slug,
    source: &PatternSource,
    out: &mut Vec<Mention>,
) {
    match source {
        PatternSource::Composed { first_len, last_offset } => {
            let first_vis = vis.start..vis.start.saturating_add(*first_len).min(vis.end);
            let last_vis = vis.start.saturating_add(*last_offset).min(vis.end)..vis.end;
            let first_range = projection.source(first_vis);
            let last_range = projection.source(last_vis);
            if !first_range.is_empty() && !last_range.is_empty() && first_range.end <= last_range.start {
                out.push(Mention {
                    range: first_range,
                    entity: slug.clone(),
                    field: Some(FIRST_NAME_KEY.to_owned()),
                    field_value: None,
                    manual: false,
                });
                out.push(Mention {
                    range: last_range,
                    entity: slug.clone(),
                    field: Some(LAST_NAME_KEY.to_owned()),
                    field_value: None,
                    manual: false,
                });
            } else {
                out.push(Mention {
                    range,
                    entity: slug.clone(),
                    field: Some(NAME_KEY.to_owned()),
                    field_value: None,
                    manual: false,
                });
            }
        }
        PatternSource::Field { field, value } => {
            out.push(Mention {
                range,
                entity: slug.clone(),
                field: Some((*field).to_owned()),
                field_value: value.clone(),
                manual: false,
            });
        }
    }
}

/// `name` with its first character uppercased, if that character is lowercase.
pub fn capitalize_first(name: &str) -> Option<String> {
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
    let ix = sorted.partition_point(|r| r.end <= range.start);
    sorted.get(ix).is_some_and(|r| r.start < range.end)
}
