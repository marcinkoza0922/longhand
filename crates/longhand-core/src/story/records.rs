//! Events (`timeline/events/<id>.toml`), facts (`knowledge/<id>.toml`) and
//! threads (`threads/<id>.toml`): the story records besides the bible
//! (`docs/design/file-formats/story-records.md`).
//!
//! They share [`StoryRecord`], so the project stores, saves, renames and
//! deletes them in one way (`Project::records`, `Project::save_record`, …).

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::time::TimeSpec;
use crate::Slug;
use crate::entity::Provenance;

pub const EVENTS_DIR: &str = "timeline/events";
pub const FACTS_DIR: &str = "knowledge";
pub const THREADS_DIR: &str = "threads";

/// `source_hashes`: scene id → `"b3:"` and 16 hex digits of the BLAKE3 hash
/// of the scene's prose when the record was derived from it.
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

    /// `event`, `fact`, `thread`: in proposals' targets and binder ids.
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

/// Any record that can be derived from scenes, and so be stale.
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
    fn source_hashes(&self) -> &SourceHashes;
    fn source_hashes_mut(&mut self) -> &mut SourceHashes;
}

/// `timeline/events/<id>.toml`.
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
    /// Scenes that show this event on the page.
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

/// `knowledge/<id>.toml`: one fact and how each character's relation to it
/// changes over the story.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub id: Slug,
    pub statement: String,
    #[serde(default = "yes")]
    pub truth: bool,
    #[serde(default)]
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_hashes: SourceHashes,
    #[serde(default, rename = "state", skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<CharacterStates>,
    #[serde(flatten)]
    pub extra: toml::Table,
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
/// (`from = "start"`, `at_scene` or `at_event`) is set.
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
}

impl Change {
    pub fn new(state: KnowledgeState, anchor: Anchor) -> Self {
        let mut change = Self {
            state,
            from: None,
            at_scene: None,
            at_event: None,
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
        match (self.from.as_deref(), &self.at_scene, &self.at_event) {
            (Some("start"), None, None) => Some(Anchor::Start),
            (None, Some(scene), None) => Some(Anchor::Scene(scene.clone())),
            (None, None, Some(event)) => Some(Anchor::Event(event.clone())),
            _ => None,
        }
    }

    pub fn set_anchor(&mut self, anchor: Anchor) {
        self.from = None;
        self.at_scene = None;
        self.at_event = None;
        match anchor {
            Anchor::Start => self.from = Some("start".into()),
            Anchor::Scene(scene) => self.at_scene = Some(scene),
            Anchor::Event(event) => self.at_event = Some(event),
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

/// A record's file text, as Longhand writes it: `time` and `source_hashes`
/// as inline tables, as in `docs/design/file-formats/story-records.md`.
pub fn to_toml<R: StoryRecord>(record: &R) -> crate::Result<String> {
    use toml_edit::{DocumentMut, Item, Value};
    let what = R::KIND.key();
    // `toml` writes keys in the struct's order, but tables after the
    // values; `toml_edit` makes `time`, `source_hashes` and each fact
    // change inline and puts them back in their place.
    let text = toml::to_string(record).map_err(|e| crate::Error::serialize(what, e))?;
    let mut doc: DocumentMut = text.parse().map_err(|e| crate::Error::serialize(what, e))?;
    let table = doc.as_table_mut();
    for key in ["time", "source_hashes"] {
        if let Some(item) = table.get_mut(key) {
            make_inline(item);
        }
        if let Some(mut key) = table.key_mut(key) {
            key.fmt();
        }
    }
    // A table nested in `time` (`after`) came after its values.
    if let Some(Value::InlineTable(time)) = table.get_mut("time").and_then(Item::as_value_mut) {
        let place = |key: &str| TIME_KEYS.iter().position(|k| *k == key).unwrap_or(TIME_KEYS.len());
        time.sort_values_by(|a, _, b, _| place(a.get()).cmp(&place(b.get())));
        time.fmt();
    }
    if let Some(states) = table.get_mut("state").and_then(Item::as_array_of_tables_mut) {
        for state in states.iter_mut() {
            let Some(item) = state.get_mut("changes") else { continue };
            make_inline(item);
            if let Some(mut key) = state.key_mut("changes") {
                key.fmt();
            }
            let Some(item) = state.get_mut("changes") else { continue };
            if let Some(changes) = item.as_array_mut() {
                let many = changes.len() > 1;
                for change in changes.iter_mut() {
                    if let Value::InlineTable(t) = change {
                        t.fmt();
                    }
                    change.decor_mut().set_prefix(if many { "\n  " } else { " " });
                    change.decor_mut().set_suffix("");
                }
                changes.set_trailing_comma(many);
                changes.set_trailing(if many { "\n" } else { " " });
            }
        }
    }
    let order = key_order(R::KIND);
    let place = |key: &str| order.iter().position(|k| *k == key).unwrap_or(order.len());
    table.sort_values_by(|a, _, b, _| place(a.get()).cmp(&place(b.get())));
    Ok(doc.to_string())
}

/// An item as an inline value: a table as an inline table, an array of
/// tables as an array of inline tables.
fn make_inline(item: &mut toml_edit::Item) {
    item.make_value();
    if let Some(toml_edit::Value::InlineTable(t)) = item.as_value_mut() {
        t.fmt();
    }
}

/// The keys of a time, in [`TimeSpec`]'s order.
const TIME_KEYS: &[&str] = &["at", "from", "to", "after", "before", "calendar", "label"];

/// The keys of a kind's file in the order its struct has them (unknown
/// keys follow).
fn key_order(kind: RecordKind) -> &'static [&'static str] {
    match kind {
        RecordKind::Event => &[
            "id",
            "title",
            "time",
            "summary",
            "participants",
            "location",
            "threads",
            "depicted_in",
            "leads_to",
            "provenance",
            "source_hashes",
        ],
        RecordKind::Fact => &["id", "statement", "truth", "provenance", "source_hashes", "state"],
        RecordKind::Thread => &["id", "title", "kind", "color", "summary", "events", "provenance", "source_hashes"],
    }
}

/// Parse a record file; the error says what's wrong. The id must match
/// the file name (checked by the caller).
pub fn from_toml<R: StoryRecord>(text: &str) -> Result<R, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
