//! Live story-point resolution of a Location's or Polity's geographic and
//! political context (breadcrumbs, sovereignty, borders, rulers, capitals).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::frames::Coordinates;
use crate::entity::{StoryPoint, resolve_entity_at_with};
use crate::story::records::Fact;
use crate::story::structured::{FactObject, ValidityStatus, validity_at_point};
use crate::story::timeline::Timeline;
use crate::{Project, Slug};

/// Resolve an entity's `(display_name, field_values)` at `point` (`None` = base fields).
pub(crate) fn resolve_entity_opt(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    id: &Slug,
    point: Option<&StoryPoint>,
) -> Option<(String, BTreeMap<String, Value>)> {
    let meta = project.entity(id)?.meta();
    match point {
        Some(pt) => {
            let resolved = resolve_entity_at_with(project, timeline, reading, meta, pt);
            let mut fields = BTreeMap::new();
            for (k, fv) in resolved.fields {
                if let Some(v) = fv.value {
                    fields.insert(k, v);
                }
            }
            Some((resolved.display_name, fields))
        }
        None => Some((meta.name.clone(), meta.extra.clone())),
    }
}

/// Resolved geographic & political context for a Location at a [`StoryPoint`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationContext {
    pub id: Slug,
    pub name: String,
    pub kind: Option<String>,
    pub climate: Option<String>,
    pub sovereignty: Option<String>,
    pub coordinates: Option<Coordinates>,
    /// Geographic containment chain from immediate parent outward (`located-in`,
    /// falling back to legacy `within` frontmatter ref).
    pub located_in_chain: Vec<(Slug, String)>,
    /// Political jurisdiction chain from immediate polity outward (`part-of-polity`).
    pub polity_chain: Vec<(Slug, String)>,
    /// Direct rulers/controllers (`ruled-by`).
    pub ruled_by: Vec<(Slug, String, Option<String>)>,
    /// Active borders (`borders`, symmetric).
    pub borders: Vec<(Slug, String, Option<String>)>,
}

impl LocationContext {
    /// Human-readable breadcrumb combining geographic and political containment,
    /// e.g. `"Calder Coast › Kingdom of Calder (sovereign)"`.
    pub fn breadcrumb(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        for (_, name) in &self.located_in_chain {
            if !parts.contains(name) {
                parts.push(name.clone());
            }
        }
        for (_, name) in &self.polity_chain {
            if !parts.contains(name) {
                parts.push(name.clone());
            }
        }
        if parts.is_empty() {
            return self.sovereignty.as_ref().map(|s| crate::entity::humanize(s));
        }
        let joined = parts.join(" › ");
        match &self.sovereignty {
            Some(sov) if !sov.is_empty() => Some(format!("{joined} ({})", crate::entity::humanize(sov))),
            _ => Some(joined),
        }
    }
}

/// Resolved political context for a Polity at a [`StoryPoint`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolityContext {
    pub id: Slug,
    pub name: String,
    pub kind: Option<String>,
    pub sovereignty: Option<String>,
    pub government: Option<String>,
    pub currency: Option<String>,
    /// Parent polities (`part-of-polity` / `vassal-of`).
    pub parent_polities: Vec<(Slug, String)>,
    /// Capital location(s) (`capital-of`).
    pub capitals: Vec<(Slug, String)>,
    /// Direct rulers/leaders (`ruled-by` / `leads`).
    pub ruled_by: Vec<(Slug, String, Option<String>)>,
    /// Direct territory locations / sub-polities (`part-of-polity` inverse).
    pub territories: Vec<(Slug, String)>,
    /// Active borders (`borders`, symmetric).
    pub borders: Vec<(Slug, String, Option<String>)>,
}

/// Resolve geographic & political context for `location_id` at `point` (`None` = latest).
pub fn location_context_at(project: &Project, location_id: &Slug, point: Option<&StoryPoint>) -> Option<LocationContext> {
    let timeline = project.timeline();
    let reading = project.reading_order();
    location_context_with(project, &timeline, &reading, location_id, point)
}

pub fn location_context_with(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    location_id: &Slug,
    point: Option<&StoryPoint>,
) -> Option<LocationContext> {
    let (name, fields) = resolve_entity_opt(project, timeline, reading, location_id, point)?;
    let str_field = |k: &str| {
        fields
            .get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let coordinates = fields.get("coordinates").and_then(Coordinates::from_json);
    let located_in_chain = walk_parent_chain(project, timeline, reading, location_id, point, true);
    let polity_chain = walk_parent_chain(project, timeline, reading, location_id, point, false);
    let ruled_by = active_targets(project, timeline, reading, location_id, "ruled-by", false, point);
    let borders = active_targets(project, timeline, reading, location_id, "borders", true, point);
    Some(LocationContext {
        id: location_id.clone(),
        name,
        kind: str_field("kind"),
        climate: str_field("climate"),
        sovereignty: str_field("sovereignty"),
        coordinates,
        located_in_chain,
        polity_chain,
        ruled_by,
        borders,
    })
}

/// Resolve political context for `polity_id` at `point` (`None` = latest).
pub fn polity_context_at(project: &Project, polity_id: &Slug, point: Option<&StoryPoint>) -> Option<PolityContext> {
    let timeline = project.timeline();
    let reading = project.reading_order();
    let (name, fields) = resolve_entity_opt(project, &timeline, &reading, polity_id, point)?;
    let str_field = |k: &str| {
        fields
            .get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let parent_polities = walk_parent_chain(project, &timeline, &reading, polity_id, point, false);
    let capitals = active_inverse_subjects(project, &timeline, &reading, polity_id, "capital-of", point);
    let ruled_by = active_targets(project, &timeline, &reading, polity_id, "ruled-by", false, point);
    let territories = active_inverse_subjects(project, &timeline, &reading, polity_id, "part-of-polity", point);
    let borders = active_targets(project, &timeline, &reading, polity_id, "borders", true, point);
    Some(PolityContext {
        id: polity_id.clone(),
        name,
        kind: str_field("kind"),
        sovereignty: str_field("sovereignty"),
        government: str_field("government"),
        currency: str_field("currency"),
        parent_polities,
        capitals,
        ruled_by,
        territories,
        borders,
    })
}

/// Walk `located-in` (geographic, with legacy `within` fallback) or `part-of-polity`
/// upward from `start`, breaking cycles safely.
pub(crate) fn walk_parent_chain(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    start: &Slug,
    point: Option<&StoryPoint>,
    geographic: bool,
) -> Vec<(Slug, String)> {
    let mut chain = Vec::new();
    let mut seen = BTreeSet::new();
    seen.insert(start.clone());
    let mut current = start.clone();
    for _ in 0..16 {
        let next = if geographic {
            first_active_entity_target(project, timeline, reading, &current, "located-in", point).or_else(|| {
                resolve_entity_opt(project, timeline, reading, &current, point)
                    .and_then(|(_, f)| f.get("within").and_then(Value::as_str).and_then(|s| Slug::new(s).ok()))
            })
        } else {
            first_active_entity_target(project, timeline, reading, &current, "part-of-polity", point)
                .or_else(|| first_active_entity_target(project, timeline, reading, &current, "vassal-of", point))
        };
        let Some(parent_id) = next else { break };
        if !seen.insert(parent_id.clone()) {
            break;
        }
        let name = entity_display_name(project, timeline, reading, &parent_id, point);
        chain.push((parent_id.clone(), name));
        current = parent_id;
    }
    chain
}

fn first_active_entity_target(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    subject: &Slug,
    predicate: &str,
    point: Option<&StoryPoint>,
) -> Option<Slug> {
    for fact in project.records::<Fact>().values() {
        if !fact.truth {
            continue;
        }
        let Some(st) = &fact.structure else { continue };
        if &st.subject != subject || st.predicate.as_str() != predicate {
            continue;
        }
        if validity_at_point(project, timeline, reading, fact.valid.as_ref(), point) != ValidityStatus::Active {
            continue;
        }
        if let FactObject::Entity(obj) = &st.object {
            return Some(obj.clone());
        }
    }
    None
}

fn active_targets(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    entity: &Slug,
    predicate: &str,
    symmetric: bool,
    point: Option<&StoryPoint>,
) -> Vec<(Slug, String, Option<String>)> {
    let mut out = Vec::new();
    for fact in project.records::<Fact>().values() {
        if !fact.truth {
            continue;
        }
        let Some(st) = &fact.structure else { continue };
        if st.predicate.as_str() != predicate {
            continue;
        }
        if validity_at_point(project, timeline, reading, fact.valid.as_ref(), point) != ValidityStatus::Active {
            continue;
        }
        let other = if &st.subject == entity {
            st.object.entity().cloned()
        } else if symmetric && st.object.entity() == Some(entity) {
            Some(st.subject.clone())
        } else {
            None
        };
        if let Some(other_id) = other {
            let name = entity_display_name(project, timeline, reading, &other_id, point);
            out.push((other_id, name, st.qualifier.clone()));
        }
    }
    out
}

fn active_inverse_subjects(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    object: &Slug,
    predicate: &str,
    point: Option<&StoryPoint>,
) -> Vec<(Slug, String)> {
    let mut out = Vec::new();
    for fact in project.records::<Fact>().values() {
        if !fact.truth {
            continue;
        }
        let Some(st) = &fact.structure else { continue };
        if st.predicate.as_str() != predicate || st.object.entity() != Some(object) {
            continue;
        }
        if validity_at_point(project, timeline, reading, fact.valid.as_ref(), point) != ValidityStatus::Active {
            continue;
        }
        let name = entity_display_name(project, timeline, reading, &st.subject, point);
        out.push((st.subject.clone(), name));
    }
    out
}

pub(crate) fn entity_display_name(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    id: &Slug,
    point: Option<&StoryPoint>,
) -> String {
    resolve_entity_opt(project, timeline, reading, id, point)
        .map(|(name, _)| name)
        .or_else(|| project.entity(id).map(|e| e.meta().name.clone()))
        .unwrap_or_else(|| id.to_string())
}

/// Extract optional [`Coordinates`] resolved at `point` for a Location entity.
pub(crate) fn entity_coordinates_at(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    id: &Slug,
    point: Option<&StoryPoint>,
) -> Option<Coordinates> {
    let (_, fields) = resolve_entity_opt(project, timeline, reading, id, point)?;
    fields.get("coordinates").and_then(|v| match v {
        Value::Null => None,
        other @ (Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_)) => {
            Coordinates::from_json(other)
        }
    })
}
