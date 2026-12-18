//! Project operations for structured facts and project-defined predicates
//! (`codex/predicates.toml`).

use std::path::PathBuf;

use crate::fsutil::{read_to_string, write_atomic};
use crate::story::predicates::{PREDICATES_FILE, PredicateCatalog, PredicateDef, PredicateFile};
use crate::story::records::{Anchor, Change, CharacterStates, Fact, KnowledgeState};
use crate::story::structured::{
    FactObject, FactSpan, FactStructure, SpanAnchor, render_third_person, sync_fact_structure,
};
use crate::{Error, Problem, Project, Result, Slug};

impl Project {
    pub(super) fn load_predicates(&mut self, problems: &mut Vec<Problem>) {
        let path = self.predicates_path();
        if !path.is_file() {
            self.story.predicates = PredicateCatalog::builtin();
            return;
        }
        let parsed = read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| PredicateFile::from_toml(&text));
        match parsed {
            Ok(file) => {
                self.story.predicates = PredicateCatalog::with_custom(file.predicates);
            }
            Err(message) => {
                self.story.predicates = PredicateCatalog::builtin();
                problems.push(Problem { path, message });
            }
        }
    }

    pub fn predicates_path(&self) -> PathBuf {
        self.root.join(PREDICATES_FILE)
    }

    /// The merged built-in and project-defined predicate catalog.
    pub fn predicates(&self) -> &PredicateCatalog {
        &self.story.predicates
    }

    /// Add or update a project-specific predicate in `codex/facts/predicates.toml`.
    pub fn save_custom_predicate(&mut self, def: PredicateDef) -> Result<()> {
        if def.label.trim().is_empty() {
            return Err(Error::Invalid("Give the relation a label".into()));
        }
        if def.category.trim().is_empty() {
            return Err(Error::Invalid("Give the relation a category".into()));
        }
        if def.third_person.trim().is_empty() {
            return Err(Error::Invalid("Give the relation a third-person phrasing".into()));
        }
        let mut custom = self.story.predicates.custom().to_vec();
        if let Some(existing) = custom.iter_mut().find(|p| p.id == def.id) {
            *existing = def;
        } else {
            custom.push(def);
        }
        let path = self.predicates_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        let file = PredicateFile { predicates: custom.clone() };
        write_atomic(&path, file.to_toml()?.as_bytes())?;
        self.story.predicates = PredicateCatalog::with_custom(custom);
        self.problems.retain(|p| p.path != path);
        Ok(())
    }

    /// Render the canonical third-person statement for `structure` using this
    /// project's live entity names and predicate catalog.
    pub fn render_structured_statement(&self, structure: &FactStructure) -> String {
        render_third_person(structure, &self.story.predicates, |id| {
            self.entity(id).map_or_else(|| id.to_string(), |e| e.meta().name.clone())
        })
    }

    /// Synchronize `fact.subjects` and auto-generated `fact.statement` with
    /// `fact.structure`.
    pub fn sync_structured_fact(&self, fact: &mut Fact) {
        sync_fact_structure(fact, &self.story.predicates, |id| {
            self.entity(id).map_or_else(|| id.to_string(), |e| e.meta().name.clone())
        });
    }

    /// Create a structured fact (`codex/facts/<id>.toml`), automatically
    /// generating its statement (unless `custom_statement` is provided),
    /// populating `subjects`, optional validity span, and optional secret
    /// participant tracking (`unaware_participants` receive an initial
    /// `Unaware` state from start so the fact surfaces in their Knowledge).
    pub fn create_structured_fact(
        &mut self,
        mut structure: FactStructure,
        custom_statement: Option<String>,
        valid: Option<FactSpan>,
        truth: bool,
        group: Option<Slug>,
        unaware_participants: &[Slug],
    ) -> Result<Slug> {
        if let FactObject::Text(ref mut text) = structure.object {
            let trimmed = text.trim().to_owned();
            if trimmed.is_empty() {
                return Err(Error::Invalid("Enter a target value".into()));
            }
            *text = trimmed;
        }
        structure.qualifier = structure.qualifier.and_then(|q| {
            let trimmed = q.trim().to_owned();
            (!trimmed.is_empty()).then_some(trimmed)
        });
        let custom = custom_statement.and_then(|s| {
            let trimmed = s.trim().to_owned();
            (!trimmed.is_empty()).then_some(trimmed)
        });
        let statement = match custom {
            Some(text) => {
                structure.custom_statement = true;
                text
            }
            None => {
                structure.custom_statement = false;
                self.render_structured_statement(&structure)
            }
        };
        let id = self.create_record::<Fact>(&statement)?;
        let Some(mut fact) = self.record::<Fact>(&id).cloned() else {
            return Err(Error::Invalid(format!("created fact {id} disappeared")));
        };
        fact.truth = truth;
        fact.group = group;
        fact.structure = Some(structure);
        fact.valid = valid.filter(|s| !s.is_empty());
        self.sync_structured_fact(&mut fact);
        for who in unaware_participants {
            if !fact.states.iter().any(|s| s.who == who.as_str()) {
                fact.states.push(CharacterStates {
                    who: who.to_string(),
                    changes: vec![Change::new(KnowledgeState::Unaware, Anchor::Start)],
                    extra: toml::Table::new(),
                });
            }
        }
        self.save_record(fact)?;
        Ok(id)
    }

    /// Mark an existing fact as ending at `until` (setting `fact.valid.until`).
    pub fn end_fact_at(&mut self, fact_id: &Slug, until: SpanAnchor) -> Result<()> {
        let mut fact = self
            .record::<Fact>(fact_id)
            .cloned()
            .ok_or_else(|| Error::Invalid(format!("no fact {fact_id}")))?;
        let mut span = fact.valid.take().unwrap_or_default();
        span.until = Some(until);
        fact.valid = Some(span);
        self.save_record(fact)
    }

    /// Re-render auto-generated statements for any structured facts referencing
    /// `entity` after that entity's display name changes.
    pub(crate) fn refresh_structured_fact_statements(&mut self, entity: &Slug) -> Result<()> {
        let affected: Vec<Fact> = self
            .story
            .facts
            .values()
            .filter(|f| f.structure.as_ref().is_some_and(|s| !s.custom_statement && s.involves(entity)))
            .cloned()
            .collect();
        for mut fact in affected {
            let before = fact.statement.clone();
            self.sync_structured_fact(&mut fact);
            if fact.statement != before {
                self.overwrite_record(fact)?;
            }
        }
        Ok(())
    }
}
