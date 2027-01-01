//! Reviewing manuscript occurrences after editing a Codex entry.
//!
//! When the writer finishes editing an entry (or renames it in the binder /
//! accepts a suggestion), [`Review::capture`] compares the pre-edit snapshot
//! against the updated entry, finds every linked auto-mention and manual
//! field link affected across the manuscript, and freezes the passages until
//! [`Review::plan`] validates and hands selected edits to Replace all.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::{LinkEntity, LinkOverride, Linker, Mention, capitalize_first, mentions_adjacent};
use crate::draft::projection::Projection;
use crate::entity::{
    ALIASES_KEY, EntityMeta, FIRST_NAME_KEY, LAST_NAME_KEY, LinkNameParts, NAME_KEY, StoryPoint, link_name_parts,
    resolve_entity_at_with,
};
use crate::search::{self, Field, Replacement, Snippet};
use crate::{Error, Project, Result, Slug};

pub mod diff;
#[cfg(test)]
mod tests;

pub use diff::{FieldDiff, diff_entry, format_field_value};

/// A pre-edit snapshot of one Codex entry and the linker that was active then.
#[derive(Clone, Debug)]
pub struct EntrySnapshot {
    pub meta: EntityMeta,
    pub linker: Linker,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Book {
    Single,
    Manuscript(Slug),
    Unplaced,
}

impl Book {
    fn of(project: &Project, id: &Slug) -> Self {
        if project.structure.section_of(id).is_none() {
            Self::Unplaced
        } else if let Some(book) = project.document_manuscript(id) {
            Self::Manuscript(book.id.clone())
        } else if project.manuscripts().next().is_some() {
            Self::Unplaced
        } else {
            Self::Single
        }
    }
}

pub struct Scene {
    pub id: Slug,
    pub book: Book,
    /// Indices into [`Review::hits`].
    pub hits: Range<usize>,
    prose: String,
    overrides: Vec<LinkOverride>,
}

/// One affected passage in a document's prose.
pub struct Occurrence {
    /// Index into [`Review::diffs`].
    pub diff: usize,
    /// Short field label shown beside the passage (e.g. `"First name"`, `"Born"`, `"Name"`).
    pub field_label: String,
    /// Context snippet around the matched prose.
    pub context: Snippet,
    /// Suggested replacement text, if deterministic (`None` for cleared/removed
    /// fields or idiomatic phrasing the writer can fill in or skip).
    pub proposed: Option<String>,
    /// Whether this passage came from a manual `link` annotation.
    pub manual: bool,
    /// Byte range in the document's prose, including formatting markers.
    range: Range<usize>,
}

impl Occurrence {
    /// Case-matched replacement for an arbitrary target spelling.
    pub fn replacement(&self, to: &str) -> String {
        search::matching_case(&self.context.matched, to)
    }

    pub fn range(&self) -> &Range<usize> {
        &self.range
    }
}

pub struct Review {
    pub id: Slug,
    pub entry_name: String,
    pub old_meta: EntityMeta,
    pub new_meta: EntityMeta,
    /// Every altered field on the entry that may affect prose.
    pub diffs: Vec<FieldDiff>,
    /// Current name + unique aliases on the updated entry (for quick replacement
    /// choices on removed aliases).
    pub current_spellings: Vec<String>,
    pub scenes: Vec<Scene>,
    pub hits: Vec<Occurrence>,
    entry: String,
    codex_names: BTreeMap<Slug, (String, LinkNameParts)>,
}

fn codex_snapshot(project: &Project) -> BTreeMap<Slug, (String, LinkNameParts)> {
    project
        .entities()
        .map(|(id, entity)| {
            let no_auto = project.entity_type(&entity.meta().kind).is_some_and(|ty| ty.no_auto_link);
            let name = if no_auto { String::new() } else { entity.meta().name.clone() };
            (id.clone(), (name, link_name_parts(entity.meta())))
        })
        .collect()
}

fn current_spellings(meta: &EntityMeta) -> Vec<String> {
    let mut out = Vec::new();
    let mut push = |raw: &str| {
        let s = raw.trim();
        if !s.is_empty() && !out.iter().any(|x| x == s) {
            out.push(s.to_owned());
        }
    };
    push(&meta.name);
    if let Some(f) = crate::entity::entity_first_name(meta) {
        push(f);
    }
    if let Some(l) = crate::entity::entity_last_name(meta) {
        push(l);
    }
    for alias in &meta.aliases {
        push(alias);
    }
    out
}

impl Review {
    /// Capture every linked occurrence in the manuscript affected by edits
    /// from `before` to the entity's current state in `project`.
    pub fn capture(
        project: &Project,
        id: &Slug,
        before: &EntrySnapshot,
        alias_renames: &BTreeMap<String, String>,
    ) -> Option<Self> {
        let entity = project.entity(id)?;
        Self::capture_inner(project, id, before, entity.meta().clone(), entity.to_text(), alias_renames)
    }

    /// Capture every linked occurrence in the manuscript affected by unsaved
    /// draft edits (`new_meta`) relative to `before`, while recording the
    /// current on-disk entry text for stale-check validation.
    pub fn capture_draft(
        project: &Project,
        id: &Slug,
        before: &EntrySnapshot,
        new_meta: EntityMeta,
        alias_renames: &BTreeMap<String, String>,
    ) -> Option<Self> {
        let entity = project.entity(id)?;
        Self::capture_inner(project, id, before, new_meta, entity.to_text(), alias_renames)
    }

    fn capture_inner(
        project: &Project,
        id: &Slug,
        before: &EntrySnapshot,
        new_meta: EntityMeta,
        entry: String,
        alias_renames: &BTreeMap<String, String>,
    ) -> Option<Self> {
        let diffs = diff_entry(project, &before.meta, &new_meta, alias_renames);
        let codex_names = codex_snapshot(project);
        let spellings = current_spellings(&new_meta);
        if diffs.is_empty() {
            return Some(Self {
                id: id.clone(),
                entry_name: new_meta.name.clone(),
                old_meta: before.meta.clone(),
                new_meta,
                diffs,
                current_spellings: spellings,
                scenes: Vec::new(),
                hits: Vec::new(),
                entry,
                codex_names,
            });
        }

        // Another entry may have acquired an old spelling since Edit started:
        // require the same auto-link against today's other entries too.
        let old_no_auto = project.entity_type(&before.meta.kind).is_some_and(|ty| ty.no_auto_link);
        let old_name = if old_no_auto { String::new() } else { before.meta.name.clone() };
        let old_parts = link_name_parts(&before.meta);
        let checked = Linker::from_entities(codex_names.iter().map(|(key, (name, parts))| {
            let (name, parts) = if key == id { (&old_name, &old_parts) } else { (name, parts) };
            LinkEntity {
                id: key,
                name: name.as_str(),
                first_names: &parts.first_names,
                last_names: &parts.last_names,
                aliases: &parts.aliases,
                extra_names: &parts.extra_names,
            }
        }));

        let has_timed = !before.meta.changes.is_empty() || !new_meta.changes.is_empty();
        let timeline = has_timed.then(|| project.timeline());
        let reading = has_timed.then(|| project.reading_order());

        let mut scenes = Vec::new();
        let mut hits = Vec::new();
        let mut seen = BTreeSet::new();
        for document_id in project.structure.documents().chain(project.unplaced_documents()) {
            let Some(file) = project.document(document_id) else { continue };
            if !seen.insert(document_id) {
                continue;
            }
            let start = hits.len();
            let prose = file.prose();
            let overrides = project.annotations(document_id).link_overrides();
            let original = before.linker.find_with(prose, &overrides);
            if !original.iter().any(|m| &m.entity == id) {
                continue;
            }
            let valid = checked.find_with(prose, &overrides);
            let projection = Projection::new(prose);

            // Compare both snapshots at this document's story point. A timed
            // override can leave the effective name unchanged after a base edit.
            let resolved = match (&timeline, &reading) {
                (Some(tl), Some(rd)) => {
                    let pt = StoryPoint::Scene(document_id.clone());
                    let old_r = resolve_entity_at_with(project, tl, rd, &before.meta, &pt);
                    let new_r = resolve_entity_at_with(project, tl, rd, &new_meta, &pt);
                    Some((old_r, new_r))
                }
                _ => None,
            };

            let name_diff_only = diffs.iter().position(|d| d.field == NAME_KEY).filter(|_| {
                !diffs.iter().any(|d| matches!(d.field.as_str(), FIRST_NAME_KEY | LAST_NAME_KEY))
            });
            let entity_mentions: Vec<Mention> = original.into_iter().filter(|m| &m.entity == id).collect();
            let mut document_hits: Vec<(Mention, Occurrence)> = Vec::new();
            let mut idx = 0;
            while idx < entity_mentions.len() {
                let Some(mention) = entity_mentions.get(idx) else { break };
                let is_valid = |m: &Mention| {
                    if m.manual {
                        return true;
                    }
                    let ix = valid.partition_point(|v| v.range.start < m.range.start);
                    valid.get(ix).is_some_and(|v| &v.entity == id && v.range == m.range)
                };
                // If only top-level `name` changed (custom display name edit),
                // match a consolidated `first_name` + `last_name` pair spelling `old.name`.
                if let Some(name_diff_ix) = name_diff_only
                    && mention.field.as_deref() == Some(FIRST_NAME_KEY)
                    && let Some(next) = entity_mentions.get(idx + 1)
                    && next.field.as_deref() == Some(LAST_NAME_KEY)
                    && mentions_adjacent(mention, next, prose)
                    && is_valid(mention)
                    && is_valid(next)
                {
                    let full_range = mention.range.start..next.range.end;
                    let vis = projection.visible(full_range.start)..projection.visible(full_range.end);
                    if let Some(found) = projection.text.get(vis.clone())
                        && let Some(diff) = diffs.get(name_diff_ix)
                        && spelling_matches(&diff.old_display, found)
                    {
                        let timed_unchanged = resolved.as_ref().is_some_and(|(old_r, new_r)| {
                            old_r.display_name == new_r.display_name
                        });
                        if !timed_unchanged {
                            let proposed = diff.propose_replacement(project, found);
                            let context = search::snippet(&projection.text, &vis);
                            let mut combined = mention.clone();
                            combined.range = full_range.clone();
                            combined.field = Some(NAME_KEY.to_owned());
                            document_hits.push((
                                combined,
                                Occurrence {
                                    diff: name_diff_ix,
                                    field_label: diff.label.clone(),
                                    context,
                                    proposed,
                                    manual: mention.manual || next.manual,
                                    range: full_range,
                                },
                            ));
                        }
                        idx += 2;
                        continue;
                    }
                }

                idx += 1;
                if !is_valid(mention) {
                    continue;
                }
                let visible = projection.visible(mention.range.start)..projection.visible(mention.range.end);
                let Some(found) = projection.text.get(visible.clone()) else { continue };
                let Some(diff_ix) = match_diff(&diffs, mention, found) else { continue };
                let Some(diff) = diffs.get(diff_ix) else { continue };
                if let Some((old_r, new_r)) = &resolved
                    && diff.field != ALIASES_KEY
                    && old_r.field_value(&diff.field) == new_r.field_value(&diff.field)
                {
                    continue;
                }
                let proposed = diff.propose_replacement(project, found);
                let context = search::snippet(&projection.text, &visible);
                document_hits.push((
                    mention.clone(),
                    Occurrence {
                        diff: diff_ix,
                        field_label: diff.label.clone(),
                        context,
                        proposed,
                        manual: mention.manual,
                        range: mention.range.clone(),
                    },
                ));
            }

            // Merge adjacent `first_name` + `last_name` hits when both parts
            // changed in the same full name (e.g. "Mara Calder" → "Marina Kader").
            let merged = merge_adjacent_name_hits(prose, &projection, document_hits);
            hits.extend(merged);

            if hits.len() > start {
                scenes.push(Scene {
                    id: document_id.clone(),
                    book: Book::of(project, document_id),
                    hits: start..hits.len(),
                    prose: prose.to_owned(),
                    overrides,
                });
            }
        }

        Some(Self {
            id: id.clone(),
            entry_name: new_meta.name.clone(),
            old_meta: before.meta.clone(),
            new_meta,
            diffs,
            current_spellings: spellings,
            scenes,
            hits,
            entry,
            codex_names,
        })
    }

    /// Recheck the entry, Codex names and each selected document's prose,
    /// book and link overrides before returning any replacements.
    /// See `docs/spec/codex.md#codex-026`.
    ///
    /// `choices` maps each selected occurrence index to its replacement text.
    pub fn plan(&self, project: &Project, choices: &BTreeMap<usize, String>) -> Result<Vec<(Slug, Vec<Replacement>)>> {
        if !project.entity_path(&self.id).is_some_and(|p| p.is_file())
            || project.entity(&self.id).is_none_or(|e| e.to_text() != self.entry)
            || codex_snapshot(project) != self.codex_names
        {
            return Err(Error::Invalid("The Codex changed. Review the changes again.".into()));
        }
        project.check_entity_on_disk(&self.id)?;
        let invalid = || Error::Invalid("The selection changed. Review the occurrences again.".into());
        let mut batch = Vec::new();
        let mut count = 0;
        for captured in &self.scenes {
            let mut selected = choices.range(captured.hits.clone()).peekable();
            if selected.peek().is_none() {
                continue;
            }
            let id = &captured.id;
            if project.document(id).is_none_or(|doc| doc.prose() != captured.prose)
                || Book::of(project, id) != captured.book
                || project.annotations(id).link_overrides() != captured.overrides
            {
                return Err(Error::Invalid(format!(
                    "The scene “{id}” or its links changed. Review its occurrences again."
                )));
            }
            project.check_review_target(id)?;
            let markers = crate::draft::markers(&captured.prose);
            let mut edits = Vec::new();
            for (&i, replacement) in selected {
                let hit = self.hits.get(i).ok_or_else(invalid)?;
                if replacement.is_empty() || replacement == &hit.context.matched {
                    return Err(invalid());
                }
                let range = hit.range.clone();
                let found = captured.prose.get(range.clone()).ok_or_else(invalid)?.to_owned();
                let with = diff::keep_runs(&captured.prose, &range, &markers, replacement.clone());
                edits.push(Replacement { field: Field::Prose, range, found, with });
            }
            count += edits.len();
            batch.push((captured.id.clone(), edits));
        }
        if count != choices.len() {
            return Err(invalid());
        }
        Ok(batch)
    }
}

/// Find which [`FieldDiff`] applies to `mention`.
fn match_diff(diffs: &[FieldDiff], mention: &Mention, found: &str) -> Option<usize> {
    if let Some(field) = mention.field.as_deref() {
        return diffs.iter().position(|d| {
            if d.field != field {
                return false;
            }
            if field == ALIASES_KEY {
                let Some(old_alias) = d.old_alias.as_deref() else { return false };
                mention.field_value.as_deref().is_some_and(|v| v == old_alias)
                    || spelling_matches(old_alias, found)
            } else {
                true
            }
        });
    }
    // General manual link (`field: None`): match only if the linked text
    // explicitly spells an altered name or alias (e.g. "Cal", not "the captain").
    diffs.iter().position(|d| match d.field.as_str() {
        NAME_KEY | FIRST_NAME_KEY | LAST_NAME_KEY => spelling_matches(&d.old_display, found),
        ALIASES_KEY => d.old_alias.as_deref().is_some_and(|a| spelling_matches(a, found)),
        _ => false,
    })
}

fn spelling_matches(expected: &str, found: &str) -> bool {
    expected == found
        || capitalize_first(expected).as_deref() == Some(found)
        || expected.to_uppercase() == found
}

fn merge_adjacent_name_hits(
    prose: &str,
    projection: &Projection<'_>,
    mut items: Vec<(Mention, Occurrence)>,
) -> Vec<Occurrence> {
    let mut out = Vec::with_capacity(items.len());
    let mut iter = items.drain(..).peekable();
    while let Some((first_m, first_occ)) = iter.next() {
        let can_merge = first_m.field.as_deref() == Some(FIRST_NAME_KEY)
            && first_occ.proposed.is_some()
            && iter.peek().is_some_and(|(next_m, next_occ)| {
                next_m.field.as_deref() == Some(LAST_NAME_KEY)
                    && next_occ.proposed.is_some()
                    && mentions_adjacent(&first_m, next_m, prose)
            });
        if can_merge && let Some((second_m, second_occ)) = iter.next() {
            let full_range = first_occ.range.start..second_occ.range.end;
            let vis = projection.visible(full_range.start)..projection.visible(full_range.end);
            let between_vis = projection.visible(first_m.range.end)..projection.visible(second_m.range.start);
            let sep = projection.text.get(between_vis).unwrap_or(" ");
            let combined = format!(
                "{}{sep}{}",
                first_occ.proposed.as_deref().unwrap_or_default(),
                second_occ.proposed.as_deref().unwrap_or_default()
            );
            let context = search::snippet(&projection.text, &vis);
            out.push(Occurrence {
                diff: first_occ.diff,
                field_label: "Name".to_owned(),
                context,
                proposed: Some(combined),
                manual: first_occ.manual || second_occ.manual,
                range: full_range,
            });
        } else {
            out.push(first_occ);
        }
    }
    out
}
