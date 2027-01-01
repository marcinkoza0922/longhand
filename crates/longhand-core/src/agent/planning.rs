//! Agents submit planning changes as record suggestions. A value records just its cell and evidence.

use std::collections::BTreeMap;

use super::{Agent, invalid};
use crate::record_suggestion::{RecordSuggestion, Target};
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

impl RecordSuggestion {
    pub fn review_data(&self) -> Result<ReviewData> {
        let raw =
            self.extra.get("review").and_then(toml::Value::as_str).ok_or_else(|| invalid("Missing review data"))?;
        serde_json::from_str(raw).map_err(|e| invalid(format!("Invalid suggestion evidence. {e}")))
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
    ) -> Result<RecordSuggestion> {
        let base = self.planning_base(&target)?;
        if reason.trim().is_empty() || base == proposed {
            return Err(invalid("Provide a change and a reason."));
        }
        let mut extra = toml::Table::new();
        extra.insert("review".into(), serde_json::to_string(&data).map_err(|e| invalid(e.to_string()))?.into());
        let mut draft = RecordSuggestion {
            status: Default::default(),
            decided_at: None,
            issue: None,
            id: self.new_record_suggestion_id(),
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
        let path = self.record_suggestion_target_path(&draft).ok_or_else(|| invalid("Unknown suggestion target."))?;
        draft.path = super::rel_string(&path);
        Ok(draft)
    }

    pub fn propose_field(&self, agent: &Agent, field: &Field, reason: &str) -> Result<RecordSuggestion> {
        field.check_definition(self)?;
        let target = Target::Field { target: field.target.clone(), key: field.key.clone() };
        let text = toml::to_string_pretty(field).map_err(|e| invalid(e.to_string()))?;
        self.draft_plan(agent, target, text, reason, ReviewData::default())
    }

    pub fn propose_values(&self, _agent: &Agent, rows: &[Assessment], _pending: &[Slug]) -> Result<Vec<RecordSuggestion>> {
        if rows.is_empty() || rows.len() > 200 {
            return Err(invalid("Propose 1 to 200 assessments at once."));
        }
        Err(invalid("Custom manuscript fields have been removed."))
    }

    pub fn propose_view(
        &self,
        agent: &Agent,
        view: &View,
        book: Option<Slug>,
        pending: &[Slug],
        reason: &str,
    ) -> Result<RecordSuggestion> {
        self.preview_pending(view, book.as_ref(), pending)?;
        let data =
            ReviewData { book: view.query.book.clone().or(book), dependencies: pending.into(), ..Default::default() };
        self.draft_plan(agent, Target::View(view.id.clone()), view.text().map_err(invalid)?, reason, data)
    }

    /// Save a validated batch one suggestion at a time so the caller can track
    /// each successful write in its agent task, even if a later one fails.
    pub fn submit_plan(&mut self, draft: &RecordSuggestion) -> Result<()> {
        Slug::new(&draft.id)?;
        if !draft.planning() || draft.status != crate::record_suggestion::Decision::Open || draft.decided_at.is_some() {
            return Err(invalid("Expected a field, value or view."));
        }
        self.ensure_review_format()?;
        let dir = self.root().join("suggestions");
        if dir.exists() {
            crate::fsutil::checked_path(self.root(), "suggestions")?;
        }
        let path = self.root().join(RecordSuggestion::file_path(&draft.id));
        write_checked(&path, None, &draft.to_toml()?)
    }

    fn pending_fields(&self, ids: &[Slug]) -> Result<Vec<RecordSuggestion>> {
        if ids.len() > 256 {
            return Err(invalid("Preview at most 256 suggestions."));
        }
        ids.iter()
            .map(|id| {
                let p = self.open_record_suggestion(id.as_str())?;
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

    pub(crate) fn check_evidence(&self, suggestion: &RecordSuggestion) -> Result<()> {
        if matches!(suggestion.target, Target::FieldValue { .. }) {
            return Err(invalid("Custom manuscript fields have been removed."));
        }
        Ok(())
    }
}
