//! Validate a selection against a throwaway saved snapshot, then apply only
//! the reviewed cells through the writer's checked save operations.

use crate::fields::{Field, valid_key};
use crate::fsutil::{checked_path, write_checked};
use crate::proposal::{Proposal, Target};
use crate::views::View;
use crate::{Error, Project, Result, Slug};
use serde_json::Value;

fn invalid(e: impl ToString) -> Error {
    Error::Invalid(e.to_string())
}

impl Project {
    fn is_text_target(&self, target: &str) -> bool {
        target == "scene"
            || target
                .strip_prefix("level:")
                .and_then(|s| Slug::new(s).ok())
                .is_some_and(|id| self.levels().uses_scene_fields(&id))
    }

    pub(crate) fn planning_field(&self, target: &str, key: &str) -> Option<&Field> {
        self.manifest.manuscript.fields.iter().find(|f| f.target == target && f.key == key)
    }

    pub(crate) fn planning_base(&self, target: &Target) -> Result<String> {
        match target {
            Target::Field { target, key } => self
                .planning_field(target, key)
                .map(toml::to_string_pretty)
                .transpose()
                .map_err(invalid)
                .map(Option::unwrap_or_default),
            Target::FieldValue { target, item, key } => {
                let values = if self.is_text_target(target) {
                    self.scene(item).map(|s| &s.meta().custom)
                } else {
                    self.structure.section(item).filter(|s| target == &format!("level:{}", s.level)).map(|s| &s.custom)
                }
                .ok_or_else(|| invalid(format!("Missing {target} item {item}")))?;
                Ok(values.get(key).map_or_else(String::new, Value::to_string))
            }
            Target::View(id) => Ok(self.view_text(id)?.unwrap_or_default()),
            Target::Entity(_) | Target::EntityType(_) | Target::Event(_) | Target::Fact(_) | Target::Thread(_) => {
                Err(invalid("Choose a planning proposal."))
            }
        }
    }

    fn verify_plan(&self, p: &Proposal) -> Result<()> {
        if self.proposal(&p.id)? != *p {
            return Err(invalid("The proposal changed. Review it again."));
        }
        if self.planning_base(&p.target)? != p.base {
            return Err(invalid(format!("{} changed since the proposal. Review the new value.", p.path)));
        }
        self.check_evidence(p)
    }

    /// Only called on a private read snapshot. No writer or save command is reachable here.
    pub(crate) fn stage(&mut self, plans: &[Proposal]) -> Result<()> {
        for (i, p) in plans.iter().enumerate() {
            if plans.iter().take(i).any(|prior| prior.target == p.target) {
                return Err(invalid("Choose only one proposal for each target."));
            }
            self.verify_plan(p)?;
            if let Target::Field { target, key } = &p.target {
                let field: Field = toml::from_str(&p.proposed).map_err(invalid)?;
                field.check_definition(self)?;
                if &field.target != target || &field.key != key {
                    return Err(invalid("Field target changed."));
                }
                let fields = &mut self.manifest.manuscript.fields;
                if let Some(old) = fields.iter_mut().find(|f| &f.target == target && &f.key == key) {
                    *old = field;
                } else {
                    fields.push(field);
                }
            }
        }
        for p in plans {
            if let Target::FieldValue { target, item, key } = &p.target {
                let data = p.review_data()?;
                let field =
                    self.planning_field(target, key).filter(|f| Some(*f) == data.schema.as_ref()).ok_or_else(|| {
                        invalid(format!(
                            "Accept the proposed definition of {key} first or include it in this selection."
                        ))
                    })?;
                let value: Value = serde_json::from_str(&p.proposed).map_err(invalid)?;
                field.validate(self, &value)?;
                if self.is_text_target(target) {
                    let scene = self.scenes.get_mut(item).ok_or_else(|| super::no_scene(item))?;
                    scene.correct_meta(|meta| {
                        meta.custom.insert(key.clone(), value);
                    });
                } else {
                    self.structure
                        .section_mut(item)
                        .ok_or_else(|| invalid("Missing section"))?
                        .custom
                        .insert(key.clone(), value);
                }
            }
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

    pub fn validate_planning(&self, plans: &[Proposal]) -> Result<()> {
        let mut snapshot = Self::saved_snapshot(self.root())?;
        snapshot.stage(plans)?;
        if snapshot.structure.scenes().ne(self.structure.scenes())
            || self.read_current_manifest()?.1.manuscript != self.manifest.manuscript
        {
            return Err(invalid("The manuscript changed. Refresh Review first."));
        }
        for p in plans {
            self.verify_plan(p)?;
            for scene in p.review_data()?.hashes.keys() {
                self.check_review_target(scene)?;
            }
            if let Target::FieldValue { target, item, .. } = &p.target {
                if self.is_text_target(target) {
                    self.check_review_target(item)?;
                } else {
                    self.check_field_structure()?;
                }
            }
        }
        Ok(())
    }

    pub fn accept_planning(&mut self, plans: &[Proposal]) -> Result<()> {
        self.validate_planning(plans)?;
        let mut ordered = plans.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|p| (matches!(p.target, Target::View(_)), matches!(p.target, Target::FieldValue { .. })));
        for (i, p) in ordered.into_iter().enumerate() {
            if let Err(e) = self.apply_plan(p) {
                return Err(invalid(format!("Saved {i} of {} proposals. Stopped at {}. {e}", plans.len(), p.id)));
            }
        }
        Ok(())
    }

    fn apply_plan(&mut self, p: &Proposal) -> Result<()> {
        self.verify_plan(p)?;
        match &p.target {
            Target::Field { target, key } => {
                let mut fields = self.manifest.manuscript.fields.clone();
                let field = toml::from_str(&p.proposed).map_err(invalid)?;
                if let Some(old) = fields.iter_mut().find(|f| &f.target == target && &f.key == key) {
                    *old = field;
                } else {
                    fields.push(field);
                }
                self.set_fields(fields)?;
            }
            Target::FieldValue { target, item, key } => {
                let data = p.review_data()?;
                for scene in data.hashes.keys() {
                    self.check_review_target(scene)?;
                }
                if self.planning_field(target, key) != data.schema.as_ref() {
                    return Err(invalid("Field definition changed."));
                }
                let value = serde_json::from_str(&p.proposed).map_err(invalid)?;
                let file = assessment_file(target, item, key)?;
                let dir = self.root().join("assessments");
                if dir.exists() {
                    checked_path(self.root(), "assessments")?;
                }
                let path = dir.join(file);
                let before = super::read_if_exists(&path)?;
                let text = p.to_toml()?;
                write_checked(&path, before.as_deref(), &text)?;
                let save = if self.is_text_target(target) {
                    self.check_review_target(item).and_then(|()| self.set_scene_field(item, key, Some(value)))
                } else {
                    self.set_section_field(item, key, Some(value))
                };
                if let Err(e) = save {
                    if let Some(original) = before {
                        write_checked(&path, Some(&text), &original)?;
                    } else {
                        super::remove_file_if_exists(&path)?;
                    }
                    return Err(e);
                }
            }
            Target::View(_) => {
                let view = View::parse(&p.proposed).map_err(invalid)?;
                self.save_view(&view, p.review_data()?.book.as_ref(), (!p.base.is_empty()).then_some(&p.base))?;
            }
            Target::Entity(_) | Target::EntityType(_) | Target::Event(_) | Target::Fact(_) | Target::Thread(_) => {
                return Err(invalid("Choose a planning proposal."));
            }
        }
        self.reject_proposal(&p.id)
    }

    pub fn assessment(&self, target: &str, item: &Slug, key: &str) -> Option<Proposal> {
        let file = assessment_file(target, item, key).ok()?;
        let path = checked_path(self.root(), &format!("assessments/{file}")).ok()?;
        let p: Proposal = toml::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        (p.target == Target::FieldValue { target: target.into(), item: item.clone(), key: key.into() }).then_some(p)
    }
}

fn assessment_file(target: &str, id: &Slug, key: &str) -> Result<String> {
    if !valid_key(key) {
        return Err(invalid("Invalid field key."));
    }
    let kind = if target == "scene" { "scene" } else { "section" };
    Ok(format!("{kind}-{id}-{key}.toml"))
}
