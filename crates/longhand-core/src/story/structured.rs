//! Structured facts: Subject–Predicate–Object representation, optional
//! temporal validity spans, viewpoint projection, and default self-awareness
//! filtering.

use serde::{Deserialize, Serialize};

use super::predicates::{PredicateCatalog, SelfAwareness};
use super::records::{Anchor, Event, Fact};
use super::time::TimeRef;
use super::timeline::Timeline;
use crate::entity::StoryPoint;
use crate::{Project, Slug};

/// The target of a structured fact: either another Codex entry or plain text
/// (e.g. `"Burgers"` for `Mara likes Burgers`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactObject {
    Entity(Slug),
    Text(String),
}

impl FactObject {
    pub fn entity(&self) -> Option<&Slug> {
        match self {
            Self::Entity(id) => Some(id),
            Self::Text(_) => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Entity(_) => None,
            Self::Text(text) => Some(text),
        }
    }

    pub fn display(&self, name_of: &impl Fn(&Slug) -> String) -> String {
        match self {
            Self::Entity(id) => name_of(id),
            Self::Text(text) => text.clone(),
        }
    }
}

/// Optional structured form of a [`Fact`]: `subject` – `predicate` – `object`,
/// with an optional qualifier (e.g. `"father"`, `"older sister"`, `"secretly"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactStructure {
    pub predicate: Slug,
    pub subject: Slug,
    pub object: FactObject,
    /// Optional nuance/role qualifier (e.g. `"father"`, `"older sister"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<String>,
    /// Optional amount/quantity (e.g. `"50 gold"` or `"3 arrows"` for inventories).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<String>,
    /// When `false` (default), `Fact::statement` is kept in sync automatically
    /// from live entity names; when `true`, the writer's custom phrasing stays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub custom_statement: bool,
}

impl FactStructure {
    pub fn new(predicate: Slug, subject: Slug, object: FactObject) -> Self {
        Self { predicate, subject, object, qualifier: None, quantity: None, custom_statement: false }
    }

    /// Whether `entity` is either the subject or the entity object.
    pub fn involves(&self, entity: &Slug) -> bool {
        &self.subject == entity || self.object.entity() == Some(entity)
    }
}

/// One end of a [`FactSpan`]: when a fact becomes true or stops being true.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpanAnchor {
    Start,
    Scene(Slug),
    Event(Slug),
    Date {
        at: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        calendar: Option<Slug>,
    },
}

impl From<Anchor> for SpanAnchor {
    fn from(anchor: Anchor) -> Self {
        match anchor {
            Anchor::Start => Self::Start,
            Anchor::Scene(id) => Self::Scene(id),
            Anchor::Event(id) => Self::Event(id),
            Anchor::Date { at, calendar } => Self::Date { at, calendar },
        }
    }
}

impl From<SpanAnchor> for Anchor {
    fn from(anchor: SpanAnchor) -> Self {
        match anchor {
            SpanAnchor::Start => Self::Start,
            SpanAnchor::Scene(id) => Self::Scene(id),
            SpanAnchor::Event(id) => Self::Event(id),
            SpanAnchor::Date { at, calendar } => Self::Date { at, calendar },
        }
    }
}

/// Optional story-time span during which a fact holds true.
///
/// A fact that changes over time is modeled as two separate facts with
/// complementary spans (e.g. `until = Event("the-fire")` on the old fact and
/// `from = Event("the-fire")` on the new one) so characters' knowledge of each
/// remains distinct.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactSpan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<SpanAnchor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<SpanAnchor>,
}

impl FactSpan {
    pub fn is_empty(&self) -> bool {
        self.from.is_none() && self.until.is_none()
    }
}

/// Whether a fact is active at a given [`StoryPoint`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValidityStatus {
    /// Holds at the viewed point (or ongoing with no end).
    Active,
    /// Ended at or before the viewed point.
    Past,
    /// Has not started yet at the viewed point.
    Future,
}

/// Which side of a structured fact an entity sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FactViewSide {
    Subject,
    Object,
}

/// One structured fact projected from a specific Codex entry's viewpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityFactView {
    pub fact_id: Slug,
    pub predicate_id: Slug,
    pub category: String,
    pub side: FactViewSide,
    pub relation_label: String,
    pub target: FactObject,
    pub target_display: String,
    pub qualifier: Option<String>,
    pub quantity: Option<String>,
    pub statement: String,
    pub truth: bool,
    pub validity: ValidityStatus,
    pub span_label: Option<String>,
    /// `true` when this entity has explicit `[[state]]` tracking on the fact
    /// (e.g. a secret relationship they don't know about yet).
    pub tracked_for_entity: bool,
}

/// Render a third-person canonical statement from `structure` and live names.
pub fn render_third_person(
    structure: &FactStructure,
    catalog: &PredicateCatalog,
    name_of: impl Fn(&Slug) -> String,
) -> String {
    let subject = name_of(&structure.subject);
    let object = structure.object.display(&name_of);
    let base = match catalog.get(&structure.predicate) {
        Some(pred) => pred.third_person.replace("{subject}", &subject).replace("{object}", &object),
        None => {
            let verb = structure.predicate.as_str().replace('-', " ");
            format!("{subject} {verb} {object}")
        }
    };
    let qualifier = structure.qualifier.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let quantity = structure.quantity.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let mut out = match (quantity, qualifier) {
        (Some(qty), Some(q)) => format!("{base} ({qty}, {q})"),
        (Some(qty), None) => format!("{base} ({qty})"),
        (None, Some(q)) => format!("{base} ({q})"),
        (None, None) => base,
    };
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

/// Keep `fact.subjects` and (unless `custom_statement` is set) `fact.statement`
/// synchronized with `fact.structure`.
pub fn sync_fact_structure(fact: &mut Fact, catalog: &PredicateCatalog, name_of: impl Fn(&Slug) -> String) {
    let Some(structure) = &fact.structure else { return };
    if !fact.subjects.contains(&structure.subject) {
        fact.subjects.push(structure.subject.clone());
    }
    if let FactObject::Entity(obj) = &structure.object
        && !fact.subjects.contains(obj)
    {
        fact.subjects.push(obj.clone());
    }
    if !structure.custom_statement {
        fact.statement = render_third_person(structure, catalog, name_of);
    }
}

/// Whether `entity` is assumed to know `fact` by default, so `fact` should be
/// filtered out of `entity`'s Knowledge list and Knowledge picker unless
/// explicitly tracked via `[[state]]`.
pub fn is_self_known_for(fact: &Fact, entity: &Slug, catalog: &PredicateCatalog) -> bool {
    let Some(structure) = &fact.structure else { return false };
    if fact.states.iter().any(|s| s.who == entity.as_str()) {
        return false;
    }
    let awareness = catalog.get(&structure.predicate).map_or(SelfAwareness::SubjectOnly, |p| p.self_awareness);
    match awareness {
        SelfAwareness::Both => structure.involves(entity),
        SelfAwareness::SubjectOnly => &structure.subject == entity,
        SelfAwareness::Neither => false,
    }
}

/// Project `fact` from `entity`'s viewpoint at `point`, if `fact` is structured
/// and involves `entity`.
pub fn view_for_entity(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    fact: &Fact,
    entity: &Slug,
    point: Option<&StoryPoint>,
) -> Option<EntityFactView> {
    let structure = fact.structure.as_ref()?;
    let side = if &structure.subject == entity {
        FactViewSide::Subject
    } else if structure.object.entity() == Some(entity) {
        FactViewSide::Object
    } else {
        return None;
    };
    let catalog = project.predicates();
    let pred = catalog.get(&structure.predicate);
    let category = pred.map_or_else(|| super::predicates::CAT_RELATIONSHIPS.to_owned(), |p| p.category.clone());
    let relation_label = match (side, pred) {
        (FactViewSide::Subject, Some(p)) => p.label.clone(),
        (FactViewSide::Object, Some(p)) => p.object_label().to_owned(),
        (_, None) => crate::entity::humanize(structure.predicate.as_str()),
    };
    let target = match side {
        FactViewSide::Subject => structure.object.clone(),
        FactViewSide::Object => FactObject::Entity(structure.subject.clone()),
    };
    let name_of = |id: &Slug| project.entity(id).map_or_else(|| id.to_string(), |e| e.meta().name.clone());
    let target_display = target.display(&name_of);
    let validity = validity_at_point(project, timeline, reading, fact.valid.as_ref(), point);
    let span_label = format_span_label(project, fact.valid.as_ref());
    let tracked_for_entity = fact.states.iter().any(|s| s.who == entity.as_str());
    Some(EntityFactView {
        fact_id: fact.id.clone(),
        predicate_id: structure.predicate.clone(),
        category,
        side,
        relation_label,
        target,
        target_display,
        qualifier: structure.qualifier.clone().filter(|q| !q.trim().is_empty()),
        quantity: structure.quantity.clone().filter(|q| !q.trim().is_empty()),
        statement: fact.statement.clone(),
        truth: fact.truth,
        validity,
        span_label,
        tracked_for_entity,
    })
}

/// Evaluate whether a fact with optional [`FactSpan`] is active, past, or future
/// at `point` (or latest when `point` is `None`).
pub fn validity_at_point(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    valid: Option<&FactSpan>,
    point: Option<&StoryPoint>,
) -> ValidityStatus {
    let Some(span) = valid.filter(|s| !s.is_empty()) else {
        return ValidityStatus::Active;
    };
    let Some(point) = point else {
        // Without a preview point ("latest / all time"), a fact with an end
        // anchor is marked Past so active vs. former facts are visually clear.
        return if span.until.is_some() { ValidityStatus::Past } else { ValidityStatus::Active };
    };
    if let Some(target_tick) = point_tick(project, timeline, point) {
        if let Some(from) = &span.from
            && let Some(from_tick) = anchor_tick(project, timeline, from)
            && target_tick < from_tick
        {
            return ValidityStatus::Future;
        }
        if let Some(until) = &span.until
            && let Some(until_tick) = anchor_tick(project, timeline, until)
            && target_tick >= until_tick
        {
            return ValidityStatus::Past;
        }
        return ValidityStatus::Active;
    }
    // For an undated document or event, compare in reading order.
    let Some(target_pos) = point_reading_pos(project, reading, point) else {
        return ValidityStatus::Active;
    };
    if let Some(from) = &span.from
        && let Some(from_pos) = anchor_reading_pos(project, reading, from)
        && target_pos < from_pos
    {
        return ValidityStatus::Future;
    }
    if let Some(until) = &span.until
        && let Some(until_pos) = anchor_reading_pos(project, reading, until)
        && target_pos >= until_pos
    {
        return ValidityStatus::Past;
    }
    ValidityStatus::Active
}

/// Human-readable label for a [`FactSpan`] (e.g. `"until The Fire"`, `"Ch. 2 – Ch. 8"`).
pub fn format_span_label(project: &Project, valid: Option<&FactSpan>) -> Option<String> {
    let span = valid.filter(|s| !s.is_empty())?;
    let from = span.from.as_ref().filter(|a| !matches!(a, SpanAnchor::Start)).map(|a| format_anchor(project, a));
    let until = span.until.as_ref().map(|a| format_anchor(project, a));
    match (from, until) {
        (Some(f), Some(u)) => Some(format!("{f} – {u}")),
        (Some(f), None) => Some(format!("from {f}")),
        (None, Some(u)) => Some(format!("until {u}")),
        (None, None) => None,
    }
}

pub fn format_anchor(project: &Project, anchor: &SpanAnchor) -> String {
    match anchor {
        SpanAnchor::Start => "start".into(),
        SpanAnchor::Scene(id) => project.document(id).map_or_else(|| id.to_string(), |s| s.meta().title.clone()),
        SpanAnchor::Event(id) => project.record::<Event>(id).map_or_else(|| id.to_string(), |e| e.title.clone()),
        SpanAnchor::Date { at, calendar } => project
            .calendars()
            .span(at, calendar.as_ref())
            .map_or_else(|_| at.clone(), |span| project.calendars().format(&span, calendar.as_ref())),
    }
}

fn point_tick(project: &Project, timeline: &Timeline, point: &StoryPoint) -> Option<i64> {
    match point {
        StoryPoint::Tick(t) => Some(*t),
        StoryPoint::Date { at, calendar } => project.calendars().span(at, calendar.as_ref()).ok().map(|s| s.start),
        StoryPoint::Event(ev) => timeline.span(&TimeRef::Event(ev.clone())).map(|s| s.start),
        StoryPoint::Scene(sc) => timeline.span(&TimeRef::Scene(sc.clone())).map(|s| s.start),
    }
}

fn anchor_tick(project: &Project, timeline: &Timeline, anchor: &SpanAnchor) -> Option<i64> {
    match anchor {
        SpanAnchor::Start => Some(i64::MIN),
        SpanAnchor::Date { at, calendar } => project.calendars().span(at, calendar.as_ref()).ok().map(|s| s.start),
        SpanAnchor::Event(ev) => timeline.span(&TimeRef::Event(ev.clone())).map(|s| s.start),
        SpanAnchor::Scene(sc) => timeline.span(&TimeRef::Scene(sc.clone())).map(|s| s.start),
    }
}

fn point_reading_pos(project: &Project, reading: &[Slug], point: &StoryPoint) -> Option<usize> {
    match point {
        StoryPoint::Scene(sc) => reading.iter().position(|s| s == sc).map(|p| p + 1),
        StoryPoint::Event(ev) => project
            .record::<Event>(ev)
            .and_then(|e| e.depicted_in.iter().filter_map(|s| reading.iter().position(|r| r == s)).min())
            .map(|p| p + 1),
        StoryPoint::Tick(_) | StoryPoint::Date { .. } => None,
    }
}

fn anchor_reading_pos(project: &Project, reading: &[Slug], anchor: &SpanAnchor) -> Option<usize> {
    match anchor {
        SpanAnchor::Start => Some(0),
        SpanAnchor::Scene(sc) => reading.iter().position(|s| s == sc).map(|p| p + 1),
        SpanAnchor::Event(ev) => project
            .record::<Event>(ev)
            .and_then(|e| e.depicted_in.iter().filter_map(|s| reading.iter().position(|r| r == s)).min())
            .map(|p| p + 1),
        SpanAnchor::Date { .. } => None,
    }
}
