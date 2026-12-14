//! The project's story records: calendars, events, facts and threads
//! (`docs/design/file-formats/story-records.md`), the timeline and
//! knowledge built from them, and staleness.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{MANIFEST_FILE, Problem, files_with_extension, read_if_exists, remove_file_if_exists, write_toml};
use crate::entity::Provenance;
use crate::fsutil::{read_to_string, write_atomic};
use crate::story::calendar::{CALENDARS_DIR, Calendar, Calendars};
use crate::story::knowledge::{Knowledge, Order};
use crate::story::records::{self, Event, Fact, RecordKind, RecordRef, SourceHashes, StoryRecord, THREAD_COLORS, Thread};
use crate::story::stale::{StaleRecord, prose_hash, stale_sources};
use crate::story::time::{Span, TimeRef, TimeSpec};
use crate::story::timeline::{SceneTime, Timeline};
use crate::{Error, Project, Result, Slug};

mod ids;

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
    /// The problems [`Calendars::new`] found last time (in
    /// [`Project::problems`] too), to replace when the calendars change.
    pub(crate) calendar_problems: Vec<Problem>,
}

/// Where each kind of record is kept in a [`StoryStore`].
pub trait Stored: StoryRecord {
    #[doc(hidden)]
    fn map(store: &StoryStore) -> &BTreeMap<Slug, Self>;
    #[doc(hidden)]
    fn map_mut(store: &mut StoryStore) -> &mut BTreeMap<Slug, Self>;
    /// Fill in what a new record gets by default, given the others: a
    /// thread's color.
    #[doc(hidden)]
    fn on_create(&mut self, store: &StoryStore) {
        let _ = store;
    }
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
    /// The first color no thread has; when all are taken, they go round.
    fn on_create(&mut self, store: &StoryStore) {
        if self.color.is_some() {
            return;
        }
        let used = |c: &&str| store.threads.values().any(|t| t.color.as_deref() == Some(*c));
        let color = THREAD_COLORS.iter().find(|c| !used(c)).copied();
        let color = color.unwrap_or(THREAD_COLORS[store.threads.len() % THREAD_COLORS.len()]);
        self.color = Some(color.to_owned());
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
    /// Another calendar's `epoch`.
    Calendar { calendar: Slug, field: &'static str },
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
        self.root.join(CALENDARS_DIR).join(format!("{id}.toml"))
    }

    /// Save a calendar's text as typed, if it is a valid calendar (the
    /// error says what's wrong, and nothing is written). Creates the
    /// calendar if it doesn't exist.
    pub fn save_calendar_text(&mut self, id: &Slug, text: &str) -> Result<()> {
        Calendar::parse(text).map_err(|e| Error::Invalid(format!("calendar {id}: {e}")))?;
        if self.calendar_text(id) == Some(text) {
            return Ok(());
        }
        let path = self.calendar_path(id);
        write_atomic(&path, text.as_bytes())?;
        self.story.calendar_texts.insert(id.clone(), text.to_owned());
        self.problems.retain(|p| p.path != path);
        self.rebuild_calendars();
        Ok(())
    }

    /// A new calendar named `name`, made from a short template (twelve
    /// months of 30 days); returns its id.
    pub fn create_calendar(&mut self, name: &str) -> Result<Slug> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("a calendar needs a name".into()));
        }
        let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("calendar").expect("valid"));
        let id = Slug::unique(base, |s| self.calendar_id_taken(s));
        self.save_calendar_text(&id, &calendar_template(name))?;
        Ok(id)
    }

    pub fn delete_calendar(&mut self, id: &Slug) -> Result<()> {
        if !self.story.calendar_texts.contains_key(id) {
            return Err(no_calendar(id));
        }
        let path = self.calendar_path(id);
        remove_file_if_exists(&path)?;
        self.story.calendar_texts.remove(id);
        self.problems.retain(|p| p.path != path);
        self.rebuild_calendars();
        Ok(())
    }

    /// Rename a calendar's id, updating every `calendar` key and the
    /// manifest. Returns how many records changed (files: scenes, sheets,
    /// events, other calendars and the manifest).
    pub fn change_calendar_id(&mut self, id: &Slug, new_id: &Slug) -> Result<usize> {
        let text = self.story.calendar_texts.get(id).cloned().ok_or_else(|| no_calendar(id))?;
        if id == new_id {
            return Ok(0);
        }
        if self.calendar_id_taken(new_id) {
            return Err(Error::Invalid(format!("a calendar with the id {new_id} already exists")));
        }
        let target = StoryTarget::Calendar(id.clone());
        let mut plan = self.plan_retarget(&target, new_id);
        self.check_calendar_on_disk(id)?;
        self.check_retarget(&plan)?;

        // The calendar may refer to itself (a cycle, but kept as written).
        let own = plan.calendars.iter().position(|(c, _)| c == id).map(|i| plan.calendars.remove(i).1);
        let text = own.unwrap_or(text);
        let (old_path, new_path) = (self.calendar_path(id), self.calendar_path(new_id));
        write_atomic(&new_path, text.as_bytes())?;
        self.story.calendar_texts.remove(id);
        self.story.calendar_texts.insert(new_id.clone(), text);
        remove_file_if_exists(&old_path)?;
        self.problems.retain(|p| p.path != old_path);
        let changed = self.apply_retarget(plan);
        self.rebuild_calendars();
        changed
    }

    /// Set `[timeline] calendar` in `longhand.toml` (`None`: Gregorian).
    pub fn set_default_calendar(&mut self, id: Option<&Slug>) -> Result<()> {
        if let Some(id) = id
            && self.calendars().get(id).is_none()
        {
            return Err(no_calendar(id));
        }
        if self.manifest.timeline.calendar.as_ref() == id {
            return Ok(());
        }
        let mut manifest = self.manifest.clone();
        manifest.timeline.calendar = id.cloned();
        write_toml(&self.root.join(MANIFEST_FILE), &manifest, "manifest")?;
        self.manifest = manifest;
        self.rebuild_calendars();
        Ok(())
    }

    /// Whether a calendar (a project one or the built-in), or a calendar
    /// file, has this id.
    fn calendar_id_taken(&self, id: &Slug) -> bool {
        self.calendars().get(id).is_some()
            || self.story.calendar_texts.contains_key(id)
            || self.calendar_path(id).exists()
    }

    /// Fail if a calendar's file no longer holds what was last read or
    /// saved. A missing file is not a conflict.
    fn check_calendar_on_disk(&self, id: &Slug) -> Result<()> {
        let path = self.calendar_path(id);
        match read_if_exists(&path)? {
            Some(text) if Some(text.as_str()) != self.calendar_text(id) => Err(Error::ChangedOnDisk(path)),
            _ => Ok(()),
        }
    }

    /// Place the calendars in [`StoryStore::calendar_texts`] on the tick
    /// line again, with the manifest's default, and replace the problems
    /// found doing so.
    pub(super) fn rebuild_calendars(&mut self) {
        let parsed: BTreeMap<Slug, Calendar> = (self.story.calendar_texts.iter())
            .filter_map(|(id, text)| Some((id.clone(), Calendar::parse(text).ok()?)))
            .collect();
        let (calendars, found) = Calendars::new(self.manifest.timeline.calendar.as_ref(), parsed);
        self.story.calendars = calendars;
        let problems: Vec<Problem> = found
            .into_iter()
            .map(|(id, message)| {
                // A calendar that isn't a file (a missing default) is the
                // manifest's problem.
                let path = match self.story.calendar_texts.contains_key(&id) {
                    true => self.calendar_path(&id),
                    false => self.root.join(MANIFEST_FILE),
                };
                Problem { path, message }
            })
            .collect();
        let old = std::mem::replace(&mut self.story.calendar_problems, problems.clone());
        self.problems.retain(|p| !old.contains(p));
        self.problems.extend(problems);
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
    /// it and unique; provenance `human`. A new thread gets the first
    /// color no other thread has.
    pub fn create_record<R: Stored>(&mut self, title: &str) -> Result<Slug> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid(format!("{} needs {}", a_kind(R::KIND), title_key(R::KIND))));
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
        let path = self.record_path::<R>(id);
        let text = read_to_string(&path)?;
        let record = parse_record::<R>(&text, id).map_err(|e| Error::parse(&path, e))?;
        R::map_mut(&mut self.story).insert(id.clone(), record);
        self.problems.retain(|p| p.path != path);
        Ok(())
    }

    pub fn delete_record<R: Stored>(&mut self, id: &Slug) -> Result<()> {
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
        self.apply_retarget(plan)
    }

    /// Mark reviewed (`confirmed`), or any other provenance, without
    /// touching anything else.
    pub fn set_record_provenance<R: Stored>(&mut self, id: &Slug, provenance: Provenance) -> Result<()> {
        let mut record = self.record::<R>(id).cloned().ok_or_else(|| no_record(R::KIND, id))?;
        if record.provenance() == provenance {
            return Ok(());
        }
        self.check_record_on_disk::<R>(id)?;
        record.set_provenance(provenance);
        self.put_record(record).map(|_| ())
    }

    /// What refers to a record, a scene, an entity or a calendar, from
    /// story records, scenes' `threads` and `time`, entities'
    /// `source_hashes` and dates, calendars' `epoch` and the manifest.
    /// One entry per field of each thing that refers to it. (A scene's
    /// `pov` and entities' `ref` fields are [`Project::references_to`].)
    pub fn story_references_to(&self, target: &StoryTarget) -> Vec<StoryReference> {
        let id = target.id().clone();
        self.plan_retarget(target, &id).refs.into_iter().collect()
    }

    /// Give a new record what it gets by default ([`Stored::on_create`]).
    pub(crate) fn fill_in_new_record<R: Stored>(&self, record: &mut R) {
        record.on_create(&self.story);
    }

    /// Whether a new record of this kind may take `id`: no record, and no
    /// file (one that didn't load, say), has it.
    pub(crate) fn record_id_free<R: Stored>(&self, id: &Slug) -> bool {
        self.record::<R>(id).is_none() && !self.record_path::<R>(id).exists()
    }

    /// Fail with [`Error::ChangedOnDisk`] if a record's file no longer holds
    /// what was last read or written (compared by value, as `refresh`
    /// does). A missing file is not a conflict.
    pub(crate) fn check_record_on_disk<R: Stored>(&self, id: &Slug) -> Result<()> {
        let Some(current) = self.record::<R>(id) else { return Ok(()) };
        let path = self.record_path::<R>(id);
        match read_if_exists(&path)? {
            Some(text) => match records::from_toml::<R>(&text) {
                Ok(disk) if same_value(&disk, current) => Ok(()),
                _ => Err(Error::ChangedOnDisk(path)),
            },
            None => Ok(()),
        }
    }

    /// Write a record's file as given, provenance and hashes included, and
    /// keep it in memory. Returns the file's path.
    pub(crate) fn put_record<R: Stored>(&mut self, record: R) -> Result<PathBuf> {
        let path = self.record_path::<R>(record.id());
        write_atomic(&path, records::to_toml(&record)?.as_bytes())?;
        self.problems.retain(|p| p.path != path);
        R::map_mut(&mut self.story).insert(record.id().clone(), record);
        Ok(path)
    }

    // ---- Derived --------------------------------------------------------

    /// Every event's and scene's story time, in story order.
    pub fn timeline(&self) -> Timeline {
        let scenes: Vec<SceneTime<'_>> = (self.scenes.iter())
            .map(|(id, scene)| {
                let meta = scene.meta();
                SceneTime {
                    id,
                    title: &meta.title,
                    time: meta.time.as_ref(),
                    threads: &meta.threads,
                    pov: meta.pov.as_ref(),
                }
            })
            .collect();
        Timeline::build(&self.story.calendars, &self.story.events, &scenes, &self.reading_order())
    }

    /// Facts placed on the steps of an order.
    pub fn knowledge(&self, order: Order, timeline: &Timeline) -> Knowledge {
        Knowledge::build(order, timeline, &self.story.facts, &self.story.events, &self.reading_order())
    }

    /// Resolve a time as it would be in a record now (a relative time
    /// through the current timeline). Fails, in words, on a bad shape, an
    /// unknown calendar, a missing reference or one without a time, or a
    /// date the calendar doesn't have.
    pub fn resolve_time(&self, spec: &TimeSpec) -> std::result::Result<Span, String> {
        spec.check()?;
        if let Some(calendar) = &spec.calendar
            && self.calendars().get(calendar).is_none()
        {
            return Err(format!("there's no calendar {calendar}; the calendars are {}", self.calendar_list()));
        }
        let referenced = match spec.reference() {
            None => None,
            Some(reference) => {
                let (what, id, exists) = match &reference {
                    TimeRef::Event(id) => ("event", id, self.story.events.contains_key(id)),
                    TimeRef::Scene(id) => ("scene", id, self.scenes.contains_key(id)),
                };
                if !exists {
                    return Err(format!("the time is relative to the {what} {id}, which doesn't exist"));
                }
                let span = self.timeline().span(&reference);
                let span = span.ok_or_else(|| {
                    format!("the time is relative to the {what} {id}, which has no time (or one that doesn't resolve)")
                })?;
                Some(span)
            }
        };
        spec.resolve(&self.story.calendars, referenced.as_ref())
    }

    /// The calendars' ids for a message, the default first.
    pub(crate) fn calendar_list(&self) -> String {
        self.calendars().iter().map(|(id, _)| id.to_string()).collect::<Vec<_>>().join(", ")
    }

    /// The placed scenes that exist, in reading order.
    fn reading_order(&self) -> Vec<Slug> {
        self.structure.scenes().filter(|s| self.scenes.contains_key(*s)).cloned().collect()
    }

    // ---- Staleness ------------------------------------------------------

    /// The hash of a scene's prose as it is now ([`crate::story::stale::prose_hash`]).
    pub fn scene_hash(&self, scene: &Slug) -> Option<String> {
        self.scenes.get(scene).map(|s| prose_hash(s.prose()))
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

    /// Records whose `source_hashes` include a scene.
    pub fn based_on(&self, scene: &Slug) -> Vec<RecordRef> {
        self.all_source_hashes().filter(|(_, hashes)| hashes.contains_key(scene)).map(|(r, _)| r).collect()
    }

    /// Restamp a record's changed sources with their current hashes and
    /// drop the missing ones; provenance stays. Fails with
    /// [`Error::ChangedOnDisk`] if its file changed since it was read.
    pub fn mark_up_to_date(&mut self, record: &RecordRef) -> Result<()> {
        let hashes = self.source_hashes_of(record).ok_or_else(|| no_ref(record))?;
        let fresh: SourceHashes =
            hashes.keys().filter_map(|scene| Some((scene.clone(), self.scene_hash(scene)?))).collect();
        if &fresh == hashes {
            return Ok(());
        }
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
                Ok(())
            }
            RecordRef::Event(id) => self.restamp::<Event>(id, fresh),
            RecordRef::Fact(id) => self.restamp::<Fact>(id, fresh),
            RecordRef::Thread(id) => self.restamp::<Thread>(id, fresh),
        }
    }

    fn restamp<R: Stored>(&mut self, id: &Slug, hashes: SourceHashes) -> Result<()> {
        self.check_record_on_disk::<R>(id)?;
        let mut record = self.record::<R>(id).cloned().ok_or_else(|| no_record(R::KIND, id))?;
        *record.source_hashes_mut() = hashes;
        self.put_record(record).map(|_| ())
    }

    fn stale(&self, record: RecordRef, hashes: &SourceHashes) -> Option<StaleRecord> {
        let scenes = stale_sources(hashes, |scene| self.scene_hash(scene));
        (!scenes.is_empty()).then_some(StaleRecord { record, scenes })
    }

    fn source_hashes_of(&self, record: &RecordRef) -> Option<&SourceHashes> {
        Some(match record {
            RecordRef::Entity(id) => &self.entities.get(id)?.meta().source_hashes,
            RecordRef::Event(id) => &self.story.events.get(id)?.source_hashes,
            RecordRef::Fact(id) => &self.story.facts.get(id)?.source_hashes,
            RecordRef::Thread(id) => &self.story.threads.get(id)?.source_hashes,
        })
    }

    /// Every record that has source hashes, in [`RecordRef`] order.
    fn all_source_hashes(&self) -> impl Iterator<Item = (RecordRef, &SourceHashes)> {
        fn of<'a, R: StoryRecord>(
            map: &'a BTreeMap<Slug, R>,
            make: fn(Slug) -> RecordRef,
        ) -> impl Iterator<Item = (RecordRef, &'a SourceHashes)> {
            map.iter().map(move |(id, r)| (make(id.clone()), r.source_hashes()))
        }
        let entities = self.entities.iter().map(|(id, e)| (RecordRef::Entity(id.clone()), &e.meta().source_hashes));
        entities
            .chain(of(&self.story.events, RecordRef::Event))
            .chain(of(&self.story.facts, RecordRef::Fact))
            .chain(of(&self.story.threads, RecordRef::Thread))
            .filter(|(_, hashes)| !hashes.is_empty())
    }

    // ---- Loading --------------------------------------------------------

    /// Load calendar texts and every event, fact and thread. Calendars are
    /// placed on the tick line by [`Self::rebuild_calendars`] afterwards.
    pub(super) fn load_story(&mut self, problems: &mut Vec<Problem>) {
        for (id, path) in files_with_extension(&self.root.join(CALENDARS_DIR), "toml", problems) {
            let parsed = read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| Calendar::parse(&text).map(|_| text).map_err(|e| format!("calendar {id}: {e}")));
            match parsed {
                Ok(text) => {
                    self.story.calendar_texts.insert(id, text);
                }
                Err(message) => problems.push(Problem { path, message }),
            }
        }
        self.load_records::<Event>(problems);
        self.load_records::<Fact>(problems);
        self.load_records::<Thread>(problems);
    }

    fn load_records<R: Stored>(&mut self, problems: &mut Vec<Problem>) {
        let dir = self.root.join(R::KIND.dir());
        for (id, path) in files_with_extension(&dir, "toml", problems) {
            let parsed = read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| parse_record::<R>(&text, &id));
            match parsed {
                Ok(record) => {
                    R::map_mut(&mut self.story).insert(id, record);
                }
                Err(message) => problems.push(Problem { path, message }),
            }
        }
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

impl StoryTarget {
    pub fn id(&self) -> &Slug {
        match self {
            Self::Scene(id) | Self::Entity(id) | Self::Event(id) | Self::Fact(id) | Self::Thread(id) => id,
            Self::Calendar(id) => id,
        }
    }
}

/// A record file's text, parsed; its id must match the file name.
pub(crate) fn parse_record<R: StoryRecord>(text: &str, id: &Slug) -> std::result::Result<R, String> {
    let record: R = records::from_toml(text)?;
    if record.id() != id {
        return Err(format!("id {} doesn't match the file name; file skipped until they match", record.id()));
    }
    Ok(record)
}

/// Whether two values would write the same TOML.
pub(crate) fn same_value<T: serde::Serialize>(a: &T, b: &T) -> bool {
    match (toml::Value::try_from(a), toml::Value::try_from(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// "an event", "a fact", "a thread".
pub(crate) fn a_kind(kind: RecordKind) -> &'static str {
    match kind {
        RecordKind::Event => "an event",
        RecordKind::Fact => "a fact",
        RecordKind::Thread => "a thread",
    }
}

/// The key that holds a record's title: a fact's is its statement.
pub(crate) fn title_key(kind: RecordKind) -> &'static str {
    match kind {
        RecordKind::Fact => "statement",
        RecordKind::Event | RecordKind::Thread => "title",
    }
}

fn no_record(kind: RecordKind, id: &Slug) -> Error {
    Error::Invalid(format!("no {} {id}", kind.key()))
}

fn no_ref(record: &RecordRef) -> Error {
    match record {
        RecordRef::Entity(id) => Error::Invalid(format!("no entity {id}")),
        RecordRef::Event(id) => no_record(RecordKind::Event, id),
        RecordRef::Fact(id) => no_record(RecordKind::Fact, id),
        RecordRef::Thread(id) => no_record(RecordKind::Thread, id),
    }
}

fn no_calendar(id: &Slug) -> Error {
    Error::Invalid(format!("no calendar {id}"))
}

/// A new calendar's text: twelve months of 30 days.
fn calendar_template(name: &str) -> String {
    let mut text = format!("name = {}\nhours_per_day = 24\n", toml::Value::String(name.to_owned()));
    for month in 1..=12 {
        text.push_str(&format!("\n[[month]]\nname = \"Month {month}\"\ndays = 30\n"));
    }
    text
}

#[cfg(test)]
mod tests;
