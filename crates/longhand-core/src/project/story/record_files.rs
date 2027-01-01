//! Events, facts and threads: reading, creating, saving, renaming and
//! deleting them, generic over the kind of record.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::events::{apply_event_to_meta, event_from_entity};
use super::{StoryReference, StoryTarget, Stored, a_kind, no_record, parse_record, same_value, title_key};
use crate::entity::{self, EntityFile, EntityMeta, Provenance};
use crate::fsutil::{read_to_string, write_atomic};
use crate::project::{read_if_exists, remove_file_if_exists};
use crate::story::records::{self, Event, RecordKind};
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Every record of a kind, by id.
    pub fn records<R: Stored>(&self) -> &BTreeMap<Slug, R> {
        R::map(&self.story)
    }

    pub fn record<R: Stored>(&self, id: &Slug) -> Option<&R> {
        R::map(&self.story).get(id)
    }

    /// The record's file: `codex/events/<id>.md` for events, or
    /// `<kind dir>/<id>.toml` for facts and threads.
    pub fn record_path<R: Stored>(&self, id: &Slug) -> PathBuf {
        if R::KIND == RecordKind::Event {
            return self
                .entity_path(id)
                .unwrap_or_else(|| self.root().join(R::KIND.dir()).join(format!("{id}.md")));
        }
        self.root().join(R::KIND.dir()).join(format!("{id}.toml"))
    }

    /// A new record with a title (a fact's statement), its id made from
    /// it and unique; provenance `human`. A new thread gets the first
    /// color no other thread has.
    pub fn create_record<R: Stored>(&mut self, title: &str) -> Result<Slug> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid(format!("{} needs {}", a_kind(R::KIND), title_key(R::KIND))));
        }
        if R::KIND == RecordKind::Event {
            let kind = self.event_type_id();
            return self.create_entity(&kind, title);
        }
        let base = Slug::from_title(title).unwrap_or_else(|| Slug::new(R::KIND.key()).expect("valid"));
        let id = Slug::unique(base, |s| !self.record_id_free::<R>(s));
        let mut record = R::new(id.clone(), title);
        record.set_provenance(Provenance::Human);
        self.fill_in_new_record(&mut record);
        self.put_record(record)?;
        Ok(id)
    }

    /// Save a record edited by the writer: an `agent` record becomes
    /// `human`. Fails with [`crate::Error::ChangedOnDisk`] if its file
    /// changed since it was read (as for sheets). The id must exist.
    ///
    /// The record's `source_hashes` are kept as they are
    /// in memory: the writer's edits don't touch them
    /// (`docs/design/file-formats/story-records.md`, "Staleness").
    pub fn save_record<R: Stored>(&mut self, mut record: R) -> Result<()> {
        let id = record.id().clone();
        let current = self.record::<R>(&id).ok_or_else(|| no_record(R::KIND, &id))?;
        *record.source_hashes_mut() = current.source_hashes().clone();
        if same_value(current, &record) {
            return Ok(());
        }
        if record.title().trim().is_empty() {
            return Err(Error::Invalid(format!("{} needs {}", a_kind(R::KIND), title_key(R::KIND))));
        }
        if current.provenance() == Provenance::Agent && record.provenance() == Provenance::Agent {
            record.set_provenance(Provenance::Human);
        }
        self.check_record_on_disk::<R>(&id)?;
        self.put_record(record)?;
        Ok(())
    }

    /// Write a record as given (provenance kept), without the on-disk
    /// check: for "Keep mine" and for agent writes.
    pub fn overwrite_record<R: Stored>(&mut self, record: R) -> Result<()> {
        self.put_record(record).map(|_| ())
    }

    /// Re-read a record from disk (after "Reload").
    pub fn reload_record<R: Stored>(&mut self, id: &Slug) -> Result<()> {
        if R::KIND == RecordKind::Event {
            return self.reload_entity(id);
        }
        let path = self.record_path::<R>(id);
        let text = read_to_string(&path)?;
        let record = parse_record::<R>(&text, id).map_err(|e| Error::parse(&path, e))?;
        R::map_mut(&mut self.story).insert(id.clone(), record);
        self.problems.retain(|p| p.path != path);
        Ok(())
    }

    pub fn delete_record<R: Stored>(&mut self, id: &Slug) -> Result<()> {
        if R::KIND == RecordKind::Event {
            return self.delete_entity(id);
        }
        if self.record::<R>(id).is_none() {
            return Err(no_record(R::KIND, id));
        }
        let path = self.record_path::<R>(id);
        remove_file_if_exists(&path)?;
        R::map_mut(&mut self.story).remove(id);
        self.problems.retain(|p| p.path != path);
        Ok(())
    }

    /// Change a record's id and every reference to it
    /// (`docs/design/file-formats/story-records.md`, "Ids"). Returns how
    /// many files changed besides the record's own.
    pub fn change_record_id<R: Stored>(&mut self, id: &Slug, new_id: &Slug) -> Result<usize> {
        if R::KIND == RecordKind::Event {
            if id == new_id {
                return Ok(0);
            }
            let other_files = self.other_files_referencing_event(id);
            self.change_entity_id(id, new_id)?;
            return Ok(other_files);
        }
        let current = self.record::<R>(id).cloned().ok_or_else(|| no_record(R::KIND, id))?;
        if id == new_id {
            return Ok(0);
        }
        if !self.record_id_free::<R>(new_id) {
            return Err(Error::Invalid(format!("{} with the id {new_id} already exists", a_kind(R::KIND))));
        }
        let target = match R::KIND {
            RecordKind::Event => StoryTarget::Event(id.clone()),
            RecordKind::Fact => StoryTarget::Fact(id.clone()),
            RecordKind::Thread => StoryTarget::Thread(id.clone()),
        };
        let suggestions = self.retarget_story_suggestions::<R>(id, new_id)?;
        let mut plan = self.plan_retarget(&target, new_id);
        self.check_record_on_disk::<R>(id)?;
        self.check_retarget(&plan)?;

        // The record may refer to itself (an event that leads to itself).
        let mut record = plan.take_own::<R>(id).unwrap_or(current);
        record.set_id(new_id.clone());
        let old_path = self.record_path::<R>(id);
        self.put_record(record)?;
        R::map_mut(&mut self.story).remove(id);
        remove_file_if_exists(&old_path)?;
        self.problems.retain(|p| p.path != old_path);
        self.write_renamed_suggestions(suggestions)?;
        self.apply_retarget(plan)
    }

    /// Mark reviewed (`confirmed`), or any other provenance, without
    /// touching anything else.
    pub fn set_record_provenance<R: Stored>(&mut self, id: &Slug, provenance: Provenance) -> Result<()> {
        if R::KIND == RecordKind::Event {
            return self.set_entity_provenance(id, provenance);
        }
        let mut record = self.record::<R>(id).cloned().ok_or_else(|| no_record(R::KIND, id))?;
        if record.provenance() == provenance {
            return Ok(());
        }
        self.check_record_on_disk::<R>(id)?;
        record.set_provenance(provenance);
        self.put_record(record).map(|_| ())
    }

    /// What refers to a record, a document, an entity or a calendar, from
    /// story records, documents' `threads` and `time`, entities'
    /// `source_hashes` and dates, calendars' `epoch` and the manifest.
    /// One entry per field of each thing that refers to it. (A document's
    /// `pov` and entities' `ref` fields are [`Project::references_to`].)
    pub fn story_references_to(&self, target: &StoryTarget) -> Vec<StoryReference> {
        let id = target.id().clone();
        self.plan_retarget(target, &id).refs.into_iter().collect()
    }

    fn other_files_referencing_event(&self, id: &Slug) -> usize {
        use std::collections::BTreeSet;
        let mut files: BTreeSet<String> = BTreeSet::new();
        for r in self.references_to(id) {
            match r {
                entity::Reference::ScenePov(scene) | entity::Reference::SceneLocation(scene) => {
                    files.insert(format!("scene:{scene}"));
                }
                entity::Reference::EntityField { entity, .. } if &entity != id => {
                    files.insert(format!("entity:{entity}"));
                }
                entity::Reference::EntityField { .. } => {}
            }
        }
        for target in [StoryTarget::Entity(id.clone()), StoryTarget::Event(id.clone())] {
            for r in self.story_references_to(&target) {
                match r {
                    StoryReference::Event { event, .. } if &event != id => {
                        files.insert(format!("entity:{event}"));
                    }
                    StoryReference::Entity { entity, .. } if &entity != id => {
                        files.insert(format!("entity:{entity}"));
                    }
                    StoryReference::Fact { fact, .. } => {
                        files.insert(format!("fact:{fact}"));
                    }
                    StoryReference::Thread { thread, .. } => {
                        files.insert(format!("thread:{thread}"));
                    }
                    StoryReference::Issue { finding, .. } => {
                        files.insert(format!("issue:{finding}"));
                    }
                    StoryReference::Scene { scene, .. } => {
                        files.insert(format!("scene:{scene}"));
                    }
                    StoryReference::Section(sec) => {
                        files.insert(format!("section:{sec}"));
                    }
                    StoryReference::Calendar { calendar, .. } => {
                        files.insert(format!("calendar:{calendar}"));
                    }
                    StoryReference::Manifest => {
                        files.insert("manifest".into());
                    }
                    StoryReference::Event { .. } | StoryReference::Entity { .. } => {}
                }
            }
        }
        files.len()
    }

    /// Give a new record what it gets by default ([`Stored::on_create`]).
    pub(crate) fn fill_in_new_record<R: Stored>(&self, record: &mut R) {
        record.on_create(&self.story);
    }

    /// Whether a new record of this kind may take `id`: no record, and no
    /// file (one that didn't load, say), has it.
    pub(crate) fn record_id_free<R: Stored>(&self, id: &Slug) -> bool {
        if R::KIND == RecordKind::Event {
            return !self.entity_id_taken(id);
        }
        self.record::<R>(id).is_none() && !self.record_path::<R>(id).exists()
            && !self.record_target_reserved(id, false)
    }

    /// Fail with [`Error::ChangedOnDisk`] if a record's file no longer holds
    /// what was last read or written (compared by value, as `refresh`
    /// does). A missing saved record is a conflict.
    pub(crate) fn check_record_on_disk<R: Stored>(&self, id: &Slug) -> Result<()> {
        if R::KIND == RecordKind::Event {
            if self.entities.contains_key(id) {
                return self.check_entity_unchanged_on_disk(id);
            }
            return Ok(());
        }
        let Some(current) = self.record::<R>(id) else { return Ok(()) };
        let path = self.record_path::<R>(id);
        match read_if_exists(&path)? {
            Some(text) => match records::from_toml::<R>(&text) {
                Ok(disk) if same_value(&disk, current) => Ok(()),
                _ => Err(Error::ChangedOnDisk(path)),
            },
            None => Err(Error::ChangedOnDisk(path)),
        }
    }

    /// Write a record's file as given, provenance and hashes included, and
    /// keep it in memory. Returns the file's path.
    pub(crate) fn put_record<R: Stored>(&mut self, record: R) -> Result<PathBuf> {
        if R::KIND == RecordKind::Event {
            let value = serde_json::to_value(&record).map_err(|e| Error::serialize("event", e))?;
            let event: Event = serde_json::from_value(value).map_err(|e| Error::serialize("event", e))?;
            return self.put_event_entity(event);
        }
        let path = self.record_path::<R>(record.id());
        write_atomic(&path, records::to_toml(&record)?.as_bytes())?;
        self.problems.retain(|p| p.path != path);
        R::map_mut(&mut self.story).insert(record.id().clone(), record);
        Ok(path)
    }

    /// Persist an [`Event`] as a first-class Codex entity sheet (`codex/<plural>/<id>.md`).
    pub(crate) fn put_event_entity(&mut self, event: Event) -> Result<PathBuf> {
        let id = event.id.clone();
        if let Some(existing) = self.entities.get(&id).cloned() {
            let mut meta = existing.meta().clone();
            let prose = existing.prose().to_owned();
            let path = self.entity_path(&id).ok_or_else(|| no_record(RecordKind::Event, &id))?;
            apply_event_to_meta(&event, &mut meta);
            let mut updated = existing;
            updated.set_meta(meta)?;
            updated.set_prose(&prose);
            write_atomic(&path, updated.to_text().as_bytes())?;
            self.problems.retain(|p| p.path != path);
            let projected = event_from_entity(&updated);
            self.entities.insert(id.clone(), updated);
            self.story.events.insert(id, projected);
            self.rebuild_mentions();
            return Ok(path);
        }
        let kind = self.event_type_id();
        let plural = self
            .entity_type(&kind)
            .map(|ty| ty.plural.clone())
            .unwrap_or_else(|| Slug::new("events").expect("valid"));
        let mut meta = EntityMeta::new(id.clone(), kind, event.title.clone());
        apply_event_to_meta(&event, &mut meta);
        let entity = EntityFile::new(meta, "")?;
        let dir = self.root.join(entity::CODEX_DIR).join(plural.as_str());
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        let path = self.sheet_path(&plural, &id);
        write_atomic(&path, entity.to_text().as_bytes())?;
        self.problems.retain(|p| p.path != path);
        let projected = event_from_entity(&entity);
        self.entities.insert(id.clone(), entity);
        self.story.events.insert(id, projected);
        self.rebuild_mentions();
        Ok(path)
    }
}
