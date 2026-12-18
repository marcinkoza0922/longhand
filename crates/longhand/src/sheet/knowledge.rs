//! Bidirectional `Facts` and `Knowledge` field controls on Codex entity sheets.
//!
//! Neither field duplicates data into the entity's Markdown frontmatter: both
//! project directly from `codex/facts/*.toml` (and `codex/facts/groups/*.toml`),
//! resolving against the sheet's active **View as of…** story point.

use std::collections::{BTreeMap, HashSet};

use gpui_kit::*;
use longhand_core::entity::{FieldKind, StoryPoint};
use longhand_core::story::fact_groups::GroupKnowledgeSummary;
use longhand_core::story::knowledge::state_at_point;
use longhand_core::story::records::{Anchor, Fact, KnowledgeState};
use longhand_core::story::{EntityFactView, TargetMode, ValidityStatus, view_for_entity};
use longhand_core::{Project, Slug};

use super::EntitySheet;

mod render;

/// A fact linked to an entity via `Fact.subjects`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectFact {
    pub id: Slug,
    pub statement: String,
    pub group_name: Option<String>,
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

/// A Fact Group with its rolled-up completeness status for this entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeGroup {
    pub group_id: Slug,
    pub name: String,
    pub summary: GroupKnowledgeSummary,
    pub entries: Vec<KnowledgeEntry>,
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
    pub knowledge_groups: Vec<KnowledgeGroup>,
    pub ungrouped_knowledge: Vec<KnowledgeEntry>,
}

impl SheetKnowledge {
    pub fn build(project: &Project, entity: &Slug, point: Option<&StoryPoint>) -> Self {
        let timeline = project.timeline();
        let reading = project.reading_order();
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
        for f in project.facts_about_entity(entity) {
            if let Some(view) = view_for_entity(project, &timeline, &reading, f, entity, point) {
                let claimed = claimed_categories.contains(&view.category);
                let visible_at_point = point.is_none() || view.validity == ValidityStatus::Active;
                if visible_at_point {
                    structured_sections.entry(view.category.clone()).or_default().push(view);
                }
                if !claimed && visible_at_point {
                    subject_facts.push(SubjectFact {
                        id: f.id.clone(),
                        statement: f.statement.clone(),
                        group_name: f.group.as_ref().and_then(|g| project.fact_group(g)).map(|g| g.name.clone()),
                        truth: f.truth,
                    });
                }
            } else {
                let status = longhand_core::story::validity_at_point(
                    project,
                    &timeline,
                    &reading,
                    f.valid.as_ref(),
                    point,
                );
                if point.is_none() || status == ValidityStatus::Active {
                    subject_facts.push(SubjectFact {
                        id: f.id.clone(),
                        statement: f.statement.clone(),
                        group_name: f.group.as_ref().and_then(|g| project.fact_group(g)).map(|g| g.name.clone()),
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
        for pred in project.predicates().all() {
            predicates_by_category.entry(pred.category.clone()).or_default().push(QuickPredicate {
                id: pred.id.clone(),
                label: pred.label.clone(),
                target_mode: pred.target_mode,
                target_types: pred.target_types.clone(),
            });
        }

        let mut target_entities: Vec<TargetEntityChoice> = project
            .entities()
            .map(|(id, e)| {
                let meta = e.meta();
                let type_name = project
                    .entity_type(&meta.kind)
                    .map_or_else(|| meta.kind.to_string(), |t| t.name.clone());
                let mut ancestors = Vec::new();
                let mut cur = meta.kind.clone();
                while let Some(parent) = project.entity_type(&cur).and_then(|t| t.parent.clone()) {
                    if ancestors.contains(&parent) {
                        break;
                    }
                    ancestors.push(parent.clone());
                    cur = parent;
                }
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

        let make_entry = |fact: &Fact| -> KnowledgeEntry {
            let (state, change) = state_at_point(project, &timeline, &reading, fact, who, point);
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

        let mut knowledge_groups = Vec::new();
        for group in project.fact_groups().values() {
            let members = project.facts_in_group(Some(&group.id));
            if members.is_empty() {
                continue;
            }
            let involves_who = members.iter().any(|f| f.states.iter().any(|s| s.who == who));
            if !involves_who {
                continue;
            }
            let entries: Vec<KnowledgeEntry> = members.iter().map(|f| make_entry(f)).collect();
            let summary = GroupKnowledgeSummary::from_states(entries.iter().map(|e| e.state));
            knowledge_groups.push(KnowledgeGroup {
                group_id: group.id.clone(),
                name: group.name.clone(),
                summary,
                entries,
            });
        }

        let ungrouped_knowledge: Vec<KnowledgeEntry> = project
            .facts_in_group(None)
            .into_iter()
            .filter(|f| f.states.iter().any(|s| s.who == who))
            .map(make_entry)
            .collect();

        Self {
            structured_sections,
            predicates_by_category,
            target_entities,
            subject_facts,
            knowledge_groups,
            ungrouped_knowledge,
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
