//! Changing planning fields and keeping their references attached to records.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{check_file_unchanged, no_scene};
use crate::fields::{Field, FieldKind, Values};
use crate::manifest::{FIELDS_FORMAT, MANIFEST_FILE, edit};
use crate::structure::{STRUCTURE_FILE, Structure, schema::Reshaped};
use crate::{Error, Problem, Project, Result, Slug};

const WARNING: &str = "Planning field ";

/// A removal can fill unanswered fields on the very same items. Retaining
/// the source values also makes a failed or interrupted copy safe to retry.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldCopies {
    source: Field,
    destination: Field,
    values: BTreeMap<Slug, Value>,
}

impl FieldCopies {
    pub fn destination(&self) -> &Field {
        &self.destination
    }

    pub fn count(&self) -> usize {
        self.values.len()
    }
}

impl Problem {
    pub fn is_field_warning(&self) -> bool {
        self.message.starts_with(WARNING)
    }
}

impl Project {
    /// Preview migration to one other field. Never reinterpret a reference
    /// as a different kind of ID, even if an ID exists in both namespaces.
    pub fn field_copies(&self, source: &Field, destination: &Field) -> Option<FieldCopies> {
        let fields = &self.manifest.manuscript.fields;
        let text = |f: &Field| matches!(f.kind, FieldKind::Text | FieldKind::Longtext);
        if source.target != destination.target || source.key == destination.key
            || !fields.contains(source) || !fields.contains(destination)
            || (source.kind != destination.kind && !(text(source) && text(destination)))
        {
            return None;
        }
        let mut values = BTreeMap::new();
        let mut include = |id: &Slug, answers: &Values| {
            if !answers.contains_key(&destination.key)
                && let Some(answer) = answers.get(&source.key)
                && destination.validate(self, answer).is_ok()
            {
                values.insert(id.clone(), answer.clone());
            }
        };
        if source.on_text_files(self.levels()) {
            for (id, scene) in self.scenes() {
                if source.matches_leaf(self.scene_level(id).map(|l| &l.id)) {
                    include(id, &scene.meta().custom);
                }
            }
        } else {
            for s in self.structure.sections.iter().filter(|s| source.on_level(&s.level)) {
                include(&s.id, &s.custom);
            }
        }
        (!values.is_empty()).then(|| FieldCopies { source: source.clone(), destination: destination.clone(), values })
    }

    pub fn copy_field_answers(&mut self, plan: &FieldCopies) -> Result<()> {
        let fields = &self.manifest.manuscript.fields;
        if self.field_copies(&plan.source, &plan.destination).as_ref() != Some(plan)
            || self.read_current_manifest()?.1.manuscript.fields != *fields
        {
            return Err(Error::Invalid("The answers or fields changed. Review the copies again.".into()));
        }
        let key = &plan.destination.key;
        if plan.source.on_text_files(self.levels()) {
            let mut changed = Vec::new();
            for (id, value) in &plan.values {
                self.check_unchanged_on_disk(id)?;
                let mut meta = self.scene(id).ok_or_else(|| no_scene(id))?.meta().clone();
                meta.custom.insert(key.clone(), value.clone());
                changed.push(meta);
            }
            for meta in changed {
                self.set_scene_meta(meta)?;
            }
        } else {
            let mut next = self.structure.clone();
            for section in &mut next.sections {
                if let Some(value) = plan.values.get(&section.id) {
                    section.custom.insert(key.clone(), value.clone());
                }
            }
            self.apply_move(&self.structure.clone(), next)?;
        }
        Ok(())
    }

    /// Save the definitions and the minimum project version atomically.
    /// An invalid definition retained from disk may be repaired in a later edit.
    pub fn set_fields(&mut self, fields: Vec<Field>) -> Result<()> {
        if fields == self.manifest.manuscript.fields {
            return Ok(());
        }
        let mut seen = BTreeSet::new();
        for field in &fields {
            if !seen.insert((&field.target, &field.key)) {
                return Err(Error::Invalid(format!("Duplicate field key “{}” for {}", field.key, field.target)));
            }
            if !self.manifest.manuscript.fields.contains(field) {
                field.check_definition(self)?;
            }
        }
        let (text, disk) = self.read_current_manifest()?;
        let path = self.root.join(MANIFEST_FILE);
        if disk.manuscript != self.manifest.manuscript {
            return Err(Error::ChangedOnDisk(path));
        }
        let table = |data: &crate::levels::ManuscriptSettings| toml::Table::try_from(data).map_err(|e| Error::serialize("manuscript fields", e));
        let before = table(&disk.manuscript)?;
        let mut updated = disk.manuscript;
        updated.fields = fields;
        let after = table(&updated)?;
        let edited = edit::section(&text, "manuscript", &before, &after).map_err(Error::Invalid)?;
        let edited = edit::set_key(&edited, "format", Some(&i64::from(disk.format.max(FIELDS_FORMAT)).into())).map_err(Error::Invalid)?;
        check_file_unchanged(&path, &text)?;
        self.write_manifest_text(&edited)
    }

    fn set_answer(&self, target: &str, key: &str, values: &mut Values, value: Option<Value>) -> Result<()> {
        let fields = &self.manifest.manuscript.fields;
        let field = fields.iter().find(|f| f.target == target && f.key == key)
            .ok_or_else(|| Error::Invalid(format!("Unknown field “{key}” on {target}")))?;
        if self.read_current_manifest()?.1.manuscript.fields != *fields {
            return Err(Error::ChangedOnDisk(self.root.join(MANIFEST_FILE)));
        }
        if let Some(value) = value {
            field.validate(self, &value)?;
            values.insert(key.to_owned(), value);
        } else {
            values.remove(key);
        }
        Ok(())
    }

    pub fn set_scene_field(&mut self, id: &Slug, key: &str, value: Option<Value>) -> Result<()> {
        if let Some(item) = self.structure.section_of(id)
            && !item.uses_scene_fields(self.levels())
            && self.manifest.manuscript.fields.iter().any(|f| f.key == key && f.on_level(&item.level))
        {
            return self.set_section_field(&item.id.clone(), key, value);
        }
        let mut meta = self.scene(id).ok_or_else(|| no_scene(id))?.meta().clone();
        let leaf = self.scene_level(id).map(|l| l.id.clone());
        let target = self
            .manifest
            .manuscript
            .fields
            .iter()
            .find(|f| f.key == key && f.matches_leaf(leaf.as_ref()))
            .map_or_else(|| leaf.as_ref().map_or_else(|| "scene".to_owned(), |l| format!("level:{l}")), |f| f.target.clone());
        self.set_answer(&target, key, &mut meta.custom, value)?;
        self.set_scene_meta(meta)?;
        self.check_fields();
        Ok(())
    }

    pub fn set_section_field(&mut self, id: &Slug, key: &str, value: Option<Value>) -> Result<()> {
        let mut next = self.structure.clone();
        let section = next.section_mut(id).ok_or_else(|| Error::Invalid(format!("Unknown section “{id}”")))?;
        self.set_answer(&format!("level:{}", section.level), key, &mut section.custom, value)?;
        self.apply_move(&self.structure.clone(), next)
    }

    /// Include values in unplaced scenes when previewing a definition change.
    pub fn field_uses(&self, field: &Field) -> Vec<String> {
        if let Some(kind) = field.target.strip_prefix("codex:") {
            let kind_slug = Slug::new(kind).ok();
            let applies = |target_kind: &Slug| {
                kind_slug.as_ref().is_some_and(|root| {
                    self.entity_type_is_or_subtype_of(target_kind, root)
                        && self.entity_type_effective_fields(target_kind).iter().any(|f| f.key == field.key)
                })
            };
            let entries = self.entities().filter_map(|(_, entry)| {
                let meta = entry.meta();
                if !applies(&meta.kind) {
                    return None;
                }
                Some(format!("{} — {}", meta.name, field.display(self, &meta.field(&field.key)?)))
            });
            let notes = self.notes().filter_map(|(path, note)| {
                let meta = note.meta()?;
                let template_kind = meta.kind()?;
                if !applies(&template_kind) {
                    return None;
                }
                Some(format!("{} — {}", path.name(), field.display(self, &meta.as_entity("").field(&field.key)?)))
            });
            return entries.chain(notes).collect();
        }
        let label = |title: &str, values: &Values| {
            let value = values.get(&field.key)?;
            Some(format!("{title} — {}", field.display(self, value)))
        };
        if field.on_text_files(self.levels()) {
            self.scenes()
                .filter(|(id, _)| field.matches_leaf(self.scene_level(id).map(|l| &l.id)))
                .filter_map(|(_, scene)| label(&scene.meta().title, &scene.meta().custom))
                .collect()
        } else {
            self.structure.sections.iter().filter(|s| field.on_level(&s.level))
                .filter_map(|s| label(&s.title, &s.custom)).collect()
        }
    }

    pub(super) fn level_field_effects(&self, plan: &mut Reshaped) {
        if plan.replaced.is_some() {
            return;
        }
        let missing = |id: &Slug| plan.levels.get(id).is_none() && self.levels().get(id).is_some();
        for field in &self.manifest.manuscript.fields {
            let removed = self.levels().iter().any(|l| missing(&l.id) && field.on_level(&l.id));
            let affected = field.kind == FieldKind::Section && (field.to.as_ref().is_some_and(missing)
                || self.structure.sections.iter().any(|s| missing(&s.level)));
            if removed || affected {
                let values = self.field_uses(field);
                let what = if removed { "Values will remain in History" } else { "Check section references after the change" };
                plan.effects.push(format!("{} — {what}. {} values. {}", field.name, values.len(),
                    values.into_iter().take(4).collect::<Vec<_>>().join(", ")));
            }
        }
    }

    pub(super) fn check_fields(&mut self) {
        self.problems.retain(|p| !p.is_field_warning());
        let mut warnings = Vec::new();
        let mut seen = BTreeSet::new();
        for field in &self.manifest.manuscript.fields {
            let check = if seen.insert((&field.target, &field.key)) {
                field.check_definition(self)
            } else {
                Err(Error::Invalid(format!("Duplicate key “{}”", field.key)))
            };
            if let Err(e) = check {
                warnings.push(Problem { path: self.root.join(MANIFEST_FILE), message: format!("{WARNING}{} — {e}", field.name) });
            }
            let mut inspect = |name: &str, value: &Value, path| {
                if let Err(e) = field.validate(self, value) {
                    warnings.push(Problem { path, message: format!("{WARNING}{} in {name} — {e}", field.name) });
                }
            };
            if field.on_text_files(self.levels()) {
                for (id, scene) in self.scenes() {
                    if field.matches_leaf(self.scene_level(id).map(|l| &l.id))
                        && let Some(value) = scene.meta().custom.get(&field.key)
                    {
                        inspect(&scene.meta().title, value, self.scene_path(id));
                    }
                }
            } else {
                for section in self.structure.sections.iter().filter(|s| field.on_level(&s.level)) {
                    if let Some(value) = section.custom.get(&field.key) {
                        inspect(&section.title, value, self.root.join(STRUCTURE_FILE));
                    }
                }
            }
        }
        self.problems.extend(warnings);
    }

    pub(super) fn check_field_structure(&self) -> Result<()> {
        let path = self.root.join(STRUCTURE_FILE);
        if self.read_structure_on_disk()? != self.structure {
            return Err(Error::ChangedOnDisk(path));
        }
        Ok(())
    }

    /// Sections have their own namespace, even when a scene has the same id.
    pub(super) fn rename_section_refs(&mut self, old: &Slug, new: &Slug, next: &mut Structure) -> Result<()> {
        let fields = &self.manifest.manuscript.fields;
        let links = self.sheet_links(None, old, new);
        self.check_retarget(&links)?;
        self.check_field_structure()?;
        for section in &mut next.sections {
            retarget(fields, Some(&section.level), &mut section.custom, FieldKind::Section, old, new);
        }
        let mut changes = Vec::new();
        for (id, scene) in self.scenes() {
            let mut meta = scene.meta().clone();
            let leaf = self.scene_level(id).map(|l| &l.id);
            let mut hit = retarget(fields, None, &mut meta.custom, FieldKind::Section, old, new);
            if let Some(leaf) = leaf {
                hit |= retarget(fields, Some(leaf), &mut meta.custom, FieldKind::Section, old, new);
            }
            if hit {
                self.check_unchanged_on_disk(id)?;
                changes.push(meta);
            }
        }
        self.apply_retarget(links)?;
        for meta in changes {
            self.set_scene_meta(meta)?;
        }
        Ok(())
    }

    pub fn merge_field_conflicts(&self, first: &Slug, second: &Slug) -> Result<Vec<String>> {
        let a = &self.scene(first).ok_or_else(|| no_scene(first))?.meta().custom;
        let b = &self.scene(second).ok_or_else(|| no_scene(second))?.meta().custom;
        Ok(a.iter().filter(|(key, v)| b.get(*key).is_some_and(|other| other != *v)).map(|(k, _)| k.clone()).collect())
    }
}

/// Retarget typed references only. With `old == new` this counts uses.
pub(super) fn retarget(
    fields: &[Field], level: Option<&Slug>, values: &mut Values, kind: FieldKind, old: &Slug, new: &Slug,
) -> bool {
    let mut hit = false;
    for field in fields.iter().filter(|f| f.kind == kind && level.map_or_else(|| f.target == "scene", |l| f.on_level(l))) {
        let Some(value) = values.get_mut(&field.key) else { continue };
        let mut replace = |v: &mut Value| {
            if v.as_str() == Some(old.as_str()) {
                *v = Value::from(new.as_str());
                hit = true;
            }
        };
        if kind == FieldKind::Date {
            if let Some(calendar) = value.get_mut("calendar") {
                replace(calendar);
            }
        } else if let Some(items) = value.as_array_mut() {
            items.iter_mut().for_each(replace);
        } else {
            replace(value);
        }
    }
    hit
}
