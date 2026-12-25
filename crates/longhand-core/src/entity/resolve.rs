//! Resolving time-spanned Codex entry fields at any point in the story
//! (scene, event, date, or tick) and detecting anachronistic name mentions.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use serde_json::Value;

use super::changes::{
    ChangeAnchor, FIRST_NAME_KEY, FieldChange, LAST_NAME_KEY, NAME_KEY, compose_name, entity_composed_name,
    entity_first_name, entity_last_name, is_name_field,
};
use super::{ALIASES_KEY, EntityMeta};
use crate::story::Event;
use crate::story::time::TimeRef;
use crate::story::timeline::Timeline;
use crate::{Project, Slug};

/// A point in the story at which to evaluate an entity's time-spanned fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoryPoint {
    /// A manuscript scene (uses story time if dated, else reading order).
    Scene(Slug),
    /// A story event (uses story time if dated, else first depicting scene).
    Event(Slug),
    /// A specific story-time tick.
    Tick(i64),
    /// A written date string with optional calendar ID.
    Date { at: String, calendar: Option<Slug> },
}

/// The resolved state of one field on an entity at a [`StoryPoint`].
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedFieldValue {
    /// Effective value at this point (`None` if unset or cleared).
    pub value: Option<Value>,
    /// Base value before any timed changes.
    pub base: Option<Value>,
    /// Index into `EntityMeta::changes` if a timed change produced `value`.
    pub change_index: Option<usize>,
    /// Whether the effective value differs from `base`.
    pub changed: bool,
}

/// An entity's complete resolved state at a [`StoryPoint`].
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedEntity {
    /// Effective display name at this point.
    pub display_name: String,
    /// Whether `display_name` differs from base `meta.name`.
    pub name_changed: bool,
    /// The change index that altered the display name (`name`, `first_name`, or
    /// `last_name`), if any.
    pub name_change_index: Option<usize>,
    /// Resolved values for every field set on `meta` or touched by `changes`.
    pub fields: BTreeMap<String, ResolvedFieldValue>,
    /// Indices into `meta.changes` whose `from` anchor could not be placed on
    /// the active axis for this [`StoryPoint`].
    pub unplaced_changes: Vec<usize>,
}

impl ResolvedEntity {
    pub fn field_value(&self, key: &str) -> Option<&Value> {
        self.fields.get(key).and_then(|f| f.value.as_ref())
    }

    pub fn aliases(&self) -> Vec<String> {
        match self.field_value(ALIASES_KEY) {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
            Some(Value::String(s)) => {
                let s = s.trim();
                if s.is_empty() { Vec::new() } else { vec![s.to_owned()] }
            }
            Some(Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_)) | None => Vec::new(),
        }
    }

    /// Fields whose effective value differs from the base value, as `(key, value)`.
    pub fn changed_fields(&self) -> Vec<(&str, &ResolvedFieldValue)> {
        self.fields.iter().filter(|(_, v)| v.changed).map(|(k, v)| (k.as_str(), v)).collect()
    }
}

/// A name used in a scene that belongs to a different point in the entity's
/// timeline (either not yet in effect or already superseded).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameAnachronism {
    pub entity: Slug,
    pub matched: String,
    pub range: Range<usize>,
    pub expected_name: String,
    pub reason: String,
}

/// Which axis is used to compare positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// Story-time tick (seconds from project epoch).
    Story(i64),
    /// 0-based reading-order index of a placed scene.
    Reading(usize),
    /// Could not place the target point on either axis.
    Unplaced,
}

/// Resolve an entity's fields at `point`.
pub fn resolve_entity_at(project: &Project, meta: &EntityMeta, point: &StoryPoint) -> ResolvedEntity {
    let reading = project.reading_order();
    let timeline = project.timeline();
    resolve_entity_at_with(project, &timeline, &reading, meta, point)
}

/// Resolve an entity's fields at `point` using a precomputed `timeline` and
/// `reading` order.
pub fn resolve_entity_at_with(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    meta: &EntityMeta,
    point: &StoryPoint,
) -> ResolvedEntity {
    let target = target_axis(project, timeline, reading, point);
    let mut field_keys: BTreeSet<String> = meta.extra.keys().cloned().collect();
    if !meta.aliases.is_empty() {
        field_keys.insert(ALIASES_KEY.to_owned());
    }
    for change in &meta.changes {
        field_keys.insert(change.field.clone());
    }

    let mut unplaced_changes = Vec::new();
    // For each field, track the winning active change: (from_pos, has_until, change_index).
    let mut winners: BTreeMap<&str, (i64, bool, usize)> = BTreeMap::new();

    for (idx, change) in meta.changes.iter().enumerate() {
        let from_pos = anchor_position(project, timeline, reading, &change.from, target);
        let Some(from_pos) = from_pos else {
            if !matches!(target, Axis::Unplaced) {
                unplaced_changes.push(idx);
            }
            continue;
        };
        let target_pos = match target {
            Axis::Story(t) => t,
            Axis::Reading(r) => i64::try_from(r).unwrap_or(i64::MAX),
            Axis::Unplaced => continue,
        };
        if from_pos > target_pos {
            continue;
        }
        if let Some(until) = &change.until
            && let Some(until_pos) = anchor_position(project, timeline, reading, until, target)
            && target_pos >= until_pos
        {
            continue;
        }
        let candidate = (from_pos, change.until.is_some(), idx);
        let replace = match winners.get(change.field.as_str()) {
            None => true,
            Some(&(best_from, best_bounded, best_idx)) => {
                from_pos > best_from
                    || (from_pos == best_from
                        && ((change.until.is_some() && !best_bounded)
                            || (change.until.is_some() == best_bounded && idx >= best_idx)))
            }
        };
        if replace {
            winners.insert(change.field.as_str(), candidate);
        }
    }

    let mut fields = BTreeMap::new();
    for key in field_keys {
        let base = base_field(meta, &key);
        let (value, change_index) = match winners.get(key.as_str()) {
            Some(&(_, _, idx)) => {
                let raw = meta.changes.get(idx).map(|c| &c.value);
                let val = raw.and_then(|v| (!is_null_or_blank(v)).then(|| v.clone()));
                (val, Some(idx))
            }
            None => (base.clone(), None),
        };
        let changed = value != base;
        fields.insert(key, ResolvedFieldValue { value, base, change_index, changed });
    }

    let (display_name, name_changed, name_change_index) = resolve_display_name(meta, &fields);
    ResolvedEntity { display_name, name_changed, name_change_index, fields, unplaced_changes }
}

/// Names that are valid for `meta` at `resolved`.
pub fn active_names_at(meta: &EntityMeta, resolved: &ResolvedEntity) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut push = |s: &str| {
        let s = s.trim();
        if !s.is_empty() {
            out.insert(s.to_owned());
        }
    };
    push(&resolved.display_name);
    for alias in resolved.aliases() {
        push(&alias);
    }
    let first = resolved.field_value(FIRST_NAME_KEY).and_then(Value::as_str).or_else(|| {
        if resolved.fields.contains_key(FIRST_NAME_KEY) { None } else { entity_first_name(meta) }
    });
    let last = resolved.field_value(LAST_NAME_KEY).and_then(Value::as_str).or_else(|| {
        if resolved.fields.contains_key(LAST_NAME_KEY) { None } else { entity_last_name(meta) }
    });
    if let Some(f) = first { push(f); }
    if let Some(l) = last { push(l); }
    if let Some(composed) = compose_name(first, last) { push(&composed); }
    out
}

/// Detect mentions in `scene_id` whose matched name belongs to a different
/// time span on that entity (too early or already superseded).
pub fn scene_anachronisms(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    scene_id: &Slug,
) -> Vec<NameAnachronism> {
    if !project.entities().any(|(_, e)| e.meta().changes.iter().any(|c| is_name_field(&c.field))) {
        return Vec::new();
    }
    let Some(scene) = project.scene(scene_id) else { return Vec::new() };
    let prose = scene.prose();
    let overrides = project.annotations(scene_id).link_overrides();
    let mentions = project.linker().find_with(prose, &overrides);
    if mentions.is_empty() {
        return Vec::new();
    }
    let point = StoryPoint::Scene(scene_id.clone());
    let mut cache: BTreeMap<Slug, ResolvedEntity> = BTreeMap::new();
    let mut out = Vec::new();

    for group in crate::mentions::consolidated_groups(&mentions, prose) {
        let (Some(first), Some(last)) = (mentions.get(group.start), mentions.get(group.end.saturating_sub(1))) else {
            continue;
        };
        let entity_id = &first.entity;
        let range = first.range.start..last.range.end;
        let Some(entity) = project.entity(entity_id) else { continue };
        let meta = entity.meta();
        if !meta.changes.iter().any(|c| is_name_field(&c.field)) {
            continue;
        }
        let resolved = cache
            .entry(entity_id.clone())
            .or_insert_with(|| resolve_entity_at_with(project, timeline, reading, meta, &point));
        let Some(matched) = prose.get(range.clone()) else { continue };
        let active = active_names_at(meta, resolved);
        if matches_any(&active, matched) {
            continue;
        }
        if let Some(reason) = explain_anachronism(project, meta, resolved, matched) {
            out.push(NameAnachronism {
                entity: entity_id.clone(),
                matched: matched.to_owned(),
                range,
                expected_name: resolved.display_name.clone(),
                reason,
            });
        }
    }
    out
}

fn explain_anachronism(
    project: &Project,
    meta: &EntityMeta,
    resolved: &ResolvedEntity,
    matched: &str,
) -> Option<String> {
    // Case 1: The matched text comes from a timed change that is NOT active here (e.g. too early or expired).
    for (idx, change) in meta.changes.iter().enumerate() {
        if resolved.unplaced_changes.contains(&idx) || !is_name_field(&change.field) {
            continue;
        }
        let is_active = resolved.fields.get(&change.field).and_then(|f| f.change_index) == Some(idx);
        if is_active {
            continue;
        }
        if change_produces_name(meta, change, matched) {
            let anchor = change.from.display(project);
            return Some(format!(
                "“{matched}” takes effect at {anchor} (called “{}” here).",
                resolved.display_name
            ));
        }
    }
    // Case 2: The matched text is the base name/alias, which has been superseded by an active change.
    if let Some(idx) = resolved.name_change_index
        && let Some(change) = meta.changes.get(idx)
    {
        let anchor = change.from.display(project);
        return Some(format!(
            "“{matched}” changed to “{}” at {anchor}.",
            resolved.display_name
        ));
    }
    if let Some(alias_field) = resolved.fields.get(ALIASES_KEY)
        && alias_field.changed
        && let Some(idx) = alias_field.change_index
        && let Some(change) = meta.changes.get(idx)
    {
        let anchor = change.from.display(project);
        return Some(format!(
            "“{matched}” is no longer an active alias after {anchor} (called “{}” here).",
            resolved.display_name
        ));
    }
    None
}

fn change_produces_name(meta: &EntityMeta, change: &FieldChange, matched: &str) -> bool {
    let mut candidates = BTreeSet::new();
    match change.field.as_str() {
        NAME_KEY => {
            if let Some(s) = change.value.as_str() {
                candidates.insert(s.trim().to_owned());
            }
        }
        ALIASES_KEY => match &change.value {
            Value::Array(items) => {
                for item in items {
                    if let Some(s) = item.as_str() {
                        candidates.insert(s.trim().to_owned());
                    }
                }
            }
            Value::String(s) => {
                candidates.insert(s.trim().to_owned());
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => {}
        },
        FIRST_NAME_KEY => {
            let first = change.value.as_str();
            if let Some(f) = first.map(str::trim).filter(|s| !s.is_empty()) { candidates.insert(f.to_owned()); }
            if let Some(composed) = compose_name(first, entity_last_name(meta)) { candidates.insert(composed); }
            for other in &meta.changes {
                if other.field == LAST_NAME_KEY
                    && let Some(composed) = compose_name(first, other.value.as_str())
                {
                    candidates.insert(composed);
                }
            }
        }
        LAST_NAME_KEY => {
            let last = change.value.as_str();
            if let Some(l) = last.map(str::trim).filter(|s| !s.is_empty()) { candidates.insert(l.to_owned()); }
            if let Some(composed) = compose_name(entity_first_name(meta), last) { candidates.insert(composed); }
            for other in &meta.changes {
                if other.field == FIRST_NAME_KEY
                    && let Some(composed) = compose_name(other.value.as_str(), last)
                {
                    candidates.insert(composed);
                }
            }
        }
        _ => {}
    }
    matches_any(&candidates, matched)
}

fn matches_any(set: &BTreeSet<String>, matched: &str) -> bool {
    if set.contains(matched) {
        return true;
    }
    // Lowercase-initial aliases match capitalized at the start of a sentence.
    let mut chars = matched.chars();
    if let Some(first) = chars.next()
        && first.is_uppercase()
    {
        let lowered: String = first.to_lowercase().chain(chars).collect();
        if set.contains(&lowered) {
            return true;
        }
    }
    false
}

fn resolve_display_name(
    meta: &EntityMeta,
    fields: &BTreeMap<String, ResolvedFieldValue>,
) -> (String, bool, Option<usize>) {
    if let Some(name_field) = fields.get(NAME_KEY)
        && let Some(s) = name_field.value.as_ref().and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
    {
        return (s.to_owned(), s != meta.name.trim(), name_field.change_index);
    }

    let first_field = fields.get(FIRST_NAME_KEY);
    let last_field = fields.get(LAST_NAME_KEY);
    let part_changed =
        first_field.is_some_and(|f| f.changed) || last_field.is_some_and(|f| f.changed);
    if part_changed {
        let first = first_field.and_then(|f| f.value.as_ref()).and_then(Value::as_str);
        let last = last_field.and_then(|f| f.value.as_ref()).and_then(Value::as_str);
        let base_composed = entity_composed_name(meta);
        // Always reflect timed first/last name changes unless the base name was
        // completely unrelated to base first/last AND non-empty.
        let use_composed = base_composed.as_deref().is_none_or(|b| b == meta.name.trim()) || meta.name.trim().is_empty();
        if use_composed && let Some(composed) = compose_name(first, last) {
            let idx = last_field
                .filter(|f| f.changed)
                .and_then(|f| f.change_index)
                .or_else(|| first_field.filter(|f| f.changed).and_then(|f| f.change_index));
            return (composed.clone(), composed != meta.name.trim(), idx);
        }
    }

    (meta.name.clone(), false, None)
}

fn base_field(meta: &EntityMeta, key: &str) -> Option<Value> {
    if key == NAME_KEY {
        let trimmed = meta.name.trim();
        return (!trimmed.is_empty()).then(|| Value::String(trimmed.to_owned()));
    }
    meta.field(key)
}

fn is_null_or_blank(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

fn target_axis(project: &Project, timeline: &Timeline, reading: &[Slug], point: &StoryPoint) -> Axis {
    match point {
        StoryPoint::Tick(t) => Axis::Story(*t),
        StoryPoint::Date { at, calendar } => project
            .calendars()
            .span(at, calendar.as_ref())
            .map_or(Axis::Unplaced, |span| Axis::Story(span.start)),
        StoryPoint::Event(event) => {
            if let Some(span) = timeline.span(&TimeRef::Event(event.clone())) {
                return Axis::Story(span.start);
            }
            event_reading_pos(project, reading, event).map_or(Axis::Unplaced, Axis::Reading)
        }
        StoryPoint::Scene(scene) => {
            if let Some(span) = timeline.span(&TimeRef::Scene(scene.clone())) {
                return Axis::Story(span.start);
            }
            reading_pos(reading, scene).map_or(Axis::Unplaced, Axis::Reading)
        }
    }
}

fn anchor_position(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    anchor: &ChangeAnchor,
    axis: Axis,
) -> Option<i64> {
    match axis {
        Axis::Story(_) => match anchor {
            ChangeAnchor::Date { at, calendar } => project.calendars().span(at, calendar.as_ref()).ok().map(|s| s.start),
            ChangeAnchor::Event { event } => timeline.span(&TimeRef::Event(event.clone())).map(|s| s.start),
            ChangeAnchor::Scene { scene } => timeline.span(&TimeRef::Scene(scene.clone())).map(|s| s.start),
        },
        Axis::Reading(_) => match anchor {
            ChangeAnchor::Date { .. } => None,
            ChangeAnchor::Scene { scene } => reading_pos(reading, scene).and_then(|i| i64::try_from(i).ok()),
            ChangeAnchor::Event { event } => event_reading_pos(project, reading, event).and_then(|i| i64::try_from(i).ok()),
        },
        Axis::Unplaced => None,
    }
}

fn reading_pos(reading: &[Slug], scene: &Slug) -> Option<usize> {
    reading.iter().position(|s| s == scene)
}

fn event_reading_pos(project: &Project, reading: &[Slug], event: &Slug) -> Option<usize> {
    let ev = project.record::<Event>(event)?;
    ev.depicted_in.iter().filter_map(|s| reading_pos(reading, s)).min()
}
