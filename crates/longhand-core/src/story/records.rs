//! Events (`codex/events/<id>.toml`), facts (`codex/facts/<id>.toml`) and
//! threads (`threads/<id>.toml`): story records
//! (`docs/design/file-formats/story-records.md`).
//!
//! They share [`StoryRecord`], so the project stores, saves, renames and
//! deletes them in one way (`Project::records`, `Project::save_record`, …).

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::field_facts::FieldFactSource;
use super::structured::{FactSpan, FactStructure};
use super::time::TimeSpec;
use crate::Slug;
use crate::entity::Provenance;

mod format;
pub use format::{from_toml, to_toml};
#[cfg(test)]
use format::key_order;

pub const EVENTS_DIR: &str = "codex/events";
pub const FACTS_DIR: &str = "codex/facts";
pub const THREADS_DIR: &str = "threads";

/// Document IDs mapped to the prose hashes captured when deriving the
/// record. See [`super::stale::prose_hash`] for the stored format.
pub type SourceHashes = BTreeMap<Slug, String>;

/// The `who` of a fact's state that stands for the reader.
pub const READER: &str = "@reader";

/// Which kind of story record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecordKind {
    Event,
    Fact,
    Thread,
}

impl RecordKind {
    pub const ALL: [RecordKind; 3] = [RecordKind::Event, RecordKind::Fact, RecordKind::Thread];

    pub fn dir(self) -> &'static str {
        match self {
            Self::Event => EVENTS_DIR,
            Self::Fact => FACTS_DIR,
            Self::Thread => THREADS_DIR,
        }
    }

    /// `event`, `fact` or `thread` in suggestion targets and binder IDs.
    pub fn key(self) -> &'static str {
        match self {
            Self::Event => "event",
            Self::Fact => "fact",
            Self::Thread => "thread",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Event => "Event",
            Self::Fact => "Fact",
            Self::Thread => "Thread",
        }
    }
}

/// Any record that can become stale when its source documents change.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecordRef {
    Entity(Slug),
    Event(Slug),
    Fact(Slug),
    Thread(Slug),
}

impl RecordRef {
    pub fn story(kind: RecordKind, id: Slug) -> Self {
        match kind {
            RecordKind::Event => Self::Event(id),
            RecordKind::Fact => Self::Fact(id),
            RecordKind::Thread => Self::Thread(id),
        }
    }

    pub fn id(&self) -> &Slug {
        match self {
            Self::Entity(id) | Self::Event(id) | Self::Fact(id) | Self::Thread(id) => id,
        }
    }
}

/// What events, facts and threads have in common.
pub trait StoryRecord: Clone + Serialize + DeserializeOwned + std::fmt::Debug {
    const KIND: RecordKind;

    /// A new record, as created from the app or by an agent.
    fn new(id: Slug, title: &str) -> Self;
    fn id(&self) -> &Slug;
    fn set_id(&mut self, id: Slug);
    /// The title; a fact's statement.
    fn title(&self) -> &str;
    fn provenance(&self) -> Provenance;
    fn set_provenance(&mut self, provenance: Provenance);
    fn extra_mut(&mut self) -> &mut toml::Table;
    fn source_hashes(&self) -> &SourceHashes;
    fn source_hashes_mut(&mut self) -> &mut SourceHashes;
}

/// `codex/events/<id>.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: Slug,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<TimeSpec>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// Entity ids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub participants: Vec<Slug>,
    /// An entity id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Slug>,
    /// Threads the event belongs to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Slug>,
    /// IDs of the documents that depict this event.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depicted_in: Vec<Slug>,
    /// Events this one causes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leads_to: Vec<Slug>,
    #[serde(default)]
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_hashes: SourceHashes,
    /// Keys this version doesn't know, kept so they survive a save.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `codex/facts/<id>.toml`: one fact and how each character's relation to it
/// changes over the story.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub id: Slug,
    pub statement: String,
    #[serde(default = "yes")]
    pub truth: bool,
    /// Codex entry ids this fact is about (powers the Codex `Facts` field).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<Slug>,
    /// Optional Subject–Predicate–Object structure for viewpoint-projected facts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<FactStructure>,
    /// Optional link to a canonical Codex field value (or timed change).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<FieldFactSource>,
    /// Optional story-time validity span (`from` / `until`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid: Option<FactSpan>,
    #[serde(default)]
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_hashes: SourceHashes,
    #[serde(default, rename = "state", skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<CharacterStates>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Fact {
    /// The primary Codex entry this fact belongs to: the structured subject or
    /// field owner when present, otherwise the first entry listed in `subjects`.
    pub fn primary_subject(&self) -> Option<&Slug> {
        self.structure
            .as_ref()
            .map(|s| &s.subject)
            .or_else(|| self.field.as_ref().map(|f| &f.entity))
            .or_else(|| self.subjects.first())
    }
}

fn yes() -> bool {
    true
}

/// One `[[state]]` of a fact: a character's changes, in story order as
/// written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterStates {
    /// An entity id, or [`READER`].
    pub who: String,
    #[serde(default)]
    pub changes: Vec<Change>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// A change in a character's relation to a fact. Exactly one anchor
/// (`from = "start"`, `at_scene`, `at_event`, or `at_date`) is set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub state: KnowledgeState,
    /// `"start"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_scene: Option<Slug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_event: Option<Slug>,
    /// A calendar date (`Y`, `Y-MM`, `Y-MM-DD`, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_date: Option<String>,
    /// Optional calendar id for `at_date`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<Slug>,
    /// What they believe instead, or suspect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub belief: Option<String>,
    /// Who or what they learned it from: an entity id, or free text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// Where a change happens.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Anchor {
    Start,
    Scene(Slug),
    Event(Slug),
    Date { at: String, calendar: Option<Slug> },
}

impl Change {
    pub fn new(state: KnowledgeState, anchor: Anchor) -> Self {
        let mut change = Self {
            state,
            from: None,
            at_scene: None,
            at_event: None,
            at_date: None,
            calendar: None,
            belief: None,
            source: None,
            note: None,
            extra: toml::Table::new(),
        };
        change.set_anchor(anchor);
        change
    }

    /// The anchor, if exactly one is set (and `from` is `"start"`).
    pub fn anchor(&self) -> Option<Anchor> {
        match (self.from.as_deref(), &self.at_scene, &self.at_event, self.at_date.as_deref()) {
            (Some("start"), None, None, None) => Some(Anchor::Start),
            (None, Some(scene), None, None) => Some(Anchor::Scene(scene.clone())),
            (None, None, Some(event), None) => Some(Anchor::Event(event.clone())),
            (None, None, None, Some(at)) if !at.trim().is_empty() => {
                Some(Anchor::Date { at: at.to_owned(), calendar: self.calendar.clone() })
            }
            _ => None,
        }
    }

    pub fn set_anchor(&mut self, anchor: Anchor) {
        self.from = None;
        self.at_scene = None;
        self.at_event = None;
        self.at_date = None;
        self.calendar = None;
        match anchor {
            Anchor::Start => self.from = Some("start".into()),
            Anchor::Scene(scene) => self.at_scene = Some(scene),
            Anchor::Event(event) => self.at_event = Some(event),
            Anchor::Date { at, calendar } => {
                self.at_date = Some(at);
                self.calendar = calendar;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeState {
    #[default]
    Unaware,
    Suspects,
    Knows,
    BelievesFalse,
    Forgot,
}

impl KnowledgeState {
    pub const ALL: [KnowledgeState; 5] =
        [Self::Unaware, Self::Suspects, Self::Knows, Self::BelievesFalse, Self::Forgot];

    /// As written in files: `believes_false`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Unaware => "unaware",
            Self::Suspects => "suspects",
            Self::Knows => "knows",
            Self::BelievesFalse => "believes_false",
            Self::Forgot => "forgot",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unaware => "Unaware",
            Self::Suspects => "Suspects",
            Self::Knows => "Knows",
            Self::BelievesFalse => "Believes otherwise",
            Self::Forgot => "Forgot",
        }
    }
}

/// `threads/<id>.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thread {
    pub id: Slug,
    pub title: String,
    #[serde(default)]
    pub kind: ThreadKind,
    /// `thread-1` … `thread-8`, a key in the theme's palette.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
    /// Members in order (`docs/design/file-formats/story-records.md`, "Threads").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Slug>,
    #[serde(default)]
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_hashes: SourceHashes,
    #[serde(flatten)]
    pub extra: toml::Table,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThreadKind {
    Main,
    #[default]
    Subplot,
    Arc,
}

impl ThreadKind {
    pub const ALL: [ThreadKind; 3] = [Self::Main, Self::Subplot, Self::Arc];

    pub fn key(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Subplot => "subplot",
            Self::Arc => "arc",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Main => "Main plot",
            Self::Subplot => "Subplot",
            Self::Arc => "Arc",
        }
    }
}

/// The thread colors, keys in the theme's palette.
pub const THREAD_COLORS: [&str; 8] =
    ["thread-1", "thread-2", "thread-3", "thread-4", "thread-5", "thread-6", "thread-7", "thread-8"];

macro_rules! story_record {
    ($ty:ty, $kind:expr, $title:ident, |$id:ident, $t:ident| $new:expr) => {
        impl StoryRecord for $ty {
            const KIND: RecordKind = $kind;

            fn new($id: Slug, $t: &str) -> Self {
                $new
            }
            fn id(&self) -> &Slug {
                &self.id
            }
            fn set_id(&mut self, id: Slug) {
                self.id = id;
            }
            fn title(&self) -> &str {
                &self.$title
            }
            fn provenance(&self) -> Provenance {
                self.provenance
            }
            fn set_provenance(&mut self, provenance: Provenance) {
                self.provenance = provenance;
            }
            fn extra_mut(&mut self) -> &mut toml::Table {
                &mut self.extra
            }
            fn source_hashes(&self) -> &SourceHashes {
                &self.source_hashes
            }
            fn source_hashes_mut(&mut self) -> &mut SourceHashes {
                &mut self.source_hashes
            }
        }
    };
}

story_record!(Event, RecordKind::Event, title, |id, title| Event {
    id,
    title: title.to_owned(),
    time: None,
    summary: String::new(),
    participants: Vec::new(),
    location: None,
    threads: Vec::new(),
    depicted_in: Vec::new(),
    leads_to: Vec::new(),
    provenance: Provenance::Human,
    source_hashes: SourceHashes::new(),
    extra: toml::Table::new(),
});

story_record!(Fact, RecordKind::Fact, statement, |id, statement| Fact {
    id,
    statement: statement.to_owned(),
    truth: true,
    subjects: Vec::new(),
    structure: None,
    field: None,
    valid: None,
    provenance: Provenance::Human,
    source_hashes: SourceHashes::new(),
    states: Vec::new(),
    extra: toml::Table::new(),
});

story_record!(Thread, RecordKind::Thread, title, |id, title| Thread {
    id,
    title: title.to_owned(),
    kind: ThreadKind::default(),
    color: None,
    summary: String::new(),
    events: Vec::new(),
    provenance: Provenance::Human,
    source_hashes: SourceHashes::new(),
    extra: toml::Table::new(),
});

#[cfg(test)]
mod tests;
