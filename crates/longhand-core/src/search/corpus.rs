//! What a search covers: the documents of a [`Scope`], in its order, each
//! with the pieces of text the writer wrote ([`Field`]s).
//!
//! - **Manuscript**: scenes in reading order (unplaced ones last), their
//!   Markdown body only (no frontmatter).
//! - **Story bible**: entity sheets by type and name (name, aliases, the
//!   type's text and list fields, prose), then events, facts and threads
//!   by title (titles, summaries, a fact's statement and its changes'
//!   beliefs and notes).
//! - **Everything**: both, then the notes in `notes/` (`.md` and `.txt`).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::entity::{EntityMeta, FieldKind};
use crate::story::{Event, Fact, Thread};
use crate::{Project, Slug};

/// The folder of the writer's free-form notes.
pub const NOTES_DIR: &str = "notes";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// Scenes, in reading order.
    #[default]
    Manuscript,
    /// Entity sheets and story records.
    Bible,
    /// Both, plus notes.
    Everything,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Self::Manuscript, Self::Bible, Self::Everything];

    pub fn key(self) -> &'static str {
        match self {
            Self::Manuscript => "manuscript",
            Self::Bible => "bible",
            Self::Everything => "everything",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Manuscript => "Manuscript",
            Self::Bible => "Story bible",
            Self::Everything => "Everything",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// A document a search can find text in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DocRef {
    Scene(Slug),
    Entity(Slug),
    Event(Slug),
    Fact(Slug),
    Thread(Slug),
    /// A note, by its path from the project root (`notes/ideas.md`).
    Note(String),
}

/// A piece of a document's text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    /// The Markdown body: a scene's, a sheet's, a note's.
    Prose,
    /// An entity's name.
    Name,
    /// An entity's alias, by index.
    Alias(usize),
    /// A `text` or `longtext` field of an entity's type, by key.
    Value(String),
    /// An item of a `list` field, by key and index.
    Item(String, usize),
    /// An event's or a thread's title.
    Title,
    /// An event's or a thread's summary.
    Summary,
    /// A fact's statement.
    Statement,
    /// A fact's change (by state and change index): what they believe.
    Belief(usize, usize),
    /// A fact's change: its note.
    ChangeNote(usize, usize),
}

impl Field {
    /// How a result row names it ("Aliases", "Summary"); empty for prose.
    pub fn label(&self) -> String {
        match self {
            Self::Prose => String::new(),
            Self::Name => "Name".into(),
            Self::Alias(_) => "Aliases".into(),
            Self::Value(key) | Self::Item(key, _) => humanize(key),
            Self::Title => "Title".into(),
            Self::Summary => "Summary".into(),
            Self::Statement => "Statement".into(),
            Self::Belief(..) => "Belief".into(),
            Self::ChangeNote(..) => "Note".into(),
        }
    }
}

/// `first_appearance` → `First appearance`, as the sheet labels a field.
fn humanize(key: &str) -> String {
    let words = key.replace(['_', '-'], " ");
    let mut chars = words.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A document and its text, as searched.
#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    pub target: DocRef,
    /// The scene's or record's title, the entity's name, the note's path.
    pub title: String,
    /// What results are grouped under: the chapter, the entity type, …
    pub group: String,
    /// Its pieces of text, in order.
    pub fields: Vec<(Field, String)>,
}

impl Doc {
    pub fn scene(id: Slug, title: impl Into<String>, group: impl Into<String>, prose: impl Into<String>) -> Self {
        Self {
            target: DocRef::Scene(id),
            title: title.into(),
            group: group.into(),
            fields: vec![(Field::Prose, prose.into())],
        }
    }

    /// An entity sheet with this metadata and prose (an open sheet's, not
    /// saved yet, or the project's). Its type gives the fields searched.
    pub fn entity(project: &Project, meta: &EntityMeta, prose: &str) -> Self {
        let ty = project.entity_type(&meta.kind);
        let mut fields = vec![(Field::Name, meta.name.clone())];
        fields.extend(meta.aliases.iter().enumerate().map(|(i, a)| (Field::Alias(i), a.clone())));
        for def in ty.map(|t| t.fields.as_slice()).unwrap_or_default() {
            match (def.kind, meta.extra.get(&def.key)) {
                (FieldKind::Text | FieldKind::Longtext, Some(serde_json::Value::String(text))) => {
                    fields.push((Field::Value(def.key.clone()), text.clone()));
                }
                (FieldKind::List, Some(serde_json::Value::Array(items))) => {
                    for (i, item) in items.iter().enumerate() {
                        if let serde_json::Value::String(text) = item {
                            fields.push((Field::Item(def.key.clone(), i), text.clone()));
                        }
                    }
                }
                (
                    FieldKind::Text
                    | FieldKind::Longtext
                    | FieldKind::List
                    | FieldKind::Number
                    | FieldKind::Enum
                    | FieldKind::Ref
                    | FieldKind::Date,
                    _,
                ) => {}
            }
        }
        fields.push((Field::Prose, prose.to_owned()));
        let group = ty.map_or_else(|| meta.kind.to_string(), |t| t.name.clone());
        Self { target: DocRef::Entity(meta.id.clone()), title: meta.name.clone(), group, fields }
    }

    pub fn event(event: &Event) -> Self {
        let fields = vec![(Field::Title, event.title.clone()), (Field::Summary, event.summary.clone())];
        Self { target: DocRef::Event(event.id.clone()), title: event.title.clone(), group: "Events".into(), fields }
    }

    pub fn fact(fact: &Fact) -> Self {
        let mut fields = vec![(Field::Statement, fact.statement.clone())];
        for (s, state) in fact.states.iter().enumerate() {
            for (c, change) in state.changes.iter().enumerate() {
                if let Some(belief) = &change.belief {
                    fields.push((Field::Belief(s, c), belief.clone()));
                }
                if let Some(note) = &change.note {
                    fields.push((Field::ChangeNote(s, c), note.clone()));
                }
            }
        }
        Self { target: DocRef::Fact(fact.id.clone()), title: fact.statement.clone(), group: "Facts".into(), fields }
    }

    pub fn thread(thread: &Thread) -> Self {
        let fields = vec![(Field::Title, thread.title.clone()), (Field::Summary, thread.summary.clone())];
        Self { target: DocRef::Thread(thread.id.clone()), title: thread.title.clone(), group: "Threads".into(), fields }
    }

    /// A field's text.
    pub fn text(&self, field: &Field) -> Option<&str> {
        self.fields.iter().find(|(f, _)| f == field).map(|(_, text)| text.as_str())
    }
}

/// The documents a search covers, in the scope's order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Corpus {
    pub docs: Vec<Doc>,
}

impl Corpus {
    /// The project's documents in `scope`, as last loaded or saved (notes
    /// read from disk).
    pub fn build(project: &Project, scope: Scope) -> Self {
        let mut docs = Vec::new();
        if matches!(scope, Scope::Manuscript | Scope::Everything) {
            manuscript(project, &mut docs);
        }
        if matches!(scope, Scope::Bible | Scope::Everything) {
            bible(project, &mut docs);
        }
        if scope == Scope::Everything {
            notes(project.root(), &mut docs);
        }
        Self { docs }
    }

    pub fn doc(&self, target: &DocRef) -> Option<&Doc> {
        self.docs.iter().find(|d| &d.target == target)
    }

    /// Put an open document's unsaved text in place of a field's. Returns
    /// whether the document and field are in the corpus.
    pub fn set_text(&mut self, target: &DocRef, field: &Field, text: impl Into<String>) -> bool {
        let slot = self
            .docs
            .iter_mut()
            .find(|d| &d.target == target)
            .and_then(|d| d.fields.iter_mut().find(|(f, _)| f == field));
        match slot {
            Some((_, old)) => {
                *old = text.into();
                true
            }
            None => false,
        }
    }

    /// Put `doc` (an open document as it is now) in place of the document
    /// with its target, keeping its place; nothing if that isn't in the
    /// corpus.
    pub fn replace_doc(&mut self, doc: Doc) {
        if let Some(slot) = self.docs.iter_mut().find(|d| d.target == doc.target) {
            *slot = doc;
        }
    }
}

fn manuscript(project: &Project, docs: &mut Vec<Doc>) {
    for chapter in &project.structure.chapters {
        for id in &chapter.scenes {
            if let Some(scene) = project.scene(id) {
                docs.push(Doc::scene(id.clone(), scene.meta().title.clone(), chapter.title.clone(), scene.prose()));
            }
        }
    }
    let mut unplaced: Vec<&Slug> = project.unplaced_scenes();
    unplaced.sort();
    for id in unplaced {
        if let Some(scene) = project.scene(id) {
            docs.push(Doc::scene(id.clone(), scene.meta().title.clone(), "Unplaced scenes", scene.prose()));
        }
    }
}

fn bible(project: &Project, docs: &mut Vec<Doc>) {
    for (kind, _) in project.entity_types() {
        for entity in project.entities_of(kind) {
            docs.push(Doc::entity(project, entity.meta(), entity.prose()));
        }
    }
    let by_title = |mut list: Vec<Doc>| {
        list.sort_by_key(|d| d.title.to_lowercase());
        list
    };
    docs.extend(by_title(project.records::<Event>().values().map(Doc::event).collect()));
    docs.extend(by_title(project.records::<Fact>().values().map(Doc::fact).collect()));
    docs.extend(by_title(project.records::<Thread>().values().map(Doc::thread).collect()));
}

/// Notes: `.md` and `.txt` files under `notes/`, at any depth, by path.
/// Hidden files and folders are skipped, and so is anything unreadable.
fn notes(root: &Path, docs: &mut Vec<Doc>) {
    let mut found = Vec::new();
    collect_notes(&root.join(NOTES_DIR), NOTES_DIR, &mut found);
    found.sort();
    for path in found {
        let Ok(text) = fs::read_to_string(root.join(&path)) else { continue };
        let title = path.strip_prefix("notes/").unwrap_or(&path).to_owned();
        docs.push(Doc { target: DocRef::Note(path), title, group: "Notes".into(), fields: vec![(Field::Prose, text)] });
    }
}

fn collect_notes(dir: &Path, relative: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let rel = format!("{relative}/{name}");
        if path.is_dir() {
            collect_notes(&path, &rel, out);
        } else if path.extension().is_some_and(|e| e == "md" || e == "txt") {
            out.push(rel);
        }
    }
}
