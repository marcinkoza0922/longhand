//! Validate a selection against a throwaway saved snapshot, then apply only
//! the reviewed cells through the writer's checked save operations.

use crate::record_suggestion::{RecordSuggestion, Target};
use crate::views::View;
use crate::{Error, Project, Result, Slug};

fn invalid(e: impl ToString) -> Error {
    Error::Invalid(e.to_string())
}

impl Project {
    pub(crate) fn planning_base(&self, target: &Target) -> Result<String> {
        match target {
            Target::View(id) => Ok(self.view_text(id)?.unwrap_or_default()),
            Target::Field { .. } | Target::FieldValue { .. } => {
                Err(invalid("Custom manuscript fields have been removed."))
            }
            Target::Entity(_) | Target::DeleteTravel(_) | Target::EntityType(_) | Target::Event(_) | Target::Fact(_) | Target::Thread(_) => {
                Err(invalid("Choose a planning suggestion."))
            }
        }
    }

    fn verify_plan(&self, p: &RecordSuggestion) -> Result<()> {
        if self.open_record_suggestion(&p.id)? != *p {
            return Err(invalid("The suggestion changed. Review it again."));
        }
        if self.planning_base(&p.target)? != p.base {
            return Err(invalid(format!("{} changed since the suggestion. Review the new value.", p.path)));
        }
        self.check_evidence(p)
    }

    /// Only called on a private read snapshot. No writer or save command is reachable here.
    pub(crate) fn stage(&mut self, plans: &[RecordSuggestion]) -> Result<()> {
        for (i, p) in plans.iter().enumerate() {
            if plans.iter().take(i).any(|prior| prior.target == p.target) {
                return Err(invalid("Choose only one suggestion for each target."));
            }
            self.verify_plan(p)?;
        }
        for p in plans {
            if let Target::View(id) = &p.target {
                let view = View::parse(&p.proposed).map_err(invalid)?;
                if &view.id != id {
                    return Err(invalid("View ID changed."));
                }
                view.preview(self, p.review_data()?.book.as_ref(), &Default::default())
                    .map_err(|e| invalid(format!("Check the view's field dependencies. {e}")))?;
            }
        }
        Ok(())
    }

    pub fn validate_planning(&self, plans: &[RecordSuggestion]) -> Result<()> {
        let mut snapshot = Self::saved_snapshot(self.root())?;
        snapshot.stage(plans)?;
        if snapshot.structure.documents().ne(self.structure.documents())
            || self.read_current_manifest()?.1.manuscript != self.manifest.manuscript
        {
            return Err(invalid("The manuscript changed. Refresh Review first."));
        }
        for p in plans {
            self.verify_plan(p)?;
            for scene in p.review_data()?.hashes.keys() {
                self.check_review_target(scene)?;
            }
        }
        Ok(())
    }

    pub fn accept_planning(&mut self, plans: &[RecordSuggestion]) -> Result<()> {
        self.validate_planning(plans)?;
        for (i, p) in plans.iter().enumerate() {
            if let Err(e) = self.apply_plan(p) {
                return Err(invalid(format!("Saved {i} of {} suggestions. Stopped at {}. {e}", plans.len(), p.id)));
            }
        }
        Ok(())
    }

    fn apply_plan(&mut self, p: &RecordSuggestion) -> Result<()> {
        self.verify_plan(p)?;
        match &p.target {
            Target::View(_) => {
                let view = View::parse(&p.proposed).map_err(invalid)?;
                self.save_view(&view, p.review_data()?.book.as_ref(), (!p.base.is_empty()).then_some(&p.base))?;
            }
            Target::Field { .. } | Target::FieldValue { .. } => {
                return Err(invalid("Custom manuscript fields have been removed."));
            }
            Target::Entity(_) | Target::DeleteTravel(_) | Target::EntityType(_) | Target::Event(_) | Target::Fact(_) | Target::Thread(_) => {
                return Err(invalid("Choose a planning suggestion."));
            }
        }
        self.finish_decision(p, crate::record_suggestion::Decision::Accepted)
    }

    pub fn assessment(&self, _target: &str, _item: &Slug, _key: &str) -> Option<RecordSuggestion> {
        None
    }
}
