//! The Codex's entities: their sheets, creating, saving, renaming and
//! deleting them, and the references and links that follow an id change.

use std::path::PathBuf;

use super::{
    Problem, StoryTarget, check_file_unchanged, files_with_extension, markdown_files, no_entity, no_scene, no_type,
    read_toml, remove_file_if_exists,
};
use crate::entity::{
    self, EntityFile, EntityMeta, EntityType, NameAnachronism, Provenance, Reference, ResolvedEntity, StoryPoint,
    link_names, populate_name_parts, resolve_entity_at, scene_anachronisms,
};
use crate::fsutil::{read_to_string, write_atomic};
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Entities of one type, sorted by name.
    pub fn entities_of(&self, kind: &Slug) -> Vec<&EntityFile> {
        let mut out: Vec<_> = self.entities.values().filter(|e| &e.meta().kind == kind).collect();
        out.sort_by_key(|e| e.meta().name.to_lowercase());
        out
    }

    pub fn entity(&self, id: &Slug) -> Option<&EntityFile> {
        self.entities.get(id)
    }

    /// All entities, by id.
    pub fn entities(&self) -> impl Iterator<Item = (&Slug, &EntityFile)> {
        self.entities.iter()
    }

    /// `codex/<plural>/<id>.md`, if the entity and its type exist.
    pub fn entity_path(&self, id: &Slug) -> Option<PathBuf> {
        let entity = self.entities.get(id)?;
        let ty = self.entity_type(&entity.meta().kind)?;
        Some(self.sheet_path(&ty.plural, id))
    }

    /// Create an entity of type `kind` named `name`, with an id derived from
    /// the name (unique across all entities). Written as `human`.
    pub fn create_entity(&mut self, kind: &Slug, name: &str) -> Result<Slug> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("an entry needs a name".into()));
        }
        let ty = self.resolved_entity_type(kind).ok_or_else(|| no_type(kind))?;
        let plural = ty.plural.clone();
        let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("entity").expect("valid"));
        let id = Slug::unique(base, |s| self.entity_id_taken(s));
        let mut meta = EntityMeta::new(id.clone(), kind.clone(), name);
        populate_name_parts(&mut meta, &ty);
        let entity = EntityFile::new(meta, "")?;
        let dir = self.root.join(entity::CODEX_DIR).join(plural.as_str());
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        write_atomic(&self.sheet_path(&plural, &id), entity.to_text().as_bytes())?;
        self.entities.insert(id.clone(), entity);
        self.rebuild_events();
        self.rebuild_mentions();
        Ok(id)
    }

    /// Move an entity to another Codex type (or subtype), relocating its sheet
    /// into the new type's folder and keeping all existing field values.
    pub fn change_entity_type(&mut self, id: &Slug, new_kind: &Slug) -> Result<()> {
        let old_path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        let new_plural = self.entity_type(new_kind).ok_or_else(|| no_type(new_kind))?.plural.clone();
        let current_kind = self.entities.get(id).ok_or_else(|| no_entity(id))?.meta().kind.clone();
        if &current_kind == new_kind {
            return Ok(());
        }
        self.check_entity_unchanged_on_disk(id)?;
        let dir = self.root.join(entity::CODEX_DIR).join(new_plural.as_str());
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        let new_path = self.sheet_path(&new_plural, id);
        let entity = self.entities.get_mut(id).expect("entity_path checked");
        let mut meta = entity.meta().clone();
        meta.kind = new_kind.clone();
        if meta.provenance == Provenance::Agent {
            meta.provenance = Provenance::Human;
        }
        let mut updated = entity.clone();
        updated.set_meta(meta)?;
        write_atomic(&new_path, updated.to_text().as_bytes())?;
        if old_path != new_path {
            remove_file_if_exists(&old_path)?;
        }
        *entity = updated;
        self.rebuild_events();
        self.check_fields();
        Ok(())
    }

    /// Replace an entity's metadata and prose and write its file; a no-op if
    /// nothing changed. `meta.id` and `meta.kind` must not change (use
    /// [`Self::change_entity_id`]). If anything changed and the entity was
    /// `agent`, it becomes `human` (`docs/design/file-formats/provenance.md`).
    ///
    /// Fails with [`Error::ChangedOnDisk`] if the file changed on disk since
    /// it was read or written; nothing is written then.
    pub fn save_entity(&mut self, meta: EntityMeta, prose: &str) -> Result<()> {
        let entity = self.entities.get(&meta.id).ok_or_else(|| no_entity(&meta.id))?;
        if entity.meta() == &meta && entity.prose() == prose {
            return Ok(());
        }
        self.check_entity_unchanged_on_disk(&meta.id)?;
        self.overwrite_entity(meta, prose)
    }

    /// Like [`Self::save_entity`], but writes even if the file changed on disk.
    pub fn overwrite_entity(&mut self, mut meta: EntityMeta, prose: &str) -> Result<()> {
        let id = meta.id.clone();
        let path = self.entity_path(&id).ok_or_else(|| no_entity(&id))?;
        let entity = self.entities.get_mut(&id).expect("entity_path checked");
        let old = entity.meta();
        if old.kind != meta.kind {
            return Err(Error::Invalid(format!("{id} is a {}; an entity's type can't be changed", old.kind)));
        }
        let changed = old != &meta || entity.prose() != prose;
        if changed && old.provenance == Provenance::Agent && meta.provenance == Provenance::Agent {
            meta.provenance = Provenance::Human;
        }
        let names_changed = link_names(old) != link_names(&meta);
        let display_name_changed = old.name != meta.name;
        let mut updated = entity.clone();
        updated.set_meta(meta)?;
        updated.set_prose(prose);
        write_atomic(&path, updated.to_text().as_bytes())?;
        *entity = updated;
        self.rebuild_events();
        if names_changed {
            self.rebuild_mentions();
        }
        if display_name_changed {
            self.refresh_structured_fact_statements(&id)?;
        }
        if changed {
            self.sync_field_facts_for_entity(&id)?;
        }
        Ok(())
    }

    /// Read an entity from disk again, replacing what's in memory.
    pub fn reload_entity(&mut self, id: &Slug) -> Result<()> {
        let path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        let kind = self.entities.get(id).ok_or_else(|| no_entity(id))?.meta().kind.clone();
        let text = read_to_string(&path)?;
        let entity = EntityFile::parse(&path, &text, || EntityMeta::new(id.clone(), kind.clone(), id.to_string()))?;
        if &entity.meta().id != id || entity.meta().kind != kind {
            return Err(Error::parse(
                &path,
                format!("the frontmatter must keep id {id} and type {kind}; change them from Longhand instead"),
            ));
        }
        let new = entity.meta();
        let names_changed = self
            .entities
            .get(id)
            .is_none_or(|old| link_names(old.meta()) != link_names(new));
        self.entities.insert(id.clone(), entity);
        self.rebuild_events();
        if names_changed {
            self.rebuild_mentions();
        }
        Ok(())
    }

    /// Set an entity's provenance (e.g. mark it confirmed) without counting
    /// as an edit.
    pub fn set_entity_provenance(&mut self, id: &Slug, provenance: Provenance) -> Result<()> {
        let path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        if self.entities.get(id).is_some_and(|entity| entity.meta().provenance == provenance) {
            return Ok(());
        }
        self.check_entity_unchanged_on_disk(id)?;
        let entity = self.entities.get_mut(id).expect("checked");
        let mut meta = entity.meta().clone();
        meta.provenance = provenance;
        let mut updated = entity.clone();
        updated.set_meta(meta)?;
        write_atomic(&path, updated.to_text().as_bytes())?;
        *entity = updated;
        self.rebuild_events();
        Ok(())
    }

    /// Change an entity's id: its file name, frontmatter `id`, every
    /// [`Reference`] to it (scene `pov`, `ref` fields of other entities),
    /// every `link` annotation to it, and story records' references
    /// (events' `participants` and `location`, facts' `who` and `source`).
    /// Returns how many references were updated: each [`Reference`] and
    /// [`StoryReference`] (link annotations not counted).
    pub fn change_entity_id(&mut self, id: &Slug, new_id: &Slug) -> Result<usize> {
        let old_path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        if id == new_id {
            return Ok(0);
        }
        if self.entity_id_taken(new_id) {
            return Err(Error::Invalid(format!("an entry with the ID {new_id} already exists")));
        }
        // Check every file this touches before changing any of them.
        let refs = self.references_to(id);
        let mut templates = self.manifest.templates.clone();
        let mut initial_povs = 0;
        for t in &mut templates.scenes {
            if t.pov.as_ref() == Some(id) {
                t.pov = Some(new_id.clone());
                initial_povs += 1;
            }
        }
        if initial_povs > 0 && self.read_current_manifest()?.1.templates != self.manifest.templates {
            return Err(Error::ChangedOnDisk(self.root.join(crate::manifest::MANIFEST_FILE)));
        }
        self.check_entity_unchanged_on_disk(id)?;
        for r in &refs {
            match r {
                Reference::ScenePov(scene) => self.check_unchanged_on_disk(scene)?,
                Reference::EntityField { entity, .. } => self.check_entity_unchanged_on_disk(entity)?,
            }
        }
        let linking = self.scenes_linking_to(id);
        for scene in &linking {
            self.check_annotations_unchanged_on_disk(scene)?;
        }
        let notes = self.notes_naming(crate::fields::FieldKind::Ref, id);
        self.check_notes_on_disk(&notes)?;
        let is_event = self.entities.get(id).is_some_and(|e| self.is_event_entity(e));
        let mut plan = self.plan_retarget(&StoryTarget::Entity(id.clone()), new_id);
        let event_plan = is_event.then(|| self.plan_retarget(&StoryTarget::Event(id.clone()), new_id));
        self.check_retarget(&plan)?;
        if let Some(ep) = &event_plan {
            self.check_retarget(ep)?;
        }
        let extra_event_refs = event_plan.as_ref().map_or(0, |ep| {
            ep.refs
                .iter()
                .filter(|r| {
                    !matches!(
                        r,
                        super::StoryReference::Entity { entity, field }
                            if refs.contains(&Reference::EntityField { entity: entity.clone(), field: field.clone() })
                    )
                })
                .count()
        });
        let story_refs = plan.refs.len() + extra_event_refs;

        let mut entity = self.entities.remove(id).expect("entity_path checked");
        let mut meta = entity.meta().clone();
        if let Some(own) = plan.take_entity(id) {
            meta = own;
        }
        if let Some(ep) = &event_plan
            && let Some(own_ev) = ep.entities.iter().find(|m| &m.id == id)
        {
            // Merge event-target self-references (e.g. an event leading to itself) if any.
            if let Some(t) = own_ev.extra.get("time") {
                meta.extra.insert("time".into(), t.clone());
            }
            if let Some(l) = own_ev.extra.get("leads_to") {
                meta.extra.insert("leads_to".into(), l.clone());
            }
        }
        meta.id = new_id.clone();
        entity.set_meta(meta)?;
        let new_path = old_path.with_file_name(format!("{new_id}.md"));
        if let Err(e) = write_atomic(&new_path, entity.to_text().as_bytes()) {
            self.entities.insert(id.clone(), entity);
            return Err(e);
        }
        self.entities.insert(new_id.clone(), entity);
        remove_file_if_exists(&old_path)?;

        let result = self
            .retarget_references(&refs, id, new_id)
            .and_then(|()| self.change_section("templates", |m| &m.templates, &templates))
            .and_then(|()| self.retarget_links(&linking, id, new_id))
            .and_then(|()| self.retarget_notes(&notes, crate::fields::FieldKind::Ref, id, new_id))
            .and_then(|()| self.apply_retarget(plan))
            .and_then(|_| match event_plan {
                Some(mut ep) => {
                    ep.entities.retain(|m| &m.id != id);
                    self.apply_retarget(ep).map(|_| ())
                }
                None => Ok(()),
            })
            .and_then(|_| self.rename_entity_in_routes(id, new_id));
        self.rebuild_events();
        self.rebuild_mentions();
        result.map(|route_refs| refs.len() + story_refs + initial_povs + route_refs)
    }

    /// Scenes with a `link` annotation to an entity.
    pub(super) fn scenes_linking_to(&self, id: &Slug) -> Vec<Slug> {
        self.annotations
            .iter()
            .filter(|(_, set)| set.iter().any(|(a, _)| a.target.as_ref() == Some(id)))
            .map(|(scene, _)| scene.clone())
            .collect()
    }

    /// Point the `link` annotations of `scenes` at `new`, writing each file.
    fn retarget_links(&mut self, scenes: &[Slug], old: &Slug, new: &Slug) -> Result<()> {
        for scene in scenes {
            let Some(mut set) = self.annotations.get(scene).cloned() else { continue };
            set.retarget(old, new);
            self.set_annotations(scene, set)?;
        }
        Ok(())
    }

    /// Point `refs` (to `old`) at `new`, writing each file.
    fn retarget_references(&mut self, refs: &[Reference], old: &Slug, new: &Slug) -> Result<()> {
        for r in refs {
            match r {
                Reference::ScenePov(scene_id) => {
                    let path = self.scene_path(scene_id);
                    let scene = self.scenes.get_mut(scene_id).ok_or_else(|| no_scene(scene_id))?;
                    let mut meta = scene.meta().clone();
                    meta.pov = Some(new.clone());
                    scene.set_meta(meta)?;
                    write_atomic(&path, scene.to_text().as_bytes())?;
                }
                Reference::EntityField { entity, field } => {
                    // The renamed entity may refer to itself.
                    let entity_id = if entity == old { new } else { entity };
                    let path = self.entity_path(entity_id).ok_or_else(|| no_entity(entity_id))?;
                    let file = self.entities.get_mut(entity_id).expect("entity_path checked");
                    let mut meta = file.meta().clone();
                    let value = meta.field(field).map(|v| retarget_value(v, old, new));
                    meta.set_field(field, value);
                    for change in &mut meta.changes {
                        if change.field == *field {
                            change.value = retarget_value(change.value.take(), old, new);
                        }
                    }
                    file.set_meta(meta)?;
                    write_atomic(&path, file.to_text().as_bytes())?;
                }
            }
        }
        Ok(())
    }

    /// Everything that refers to an entity, sorted.
    pub fn references_to(&self, id: &Slug) -> Vec<Reference> {
        let mut out = std::collections::BTreeSet::new();
        for (scene_id, scene) in &self.scenes {
            if scene.meta().pov.as_ref() == Some(id) {
                out.insert(Reference::ScenePov(scene_id.clone()));
            }
        }
        for (entity_id, entity) in &self.entities {
            let Some(ty) = self.resolved_entity_type(&entity.meta().kind) else { continue };
            for (field, target) in entity.meta().refs(&ty) {
                if &target == id {
                    out.insert(Reference::EntityField { entity: entity_id.clone(), field: field.to_owned() });
                }
            }
        }
        out.into_iter().collect()
    }

    /// Resolve an entity's time-spanned fields at `point`.
    pub fn resolve_entity_at(&self, id: &Slug, point: &StoryPoint) -> Option<ResolvedEntity> {
        let entity = self.entities.get(id)?;
        Some(resolve_entity_at(self, entity.meta(), point))
    }

    /// Detect anachronistic Codex name mentions in `scene`.
    pub fn scene_anachronisms(&self, scene: &Slug) -> Vec<NameAnachronism> {
        let reading = self.reading_order();
        let timeline = self.timeline();
        scene_anachronisms(self, &timeline, &reading, scene)
    }

    /// Delete an entity's file. References to it, and `link` annotations to
    /// it, are left as they are (callers warn first); such links are no
    /// longer mentions ([`Linker::has_entity`]). Callers commit a snapshot
    /// first.
    pub fn delete_entity(&mut self, id: &Slug) -> Result<()> {
        let path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        remove_file_if_exists(&path)?;
        self.entities.remove(id);
        self.rebuild_events();
        self.rebuild_mentions();
        Ok(())
    }
    /// `codex/<plural>/<id>.md`.
    pub(super) fn sheet_path(&self, plural: &Slug, id: &Slug) -> PathBuf {
        self.root.join(entity::CODEX_DIR).join(plural.as_str()).join(format!("{id}.md"))
    }

    /// Whether an entity, or a sheet file of any type, already has this id.
    pub(super) fn entity_id_taken(&self, id: &Slug) -> bool {
        self.entities.contains_key(id)
            || self.entity_types.iter().any(|(_, ty)| self.sheet_path(&ty.plural, id).exists())
    }

    pub(super) fn check_entity_unchanged_on_disk(&self, id: &Slug) -> Result<()> {
        let path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        let entity = self.entities.get(id).ok_or_else(|| no_entity(id))?;
        check_file_unchanged(&path, &entity.to_text())
    }

    pub(super) fn load_codex(&mut self, problems: &mut Vec<Problem>) {
        let types_dir = self.root.join(entity::TYPES_DIR);
        for (id, path) in files_with_extension(&types_dir, "toml", problems) {
            match read_toml::<EntityType>(&path) {
                Ok(mut ty) => {
                    ty.id = Some(id.clone());
                    self.entity_types.push((id, ty));
                }
                Err(e) => problems.push(Problem { path, message: e.to_string() }),
            }
        }
        self.entity_types.sort_by_key(|(_, ty)| ty.name.to_lowercase());

        let types: Vec<_> = self.entity_types.iter().map(|(id, ty)| (id.clone(), ty.plural.clone())).collect();
        for (kind, plural) in types {
            let dir = self.root.join(entity::CODEX_DIR).join(plural.as_str());
            if !dir.is_dir() {
                continue;
            }
            for (id, path) in markdown_files(&dir, problems) {
                let fallback = {
                    let (id, kind) = (id.clone(), kind.clone());
                    move || EntityMeta {
                        name: id.to_string(),
                        id,
                        kind,
                        aliases: Vec::new(),
                        provenance: Default::default(),
                        source_hashes: Default::default(),
                        changes: Vec::new(),
                        extra: Default::default(),
                    }
                };
                match read_to_string(&path).and_then(|text| EntityFile::parse(&path, &text, fallback)) {
                    // Skipped rather than kept under the file name: saving it
                    // would then write to the wrong file.
                    Ok(entity) if entity.meta().id != id => problems.push(Problem {
                        path,
                        message: format!(
                            "frontmatter id {} doesn't match the file name; file skipped until they match",
                            entity.meta().id
                        ),
                    }),
                    Ok(entity) if entity.meta().kind != kind => problems.push(Problem {
                        path,
                        message: format!(
                            "frontmatter type {} doesn't match the folder (codex/{plural} holds {kind} entries); \
                             file skipped",
                            entity.meta().kind
                        ),
                    }),
                    Ok(_) if self.entities.contains_key(&id) => problems.push(Problem {
                        path,
                        message: format!(
                            "another entry already uses the ID {id}; IDs must be unique across all types"
                        ),
                    }),
                    Ok(entity) => {
                        self.entities.insert(id, entity);
                    }
                    Err(e) => problems.push(Problem { path, message: e.to_string() }),
                }
            }
        }
    }
}

/// A `ref` field's value (one id or a list) with `old` replaced by `new`.
pub(super) fn retarget_value(value: serde_json::Value, old: &Slug, new: &Slug) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) if s == old.as_str() => serde_json::Value::String(new.to_string()),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(|v| retarget_value(v, old, new)).collect())
        }
        other @ (serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_)
        | serde_json::Value::Object(_)) => other,
    }
}
