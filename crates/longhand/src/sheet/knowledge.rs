//! Bidirectional `Facts` and `Knowledge` field controls on Codex entity sheets.
//!
//! Neither field duplicates data into the entity's Markdown frontmatter: both
//! project directly from `codex/facts/*.toml`, resolving against the sheet's
//! active **View as of…** story point.

use std::collections::{BTreeMap, HashSet};

use gpui_kit::*;
use longhand_core::entity::{FieldKind, StoryPoint};
use longhand_core::story::knowledge::state_at_point;
use longhand_core::story::records::{Anchor, Fact, KnowledgeState};
use longhand_core::story::timeline::Timeline;
use longhand_core::story::{EntityFactView, SpanAnchor, TargetMode, ValidityStatus, view_for_entity};
use longhand_core::{Project, Slug};

use super::EntitySheet;

mod render;

/// A fact linked to an entity via `Fact.subjects`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectFact {
    pub id: Slug,
    pub statement: String,
    pub truth: bool,
}

/// One character's resolved knowledge of one atomic fact at the sheet's active
/// story point (or latest).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeEntry {
    pub fact_id: Slug,
    pub statement: String,
    pub truth: bool,
    pub state: KnowledgeState,
    pub anchor_label: String,
    pub belief: Option<String>,
    pub source: Option<String>,
    pub note: Option<String>,
}

/// Compact predicate metadata for inline quick-add controls on Codex sheets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickPredicate {
    pub id: Slug,
    pub label: String,
    pub target_mode: TargetMode,
    pub target_types: Vec<Slug>,
}

/// Compact Codex entry summary for inline target pickers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetEntityChoice {
    pub id: Slug,
    pub name: String,
    pub kind: Slug,
    pub ancestors: Vec<Slug>,
    pub type_name: String,
}

/// Precomputed knowledge-base snapshot for one Codex entity sheet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SheetKnowledge {
    pub structured_sections: BTreeMap<String, Vec<EntityFactView>>,
    pub predicates_by_category: BTreeMap<String, Vec<QuickPredicate>>,
    pub target_entities: Vec<TargetEntityChoice>,
    pub subject_facts: Vec<SubjectFact>,
    pub knowledge: Vec<KnowledgeEntry>,
    /// Canonical fields/changes on this entry that are already promoted into
    /// tracked facts: `(field_key, change_from)` → `(fact_id, tracked_count)`.
    pub tracked_fields: BTreeMap<(String, Option<SpanAnchor>), (Slug, usize)>,
}

impl SheetKnowledge {
    pub fn build(project: &Project, entity: &Slug, point: Option<&StoryPoint>) -> Self {
        let timeline = project.timeline();
        let reading = project.reading_order();
        Self::build_with(project, entity, point, &timeline, &reading)
    }

    pub fn build_with(
        project: &Project,
        entity: &Slug,
        point: Option<&StoryPoint>,
        timeline: &Timeline,
        reading: &[Slug],
    ) -> Self {
        let who = entity.as_str();

        // Categories that have their own dedicated `FieldKind::Facts` section on this sheet.
        let claimed_categories: HashSet<String> = project
            .entity(entity)
            .and_then(|e| project.resolved_entity_type(&e.meta().kind))
            .map(|ty| {
                ty.fields
                    .into_iter()
                    .filter(|f| f.kind == FieldKind::Facts)
                    .filter_map(|f| f.category)
                    .collect()
            })
            .unwrap_or_default();

        let mut structured_sections: BTreeMap<String, Vec<EntityFactView>> = BTreeMap::new();
        let mut subject_facts = Vec::new();
        let mut tracked_fields: BTreeMap<(String, Option<SpanAnchor>), (Slug, usize)> = BTreeMap::new();
        for f in project.facts_about_entity(entity) {
            if let Some(src) = &f.field
                && &src.entity == entity
            {
                tracked_fields.insert((src.key.clone(), src.change_from.clone()), (f.id.clone(), f.states.len()));
                // Field-backed facts already show inline on their field control; omit from Other facts.
                continue;
            }
            if let Some(view) = view_for_entity(project, timeline, reading, f, entity, point) {
                let claimed = claimed_categories.contains(&view.category);
                let visible_at_point = point.is_none() || view.validity == ValidityStatus::Active;
                if visible_at_point {
                    structured_sections.entry(view.category.clone()).or_default().push(view);
                }
                if !claimed && visible_at_point {
                    subject_facts.push(SubjectFact {
                        id: f.id.clone(),
                        statement: f.statement.clone(),
                        truth: f.truth,
                    });
                }
            } else {
                let status = longhand_core::story::validity_at_point(
                    project,
                    timeline,
                    reading,
                    f.valid.as_ref(),
                    point,
                );
                if point.is_none() || status == ValidityStatus::Active {
                    subject_facts.push(SubjectFact {
                        id: f.id.clone(),
                        statement: f.statement.clone(),
                        truth: f.truth,
                    });
                }
            }
        }
        for list in structured_sections.values_mut() {
            list.sort_by(|a, b| {
                let rank = |v: ValidityStatus| match v {
                    ValidityStatus::Active => 0,
                    ValidityStatus::Past => 1,
                    ValidityStatus::Future => 2,
                };
                rank(a.validity)
                    .cmp(&rank(b.validity))
                    .then_with(|| a.relation_label.to_lowercase().cmp(&b.relation_label.to_lowercase()))
                    .then_with(|| a.target_display.to_lowercase().cmp(&b.target_display.to_lowercase()))
            });
        }

        let mut predicates_by_category: BTreeMap<String, Vec<QuickPredicate>> = BTreeMap::new();
        let mut target_entities: Vec<TargetEntityChoice> = Vec::new();
        if !claimed_categories.is_empty() {
            for pred in project.predicates().all() {
                predicates_by_category.entry(pred.category.clone()).or_default().push(QuickPredicate {
                    id: pred.id.clone(),
                    label: pred.label.clone(),
                    target_mode: pred.target_mode,
                    target_types: pred.target_types.clone(),
                });
            }

            let mut type_info: std::collections::HashMap<&Slug, (String, Vec<Slug>)> = std::collections::HashMap::new();
            for (kind, ty) in project.entity_types() {
                let ancestors = project.entity_type_ancestors(kind);
                type_info.insert(kind, (ty.name.clone(), ancestors));
            }
            target_entities = project
                .entities()
                .map(|(id, e)| {
                    let meta = e.meta();
                    let (type_name, ancestors) = type_info
                        .get(&meta.kind)
                        .cloned()
                        .unwrap_or_else(|| (meta.kind.to_string(), Vec::new()));
                    TargetEntityChoice {
                        id: id.clone(),
                        name: meta.name.clone(),
                        kind: meta.kind.clone(),
                        ancestors,
                        type_name,
                    }
                })
                .collect();
            target_entities.sort_by_key(|e| e.name.to_lowercase());
        }

        let make_entry = |fact: &Fact| -> KnowledgeEntry {
            let (state, change) = state_at_point(project, timeline, reading, fact, who, point);
            let anchor_label = change.and_then(|c| c.anchor()).map_or_else(String::new, |anchor| match anchor {
                Anchor::Start => "from start".into(),
                Anchor::Scene(id) => project.scene(&id).map_or_else(|| id.to_string(), |s| s.meta().title.clone()),
                Anchor::Event(id) => {
                    project.record::<longhand_core::story::Event>(&id).map_or_else(|| id.to_string(), |e| e.title.clone())
                }
                Anchor::Date { at, calendar } => project
                    .calendars()
                    .span(&at, calendar.as_ref())
                    .map_or(at, |span| project.calendars().format(&span, calendar.as_ref())),
            });
            KnowledgeEntry {
                fact_id: fact.id.clone(),
                statement: fact.statement.clone(),
                truth: fact.truth,
                state,
                anchor_label,
                belief: change.and_then(|c| c.belief.clone()),
                source: change.and_then(|c| c.source.clone()),
                note: change.and_then(|c| c.note.clone()),
            }
        };

        let knowledge: Vec<KnowledgeEntry> = project
            .facts_known_by(who)
            .into_iter()
            .map(make_entry)
            .collect();

        Self {
            structured_sections,
            predicates_by_category,
            target_entities,
            subject_facts,
            knowledge,
            tracked_fields,
        }
    }
}

impl EntitySheet {
    pub fn set_knowledge(&mut self, knowledge: SheetKnowledge, cx: &mut Context<Self>) {
        if self.knowledge != knowledge {
            self.knowledge = knowledge;
            cx.notify();
        }
    }
}
