//! Project operations for facts: entity queries, unlinked/sole-subject checks,
//! and lazy promotion/synchronization of canonical Codex fields as facts.

use crate::entity::{EntityMeta, NAME_KEY};
use crate::story::field_facts::{
    FieldFactCandidate, FieldFactSource, change_anchor_to_span, display_field_value, field_value_for,
    is_canonical_field, referenced_entities, render_entity_field_statement,
};
use crate::story::records::Fact;
use crate::story::structured::{FactSpan, SpanAnchor};
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Facts whose `subjects`, `structure`, or linked `field` involve `entity`.
    pub fn facts_about_entity(&self, entity: &Slug) -> Vec<&Fact> {
        self.story
            .facts
            .values()
            .filter(|f| {
                f.subjects.contains(entity)
                    || f.structure.as_ref().is_some_and(|s| s.involves(entity))
                    || f.field.as_ref().is_some_and(|src| &src.entity == entity)
            })
            .collect()
    }

    /// Facts that have a knowledge history (`[[state]]`) for `who`.
    pub fn facts_known_by(&self, who: &str) -> Vec<&Fact> {
        self.story.facts.values().filter(|f| f.states.iter().any(|s| s.who == who)).collect()
    }

    /// The primary live Codex entry `fact` belongs to: its structured subject or
    /// field owner when live, otherwise the first live entry in `fact.subjects`.
    pub fn fact_primary_entity<'a>(&self, fact: &'a Fact) -> Option<&'a Slug> {
        fact.structure
            .as_ref()
            .map(|s| &s.subject)
            .filter(|id| self.entity(id).is_some())
            .or_else(|| fact.field.as_ref().map(|f| &f.entity).filter(|id| self.entity(id).is_some()))
            .or_else(|| fact.subjects.iter().find(|id| self.entity(id).is_some()))
    }

    /// Facts that have no live Codex entry in `subjects`, `structure`, or `field`.
    pub fn unlinked_facts(&self) -> Vec<&Fact> {
        self.story.facts.values().filter(|f| self.fact_primary_entity(f).is_none()).collect()
    }

    /// Facts whose *only* live Codex subject is `entity` (used when deleting an
    /// entry so the writer can decide whether to remove or unlink them).
    pub fn facts_solely_about_entity(&self, entity: &Slug) -> Vec<&Fact> {
        self.facts_about_entity(entity)
            .into_iter()
            .filter(|f| {
                let mut others = f.subjects.iter().filter(|id| *id != entity && self.entity(id).is_some());
                if others.next().is_some() {
                    return false;
                }
                if let Some(s) = &f.structure {
                    if &s.subject != entity && self.entity(&s.subject).is_some() {
                        return false;
                    }
                    if let Some(obj) = s.object.entity()
                        && obj != entity
                        && self.entity(obj).is_some()
                    {
                        return false;
                    }
                }
                if let Some(src) = &f.field
                    && &src.entity != entity
                    && self.entity(&src.entity).is_some()
                {
                    return false;
                }
                true
            })
            .collect()
    }

    /// Find an existing tracked [`Fact`] linked to `(entity, key, change_from)`.
    pub fn field_fact_for(&self, entity: &Slug, key: &str, change_from: Option<&SpanAnchor>) -> Option<&Fact> {
        self.story.facts.values().find(|f| f.field.as_ref().is_some_and(|src| src.matches(entity, key, change_from)))
    }

    /// Enumerate every populated canonical field value (and time-spanned change)
    /// on `entity` that can be promoted into a tracked fact.
    pub fn canonical_field_facts(&self, entity: &Slug) -> Vec<FieldFactCandidate> {
        let Some(file) = self.entity(entity) else { return Vec::new() };
        let meta = file.meta();
        let ty = self.resolved_entity_type(&meta.kind);
        let event_slug = Slug::new("event").expect("event slug");
        let is_event = self.entity_type_is_or_subtype_of(&meta.kind, &event_slug);
        let mut out = Vec::new();

        // 1. Entry's canonical name (or event occurrence for Event entries) and any timed changes.
        let name_label = if is_event { "Event" } else { "Name" };
        self.push_field_candidates(meta, ty.as_ref(), is_event, NAME_KEY, name_label, None, &mut out);

        // 2. Canonical fields defined on the entry's type.
        if let Some(ty) = &ty {
            for def in &ty.fields {
                if !is_canonical_field(def) {
                    continue;
                }
                let label = def.label();
                self.push_field_candidates(meta, Some(ty), is_event, &def.key, &label, Some(def), &mut out);
            }
        }
        out
    }

    /// Enumerate all canonical field fact candidates across every Codex entry.
    pub fn all_canonical_field_facts(&self) -> Vec<FieldFactCandidate> {
        let mut out = Vec::new();
        for id in self.entities.keys() {
            out.extend(self.canonical_field_facts(id));
        }
        out
    }

    #[expect(clippy::too_many_arguments, reason = "internal helper assembling base and timed field candidates")]
    fn push_field_candidates(
        &self,
        meta: &EntityMeta,
        ty: Option<&crate::entity::EntityType>,
        is_event: bool,
        key: &str,
        label: &str,
        def: Option<&crate::entity::FieldDef>,
        out: &mut Vec<FieldFactCandidate>,
    ) {
        if let Some((val, _)) = field_value_for(meta, ty, key, None)
            && let Some(display) = display_field_value(self, def, key, &val)
        {
            let statement = render_entity_field_statement(is_event, &meta.name, key, label, Some(&display));
            let fact_id = self.field_fact_for(&meta.id, key, None).map(|f| f.id.clone());
            out.push(FieldFactCandidate {
                entity: meta.id.clone(),
                entity_name: meta.name.clone(),
                key: key.to_owned(),
                label: label.to_owned(),
                change_from: None,
                value_display: display,
                statement,
                fact_id,
            });
        }
        for change in meta.changes.iter().filter(|c| c.field == key) {
            let from = change_anchor_to_span(&change.from);
            let display = display_field_value(self, def, key, &change.value);
            let statement = render_entity_field_statement(is_event, &meta.name, key, label, display.as_deref());
            let fact_id = self.field_fact_for(&meta.id, key, Some(&from)).map(|f| f.id.clone());
            out.push(FieldFactCandidate {
                entity: meta.id.clone(),
                entity_name: meta.name.clone(),
                key: key.to_owned(),
                label: label.to_owned(),
                change_from: Some(from),
                value_display: display.unwrap_or_else(|| "(cleared)".to_owned()),
                statement,
                fact_id,
            });
        }
    }

    /// Lazily promote a canonical Codex field value (or timed change) into a
    /// tracked [`Fact`], or return the existing linked fact's ID.
    pub fn find_or_create_field_fact(
        &mut self,
        entity: &Slug,
        key: &str,
        change_from: Option<SpanAnchor>,
    ) -> Result<Slug> {
        if let Some(existing) = self.field_fact_for(entity, key, change_from.as_ref()) {
            return Ok(existing.id.clone());
        }
        let file = self.entity(entity).ok_or_else(|| Error::Invalid(format!("no entity {entity}")))?;
        let meta = file.meta().clone();
        let ty = self.resolved_entity_type(&meta.kind);
        let def = ty.as_ref().and_then(|t| t.fields.iter().find(|f| f.key == key));
        if let Some(def) = def
            && !is_canonical_field(def)
        {
            return Err(Error::Invalid(format!("field “{key}” is author metadata, not a canonical fact")));
        }
        let event_slug = Slug::new("event").expect("event slug");
        let is_event = self.entity_type_is_or_subtype_of(&meta.kind, &event_slug);
        let label = if key == NAME_KEY {
            if is_event { "Event".to_owned() } else { "Name".to_owned() }
        } else {
            def.map(crate::entity::FieldDef::label).unwrap_or_else(|| key.to_owned())
        };
        let (value, until) = field_value_for(&meta, ty.as_ref(), key, change_from.as_ref())
            .ok_or_else(|| Error::Invalid(format!("{} has no value for field “{key}”", meta.name)))?;
        let display = display_field_value(self, def, key, &value);
        if change_from.is_none() && display.is_none() {
            return Err(Error::Invalid(format!("{} has no value for field “{key}”", meta.name)));
        }
        let statement = render_entity_field_statement(is_event, &meta.name, key, &label, display.as_deref());
        let id = self.create_record::<Fact>(&statement)?;
        let Some(mut fact) = self.record::<Fact>(&id).cloned() else {
            return Err(Error::Invalid(format!("created fact {id} disappeared")));
        };
        let mut subjects = vec![entity.clone()];
        for target in referenced_entities(def, &value) {
            if !subjects.contains(&target) {
                subjects.push(target);
            }
        }
        fact.subjects = subjects;
        fact.field = Some(FieldFactSource {
            entity: entity.clone(),
            key: key.to_owned(),
            change_from: change_from.clone(),
            custom_statement: false,
        });
        if let Some(from) = change_from {
            fact.valid = Some(FactSpan { from: Some(from), until });
        }
        self.save_record(fact)?;
        Ok(id)
    }

    /// Keep any field-backed [`Fact`] statements, subjects, and validity spans
    /// synchronized after `entity` is edited or renamed.
    pub(crate) fn sync_field_facts_for_entity(&mut self, entity: &Slug) -> Result<()> {
        let Some(file) = self.entity(entity) else { return Ok(()) };
        let meta = file.meta().clone();
        let ty = self.resolved_entity_type(&meta.kind);
        let event_slug = Slug::new("event").expect("event slug");
        let is_event = self.entity_type_is_or_subtype_of(&meta.kind, &event_slug);
        let affected: Vec<Fact> = self
            .story
            .facts
            .values()
            .filter(|f| f.field.as_ref().is_some_and(|src| &src.entity == entity))
            .cloned()
            .collect();
        for mut fact in affected {
            let Some(src) = fact.field.clone() else { continue };
            let def = ty.as_ref().and_then(|t| t.fields.iter().find(|f| f.key == src.key));
            let label = if src.key == NAME_KEY {
                if is_event { "Event".to_owned() } else { "Name".to_owned() }
            } else {
                def.map(crate::entity::FieldDef::label).unwrap_or_else(|| src.key.clone())
            };
            let Some((value, until)) = field_value_for(&meta, ty.as_ref(), &src.key, src.change_from.as_ref()) else {
                continue;
            };
            let mut changed = false;
            if !src.custom_statement {
                let display = display_field_value(self, def, &src.key, &value);
                let next = render_entity_field_statement(is_event, &meta.name, &src.key, &label, display.as_deref());
                if fact.statement != next {
                    fact.statement = next;
                    changed = true;
                }
            }
            if !fact.subjects.contains(entity) {
                fact.subjects.insert(0, entity.clone());
                changed = true;
            }
            for target in referenced_entities(def, &value) {
                if !fact.subjects.contains(&target) {
                    fact.subjects.push(target);
                    changed = true;
                }
            }
            if let Some(from) = src.change_from {
                let next_valid = Some(FactSpan { from: Some(from), until });
                if fact.valid != next_valid {
                    fact.valid = next_valid;
                    changed = true;
                }
            }
            if changed {
                self.overwrite_record(fact)?;
            }
        }
        Ok(())
    }
}
