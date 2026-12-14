//! The project's story records: calendars, events, facts and threads
//! (`docs/design.md` §3, "Story records in the app"), the timeline and
//! knowledge built from them, and staleness.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::entity::Provenance;
use crate::story::calendar::Calendars;
use crate::story::knowledge::{Knowledge, Order};
use crate::story::records::{Event, Fact, RecordRef, StoryRecord, Thread};
use crate::story::stale::StaleRecord;
use crate::story::time::{Span, TimeSpec};
use crate::story::timeline::Timeline;
use crate::{Project, Result, Slug};

/// The story records in memory. Each map holds what was last loaded or
/// saved; a file that didn't parse has no entry (and is a problem).
#[derive(Debug, Default)]
pub struct StoryStore {
    pub(crate) calendars: Calendars,
    /// Each calendar file's text, as last read or saved (calendars are
    /// saved as the writer typed them).
    pub(crate) calendar_texts: BTreeMap<Slug, String>,
    pub(crate) events: BTreeMap<Slug, Event>,
    pub(crate) facts: BTreeMap<Slug, Fact>,
    pub(crate) threads: BTreeMap<Slug, Thread>,
}

/// Where each kind of record is kept in a [`StoryStore`].
pub trait Stored: StoryRecord {
    #[doc(hidden)]
    fn map(store: &StoryStore) -> &BTreeMap<Slug, Self>;
    #[doc(hidden)]
    fn map_mut(store: &mut StoryStore) -> &mut BTreeMap<Slug, Self>;
}

impl Stored for Event {
    fn map(store: &StoryStore) -> &BTreeMap<Slug, Self> {
        &store.events
    }
    fn map_mut(store: &mut StoryStore) -> &mut BTreeMap<Slug, Self> {
        &mut store.events
    }
}

impl Stored for Fact {
    fn map(store: &StoryStore) -> &BTreeMap<Slug, Self> {
        &store.facts
    }
    fn map_mut(store: &mut StoryStore) -> &mut BTreeMap<Slug, Self> {
        &mut store.facts
    }
}

impl Stored for Thread {
    fn map(store: &StoryStore) -> &BTreeMap<Slug, Self> {
        &store.threads
    }
    fn map_mut(store: &mut StoryStore) -> &mut BTreeMap<Slug, Self> {
        &mut store.threads
    }
}

/// Something that refers to a story record or a scene from a story
/// record, for "what refers to it" and for counting references left by a
/// delete.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum StoryReference {
    /// An event field (`participants`, `location`, `threads`,
    /// `depicted_in`, `leads_to`, `time`, `source_hashes`).
    Event { event: Slug, field: &'static str },
    /// A fact's change (`who`, `source`, `at_scene`, `at_event`) or
    /// `source_hashes`.
    Fact { fact: Slug, field: &'static str },
    /// A thread's `events` or `source_hashes`.
    Thread { thread: Slug, field: &'static str },
    /// A scene's `threads` or `time`.
    Scene { scene: Slug, field: &'static str },
    /// An entity's `source_hashes`, or a `date` field's calendar.
    Entity { entity: Slug, field: String },
    /// `[timeline] calendar` in `longhand.toml`.
    Manifest,
}

impl Project {
    // ---- Calendars ------------------------------------------------------

    /// Every calendar (the built-in `gregorian` among them unless the
    /// project replaces it), placed on the tick line.
    pub fn calendars(&self) -> &Calendars {
        &self.story.calendars
    }

    /// A project calendar's file text, as last read or saved. `None` for
    /// the built-in Gregorian (unless the project has its own file).
    pub fn calendar_text(&self, id: &Slug) -> Option<&str> {
        self.story.calendar_texts.get(id).map(String::as_str)
    }

    pub fn calendar_path(&self, id: &Slug) -> PathBuf {
        let _ = id;
        todo!("milestone 6: Project::calendar_path")
    }

    /// Save a calendar's text as typed, if it is a valid calendar (the
    /// error says what's wrong, and nothing is written). Creates the
    /// calendar if it doesn't exist.
    pub fn save_calendar_text(&mut self, id: &Slug, text: &str) -> Result<()> {
        let _ = (id, text);
        todo!("milestone 6: Project::save_calendar_text")
    }

    /// A new calendar named `name`, made from a short template (twelve
    /// months of 30 days); returns its id.
    pub fn create_calendar(&mut self, name: &str) -> Result<Slug> {
        let _ = name;
        todo!("milestone 6: Project::create_calendar")
    }

    pub fn delete_calendar(&mut self, id: &Slug) -> Result<()> {
        let _ = id;
        todo!("milestone 6: Project::delete_calendar")
    }

    /// Rename a calendar's id, updating every `calendar` key and the
    /// manifest. Returns how many records changed.
    pub fn change_calendar_id(&mut self, id: &Slug, new_id: &Slug) -> Result<usize> {
        let _ = (id, new_id);
        todo!("milestone 6: Project::change_calendar_id")
    }

    /// Set `[timeline] calendar` in `longhand.toml` (`None`: Gregorian).
    pub fn set_default_calendar(&mut self, id: Option<&Slug>) -> Result<()> {
        let _ = id;
        todo!("milestone 6: Project::set_default_calendar")
    }

    // ---- Events, facts and threads ----------------------------------------

    /// Every record of a kind, by id.
    pub fn records<R: Stored>(&self) -> &BTreeMap<Slug, R> {
        R::map(&self.story)
    }

    pub fn record<R: Stored>(&self, id: &Slug) -> Option<&R> {
        R::map(&self.story).get(id)
    }

    /// The record's file: `<kind dir>/<id>.toml`.
    pub fn record_path<R: Stored>(&self, id: &Slug) -> PathBuf {
        self.root().join(R::KIND.dir()).join(format!("{id}.toml"))
    }

    /// A new record with a title (a fact's statement), its id made from
    /// it and unique; provenance `human`.
    pub fn create_record<R: Stored>(&mut self, title: &str) -> Result<Slug> {
        let _ = title;
        todo!("milestone 6: Project::create_record")
    }

    /// Save a record edited by the writer: an `agent` record becomes
    /// `human`. Fails with [`crate::Error::ChangedOnDisk`] if its file
    /// changed since it was read (as for sheets). The id must exist.
    pub fn save_record<R: Stored>(&mut self, record: R) -> Result<()> {
        let _ = record;
        todo!("milestone 6: Project::save_record")
    }

    /// Write a record as given (provenance kept), without the on-disk
    /// check: for "Keep mine" and for agent writes.
    pub fn overwrite_record<R: Stored>(&mut self, record: R) -> Result<()> {
        let _ = record;
        todo!("milestone 6: Project::overwrite_record")
    }

    /// Re-read a record from disk (after "Reload").
    pub fn reload_record<R: Stored>(&mut self, id: &Slug) -> Result<()> {
        let _ = id;
        todo!("milestone 6: Project::reload_record")
    }

    pub fn delete_record<R: Stored>(&mut self, id: &Slug) -> Result<()> {
        let _ = id;
        todo!("milestone 6: Project::delete_record")
    }

    /// Change a record's id and every reference to it
    /// (`docs/design.md` §3, "Ids"). Returns how many files changed.
    pub fn change_record_id<R: Stored>(&mut self, id: &Slug, new_id: &Slug) -> Result<usize> {
        let _ = (id, new_id);
        todo!("milestone 6: Project::change_record_id")
    }

    /// Mark reviewed (`confirmed`), or any other provenance, without
    /// touching anything else.
    pub fn set_record_provenance<R: Stored>(&mut self, id: &Slug, provenance: Provenance) -> Result<()> {
        let _ = (id, provenance);
        todo!("milestone 6: Project::set_record_provenance")
    }

    /// What refers to a record, a scene, an entity or a calendar, from
    /// story records, scenes' `threads` and `time`, and the manifest.
    pub fn story_references_to(&self, target: &StoryTarget) -> Vec<StoryReference> {
        let _ = target;
        todo!("milestone 6: Project::story_references_to")
    }

    // ---- Derived --------------------------------------------------------

    /// Every event's and scene's story time, in story order.
    pub fn timeline(&self) -> Timeline {
        todo!("milestone 6: Project::timeline")
    }

    /// Facts placed on the steps of an order.
    pub fn knowledge(&self, order: Order, timeline: &Timeline) -> Knowledge {
        let _ = (order, timeline);
        todo!("milestone 6: Project::knowledge")
    }

    /// Resolve a time as it would be in a record now (a relative time
    /// through the current timeline).
    pub fn resolve_time(&self, spec: &TimeSpec) -> std::result::Result<Span, String> {
        let _ = spec;
        todo!("milestone 6: Project::resolve_time")
    }

    // ---- Staleness ------------------------------------------------------

    /// The hash of a scene's prose as it is now ([`crate::story::stale::prose_hash`]).
    pub fn scene_hash(&self, scene: &Slug) -> Option<String> {
        let _ = scene;
        todo!("milestone 6: Project::scene_hash")
    }

    /// Every stale record (entities, events, facts, threads).
    pub fn stale_records(&self) -> Vec<StaleRecord> {
        todo!("milestone 6: Project::stale_records")
    }

    /// Whether a record is stale, and why.
    pub fn staleness(&self, record: &RecordRef) -> Option<StaleRecord> {
        let _ = record;
        todo!("milestone 6: Project::staleness")
    }

    /// Records whose `source_hashes` include a scene.
    pub fn based_on(&self, scene: &Slug) -> Vec<RecordRef> {
        let _ = scene;
        todo!("milestone 6: Project::based_on")
    }

    /// Restamp a record's changed sources with their current hashes and
    /// drop the missing ones; provenance stays.
    pub fn mark_up_to_date(&mut self, record: &RecordRef) -> Result<()> {
        let _ = record;
        todo!("milestone 6: Project::mark_up_to_date")
    }
}

/// What [`Project::story_references_to`] looks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoryTarget {
    Scene(Slug),
    Entity(Slug),
    Event(Slug),
    Fact(Slug),
    Thread(Slug),
    Calendar(Slug),
}
