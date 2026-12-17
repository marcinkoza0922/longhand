//! Agent requests stop at proposals. A value records just its cell and its evidence.

use std::collections::BTreeMap;

use super::{Agent, annotations::locate_quote, invalid, no_scene};
use crate::proposal::{Proposal, Target};
use crate::views::{Preview, View};
use crate::{Project, Result, Slug, annotation::now_rfc3339, fields::Field, fsutil::write_checked};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub scene: Slug,
    pub quote: String,
    pub paragraph: Option<usize>,
    pub occurrence: Option<usize>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reading {
    Subjective,
    Recorded,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assessment {
    pub target: String,
    pub item: Slug,
    pub key: String,
    pub value: Value,
    pub reason: String,
    pub reading: Reading,
    pub passages: Vec<Evidence>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct ReviewData {
    pub schema: Option<Field>,
    pub hashes: BTreeMap<Slug, String>,
    pub passages: Vec<Evidence>,
    pub reading: Option<Reading>,
    pub dependencies: Vec<Slug>,
    pub book: Option<Slug>,
}

impl Proposal {
    pub fn review_data(&self) -> Result<ReviewData> {
        let raw =
            self.extra.get("review").and_then(toml::Value::as_str).ok_or_else(|| invalid("Missing review data"))?;
        serde_json::from_str(raw).map_err(|e| invalid(format!("Invalid proposal evidence. {e}")))
    }

    pub fn explanation(&self) -> String {
        let Ok(data) = self.review_data() else { return self.note.clone() };
        let mut lines = vec![self.note.clone()];
        if let Some(reading) = data.reading {
            lines.push(format!("{reading:?} assessment"));
        }
        for p in data.passages {
            lines.push(format!("{} · “{}”", p.scene, p.quote));
        }
        if let Some(book) = data.book {
            lines.push(format!("Book {book}"));
        }
        if !data.dependencies.is_empty() {
            lines.push(format!(
                "Preview uses {}. Accept required fields first. Values are optional.",
                data.dependencies.iter().map(Slug::as_str).collect::<Vec<_>>().join(", ")
            ));
        }
        lines.join("\n")
    }
}

impl Project {
    fn draft_plan(
        &self,
        agent: &Agent,
        target: Target,
        proposed: String,
        reason: &str,
        data: ReviewData,
    ) -> Result<Proposal> {
        let base = self.planning_base(&target)?;
        if reason.trim().is_empty() || base == proposed {
            return Err(invalid("Provide a change and a reason."));
        }
        let mut extra = toml::Table::new();
        extra.insert("review".into(), serde_json::to_string(&data).map_err(|e| invalid(e.to_string()))?.into());
        let mut draft = Proposal {
            id: self.new_proposal_id(),
            target,
            author: agent.author(),
            task: agent.task.clone(),
            created: now_rfc3339(),
            note: reason.trim().into(),
            path: String::new(),
            base,
            proposed,
            extra,
        };
        let path = self.proposal_target_path(&draft).ok_or_else(|| invalid("Unknown proposal target."))?;
        draft.path = super::rel_string(&path);
        Ok(draft)
    }

    pub fn propose_field(&self, agent: &Agent, field: &Field, reason: &str) -> Result<Proposal> {
        field.check_definition(self)?;
        let target = Target::Field { target: field.target.clone(), key: field.key.clone() };
        let text = toml::to_string_pretty(field).map_err(|e| invalid(e.to_string()))?;
        self.draft_plan(agent, target, text, reason, ReviewData::default())
    }

    pub fn propose_values(&self, agent: &Agent, rows: &[Assessment], pending: &[Slug]) -> Result<Vec<Proposal>> {
        if rows.is_empty() || rows.len() > 200 {
            return Err(invalid("Propose 1 to 200 assessments at once."));
        }
        let mut snapshot = Self::saved_snapshot(self.root())?;
        let plans = self.pending_fields(pending)?;
        snapshot.stage(&plans)?;
        let mut drafts: Vec<Proposal> = Vec::new();
        for a in rows {
            let target = Target::FieldValue { target: a.target.clone(), item: a.item.clone(), key: a.key.clone() };
            if drafts.iter().any(|p| p.target == target) {
                return Err(invalid("Duplicate cell in this batch."));
            }
            let field = snapshot
                .planning_field(&a.target, &a.key)
                .ok_or_else(|| invalid(format!("Unknown field {}. Include its proposal ID in pending.", a.key)))?;
            field.validate(&snapshot, &a.value)?;
            if a.passages.is_empty() || a.passages.len() > 16 {
                return Err(invalid("Give 1 to 16 supporting passages."));
            }
            let mut data = ReviewData {
                schema: Some(field.clone()),
                reading: Some(a.reading),
                passages: a.passages.clone(),
                dependencies: pending.into(),
                ..Default::default()
            };
            for passage in &a.passages {
                if passage.quote.trim().is_empty() {
                    return Err(invalid("Give an exact supporting quote."));
                }
                let prose = self.scene(&passage.scene).ok_or_else(|| no_scene(&passage.scene))?.prose();
                locate_quote(prose, &passage.quote, passage.paragraph, passage.occurrence).map_err(invalid)?;
                data.hashes.insert(passage.scene.clone(), blake3::hash(prose.as_bytes()).to_string());
            }
            let book = if a.target == "scene" { self.scene_manuscript(&a.item) } else { self.manuscript_of(&a.item) };
            data.book = book.map(|b| b.id.clone());
            drafts.push(self.draft_plan(agent, target, a.value.to_string(), &a.reason, data)?);
        }
        Ok(drafts)
    }

    pub fn propose_view(
        &self,
        agent: &Agent,
        view: &View,
        book: Option<Slug>,
        pending: &[Slug],
        reason: &str,
    ) -> Result<Proposal> {
        self.preview_pending(view, book.as_ref(), pending)?;
        let data =
            ReviewData { book: view.query.book.clone().or(book), dependencies: pending.into(), ..Default::default() };
        self.draft_plan(agent, Target::View(view.id.clone()), view.text().map_err(invalid)?, reason, data)
    }

    /// Save a validated batch one proposal at a time so the caller can track
    /// each successful write in its agent task, even if a later one fails.
    pub fn submit_plan(&self, draft: &Proposal) -> Result<()> {
        Slug::new(&draft.id)?;
        if !draft.planning() {
            return Err(invalid("Expected a field, value or view."));
        }
        let dir = self.root().join("proposals");
        if dir.exists() {
            crate::fsutil::checked_path(self.root(), "proposals")?;
        }
        let path = self.root().join(Proposal::file_path(&draft.id));
        write_checked(&path, None, &draft.to_toml()?)
    }

    fn pending_fields(&self, ids: &[Slug]) -> Result<Vec<Proposal>> {
        if ids.len() > 256 {
            return Err(invalid("Preview at most 256 proposals."));
        }
        ids.iter()
            .map(|id| {
                let p = self.proposal(id.as_str())?;
                if !matches!(p.target, Target::Field { .. } | Target::FieldValue { .. }) {
                    return Err(invalid("Only explicitly named fields and values can supply preview data."));
                }
                Ok(p)
            })
            .collect()
    }

    pub fn preview_pending(&self, view: &View, book: Option<&Slug>, pending: &[Slug]) -> Result<Preview> {
        let mut snapshot = Self::saved_snapshot(self.root())?;
        snapshot.stage(&self.pending_fields(pending)?)?;
        let mut result = view.preview(&snapshot, book, &Default::default()).map_err(invalid)?;
        if !pending.is_empty() {
            result.warnings.insert(
                0,
                format!(
                    "Includes unaccepted proposals: {}",
                    pending.iter().map(Slug::as_str).collect::<Vec<_>>().join(", ")
                ),
            );
        }
        Ok(result)
    }

    pub(crate) fn check_evidence(&self, proposal: &Proposal) -> Result<()> {
        let data = proposal.review_data()?;
        if let Target::FieldValue { target, key, .. } = &proposal.target {
            if data.hashes.is_empty() || data.passages.is_empty() {
                return Err(invalid("Missing supporting passages."));
            }
            let schema = self.planning_field(target, key);
            if schema != data.schema.as_ref()
                && !data.dependencies.iter().any(|id| {
                    self.proposal(id.as_str()).is_ok_and(|p| {
                        matches!(p.target, Target::Field { .. })
                            && toml::from_str::<Field>(&p.proposed).ok() == data.schema
                    })
                })
            {
                return Err(invalid(format!("The field {key} changed or its definition is missing.")));
            }
            for passage in data.passages {
                let scene = &passage.scene;
                let prose = self.scene(scene).ok_or_else(|| no_scene(scene))?.prose();
                if data.hashes.get(scene) != Some(&blake3::hash(prose.as_bytes()).to_string()) {
                    return Err(invalid(format!("The evidence in {scene} changed. Request a new assessment.")));
                }
                locate_quote(prose, &passage.quote, passage.paragraph, passage.occurrence).map_err(invalid)?;
            }
        }
        Ok(())
    }
}
