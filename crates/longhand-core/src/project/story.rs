//! The project's story records: calendars, events, facts and threads
//! (`docs/design/file-formats/story-records.md`), the timeline and
//! knowledge built from them, and staleness.

use std::collections::BTreeMap;

use super::{MANIFEST_FILE, Problem, files_with_extension, read_if_exists, remove_file_if_exists};
use crate::fsutil::read_to_string;
use crate::story::calendar::{CALENDARS_DIR, Calendar, Calendars};
use crate::story::predicates::PredicateCatalog;
use crate::story::records::{self, Event, Fact, RecordKind, RecordRef, StoryRecord, THREAD_COLORS, Thread};
use crate::{Error, Project, Slug};

mod calendars;
pub(crate) mod events;
mod facts;
mod ids;
mod record_files;
mod staleness;
mod structured;
mod timeline;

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
    pub(crate) predicates: PredicateCatalog,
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
        let color = THREAD_COLORS.iter().find(|c| !used(c));
        let color = color.or_else(|| THREAD_COLORS.iter().cycle().nth(store.threads.len()));
        self.color = color.map(|c| (*c).to_owned());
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
    Section(Slug),
    /// An entity's `source_hashes`, or a `date` field's calendar.
    Entity { entity: Slug, field: String },
    /// Another calendar's `epoch`.
    Calendar { calendar: Slug, field: &'static str },
    /// A finding's `passages` or `records`.
    Finding { finding: Slug, field: &'static str },
    /// `[timeline] calendar` in `longhand.toml`.
    Manifest,
}

impl Project {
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
        self.rebuild_events();
        self.load_predicates(problems);
        self.load_records::<Fact>(problems);
        self.load_records::<Thread>(problems);
    }

    fn load_records<R: Stored + Send>(&mut self, problems: &mut Vec<Problem>) {
        let dir = self.root.join(R::KIND.dir());
        let files = files_with_extension(&dir, "toml", problems);
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get).min(8);
        if files.len() < 16 || threads <= 1 {
            for (id, path) in files {
                let parsed = read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| parse_record::<R>(&text, &id));
                match parsed {
                    Ok(record) => {
                        R::map_mut(&mut self.story).insert(id, record);
                    }
                    Err(message) => problems.push(Problem { path, message }),
                }
            }
            return;
        }
        let chunk_size = files.len().div_ceil(threads);
        let chunks: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = files
                .chunks(chunk_size)
                .map(|chunk| {
                    scope.spawn(move || {
                        let mut loaded = Vec::with_capacity(chunk.len());
                        let mut chunk_problems = Vec::new();
                        for (id, path) in chunk {
                            let parsed = read_to_string(path)
                                .map_err(|e| e.to_string())
                                .and_then(|text| parse_record::<R>(&text, id));
                            match parsed {
                                Ok(record) => loaded.push((id.clone(), record)),
                                Err(message) => chunk_problems.push(Problem { path: path.clone(), message }),
                            }
                        }
                        (loaded, chunk_problems)
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for (loaded, chunk_problems) in chunks {
            problems.extend(chunk_problems);
            for (id, record) in loaded {
                R::map_mut(&mut self.story).insert(id, record);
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
            Self::Scene(id)
            | Self::Entity(id)
            | Self::Event(id)
            | Self::Fact(id)
            | Self::Thread(id)
            | Self::Calendar(id) => id,
        }
    }
}

/// A record file's text, parsed; its id must match the file name.
pub(crate) fn parse_record<R: StoryRecord>(text: &str, id: &Slug) -> Result<R, String> {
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

#[cfg(test)]
mod tests;
