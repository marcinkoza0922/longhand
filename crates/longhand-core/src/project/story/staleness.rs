//! Staleness: which records were based on document prose that has changed
//! since, and marking them up to date.

use std::collections::BTreeMap;

use super::{Stored, no_record, no_ref};
use crate::fsutil::write_atomic;
use crate::story::records::{Event, Fact, RecordRef, SourceHashes, StoryRecord, Thread};
use crate::story::stale::{StaleRecord, prose_hash, stale_sources};
use crate::{Error, Project, Result, Slug};

impl Project {
    /// The hash of a document's prose as it is now ([`crate::story::stale::prose_hash`]).
    pub fn document_hash(&self, scene: &Slug) -> Option<String> {
        self.documents.get(scene).map(|s| prose_hash(s.prose()))
    }

    /// Every stale record (entities, events, facts, threads), in that
    /// order, each by id.
    pub fn stale_records(&self) -> Vec<StaleRecord> {
        self.all_source_hashes().filter_map(|(record, hashes)| self.stale(record, hashes)).collect()
    }

    /// Whether a record is stale, and why.
    pub fn staleness(&self, record: &RecordRef) -> Option<StaleRecord> {
        let hashes = self.source_hashes_of(record)?;
        self.stale(record.clone(), hashes)
    }

    /// Records whose `source_hashes` include a document.
    pub fn based_on(&self, scene: &Slug) -> Vec<RecordRef> {
        self.all_source_hashes().filter(|(_, hashes)| hashes.contains_key(scene)).map(|(r, _)| r).collect()
    }

    /// Explicitly link a fact to the current prose, or stop tracking that
    /// source. Never silently refresh a link that is already stale.
    pub fn track_fact_source(&mut self, fact: &Slug, scene: &Slug, track: bool) -> Result<()> {
        let record = RecordRef::Fact(fact.clone());
        let mut hashes = self.source_hashes_of(&record).ok_or_else(|| no_ref(&record))?.clone();
        if hashes.contains_key(scene) == track {
            return Ok(());
        }
        if track {
            self.check_source(scene)?;
            let hash = self.document_hash(scene).ok_or_else(|| super::super::no_document(scene))?;
            hashes.insert(scene.clone(), hash);
        } else {
            hashes.remove(scene);
        }
        self.set_source_hashes(&record, hashes)
    }

    /// A review must not certify a newer file or mistake a parse failure
    /// for a deletion while waiting for the folder watcher.
    fn check_source(&self, scene: &Slug) -> Result<()> {
        let path = self.document_path(scene);
        let disk = super::super::read_if_exists(&path)?;
        if disk != self.document(scene).map(crate::scene::DocumentFile::to_text) {
            return Err(Error::ChangedOnDisk(path));
        }
        Ok(())
    }

    /// Restamp a record's changed sources with their current hashes and
    /// drop the missing ones; provenance stays. Fails with
    /// [`Error::ChangedOnDisk`] if its file changed since it was read.
    pub fn mark_up_to_date(&mut self, record: &RecordRef) -> Result<()> {
        let hashes = self.source_hashes_of(record).ok_or_else(|| no_ref(record))?;
        for scene in hashes.keys() {
            self.check_source(scene)?;
        }
        let fresh: SourceHashes =
            hashes.keys().filter_map(|scene| Some((scene.clone(), self.document_hash(scene)?))).collect();
        if &fresh == hashes {
            return Ok(());
        }
        self.set_source_hashes(record, fresh)
    }

    /// Write which documents a record is based on, and nothing else of it.
    /// Fails with [`Error::ChangedOnDisk`] if its file changed since it was
    /// read.
    pub(crate) fn set_source_hashes(&mut self, record: &RecordRef, fresh: SourceHashes) -> Result<()> {
        match record {
            RecordRef::Entity(id) => {
                self.check_entity_unchanged_on_disk(id)?;
                let path = self.entity_path(id).ok_or_else(|| no_ref(record))?;
                let entity = self.entities.get_mut(id).expect("entity_path checked");
                let mut meta = entity.meta().clone();
                meta.source_hashes = fresh;
                let mut updated = entity.clone();
                updated.set_meta(meta)?;
                write_atomic(&path, updated.to_text().as_bytes())?;
                *entity = updated;
                self.rebuild_events();
                Ok(())
            }
            RecordRef::Event(id) => self.restamp::<Event>(id, fresh),
            RecordRef::Fact(id) => self.restamp::<Fact>(id, fresh),
            RecordRef::Thread(id) => self.restamp::<Thread>(id, fresh),
        }
    }

    fn restamp<R: Stored>(&mut self, id: &Slug, hashes: SourceHashes) -> Result<()> {
        self.check_record_on_disk::<R>(id)?;
        // Restamping must never recreate a file deleted during review.
        let path = self.record_path::<R>(id);
        if !path.is_file() {
            return Err(Error::ChangedOnDisk(path));
        }
        let mut record = self.record::<R>(id).cloned().ok_or_else(|| no_record(R::KIND, id))?;
        *record.source_hashes_mut() = hashes;
        self.put_record(record).map(|_| ())
    }

    fn stale(&self, record: RecordRef, hashes: &SourceHashes) -> Option<StaleRecord> {
        let scenes = stale_sources(hashes, |scene| self.document_hash(scene));
        (!scenes.is_empty()).then_some(StaleRecord { record, scenes })
    }

    pub fn source_hashes_of(&self, record: &RecordRef) -> Option<&SourceHashes> {
        Some(match record {
            RecordRef::Entity(id) => &self.entities.get(id)?.meta().source_hashes,
            RecordRef::Event(id) => &self.story.events.get(id)?.source_hashes,
            RecordRef::Fact(id) => &self.story.facts.get(id)?.source_hashes,
            RecordRef::Thread(id) => &self.story.threads.get(id)?.source_hashes,
        })
    }

    /// Every record that has source hashes, in [`RecordRef`] order.
    fn all_source_hashes(&self) -> impl Iterator<Item = (RecordRef, &SourceHashes)> {
        fn of<R: StoryRecord>(
            map: &BTreeMap<Slug, R>,
            make: fn(Slug) -> RecordRef,
        ) -> impl Iterator<Item = (RecordRef, &SourceHashes)> {
            map.iter().map(move |(id, r)| (make(id.clone()), r.source_hashes()))
        }
        let entities = self.entities.iter().map(|(id, e)| (RecordRef::Entity(id.clone()), &e.meta().source_hashes));
        entities
            .chain(of(&self.story.facts, RecordRef::Fact))
            .chain(of(&self.story.threads, RecordRef::Thread))
            .filter(|(_, hashes)| !hashes.is_empty())
    }
}
