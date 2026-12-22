//! What a search covers: the documents of a [`Scope`], in its order, each
//! with the pieces of text the writer wrote ([`Field`]s).
//!
//! - **Manuscript**: scenes in reading order (unplaced ones last), their
//!   Markdown body only (no frontmatter).
//! - **Codex**: entity sheets by type and name (name, aliases, the
//!   type's text and list fields, prose), then events, facts and threads
//!   by title (titles, summaries, a fact's statement and its changes'
//!   beliefs and notes).
//! - **Everything**: both, then notes and saved editorial guidance.
//! - **Editorial**: the writer's text in the three guides.
//! - **Planning fields**: the labels and displayed answers on sections and scenes.

use serde::{Deserialize, Serialize};

use crate::editorial::Guide;
use crate::entity::{EntityMeta, EntityType, FieldKind};
use crate::note::{NoteMeta, NotePath};
use crate::story::{Event, Fact, Thread};
use crate::{Project, Slug};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// Scenes, in reading order.
    #[default]
    Manuscript,
    /// Entity sheets and story records.
    Codex,
    /// Both, plus notes and editorial guidance.
    Everything,
    Planning,
    Editorial,
}

impl Scope {
    pub const ALL: [Scope; 5] = [Self::Manuscript, Self::Codex, Self::Everything, Self::Planning, Self::Editorial];

    pub fn key(self) -> &'static str {
        match self {
            Self::Manuscript => "manuscript",
            Self::Codex => "codex",
            Self::Everything => "everything",
            Self::Planning => "planning",
            Self::Editorial => "editorial",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Manuscript => "Manuscript",
            Self::Codex => "Codex",
            Self::Everything => "Everything",
            Self::Planning => "Planning fields",
            Self::Editorial => "Editorial",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// Multi-select search areas for Find and Replace in the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchIn {
    pub manuscript: bool,
    pub codex: bool,
    pub notes: bool,
}

impl Default for SearchIn {
    fn default() -> Self {
        Self { manuscript: true, codex: false, notes: false }
    }
}

impl SearchIn {
    pub const ALL: Self = Self { manuscript: true, codex: true, notes: true };

    pub fn is_empty(self) -> bool {
        !self.manuscript && !self.codex && !self.notes
    }
}

/// A document a search can find text in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DocRef {
    Scene(Slug),
    Section(Slug),
    Entity(Slug),
    Event(Slug),
    Fact(Slug),
    Thread(Slug),
    /// A note, by its path from the project root (`notes/ideas.md`).
    Note(String),
    /// A note folder, by its path from the project root (`notes/old`).
    NoteFolder(String),
    /// Saved guidance is searchable but never a replace target.
    Guide(Guide),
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
    /// A text field on an entry or a displayed planning field, by key.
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
        let ty = project.resolved_entity_type(&meta.kind);
        Self::entity_with_type(ty.as_ref(), meta, prose)
    }

    fn entity_with_type(ty: Option<&EntityType>, meta: &EntityMeta, prose: &str) -> Self {
        let mut fields = vec![(Field::Name, meta.name.clone())];
        fields.extend(sheet_fields(ty, meta));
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

    /// A note with this prose and, if it has a template, these fields (an
    /// open note's, not saved yet, or the project's).
    pub fn note(project: &Project, path: &NotePath, meta: Option<&NoteMeta>, prose: &str) -> Self {
        let mut fields = vec![(Field::Name, path.name().to_owned())];
        if let Some(meta) = meta {
            let ty = meta.kind().and_then(|kind| project.resolved_entity_type(&kind));
            fields.extend(sheet_fields(ty.as_ref(), &meta.as_entity(path.name())));
        }
        fields.push((Field::Prose, prose.to_owned()));
        Self { target: DocRef::Note(path.to_project()), title: path.to_string(), group: "Notes".into(), fields }
    }

    pub fn note_folder(path: &NotePath) -> Self {
        Self {
            target: DocRef::NoteFolder(path.to_project()),
            title: path.to_string(),
            group: "Notes".into(),
            fields: vec![(Field::Name, path.file_name().to_owned())],
        }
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
    /// The project's documents in the selected multi-select areas, as last loaded or saved.
    /// Includes file and folder names (scenes, sections, notes, note folders) and Codex items,
    /// exempting hardcoded Codex categories.
    pub fn build_in(project: &Project, areas: SearchIn) -> Self {
        let mut docs = Vec::new();
        if areas.manuscript {
            manuscript_with_titles(project, &mut docs);
        }
        if areas.codex {
            codex(project, &mut docs);
        }
        if areas.notes {
            docs.extend(project.note_folders().into_iter().map(Doc::note_folder));
            docs.extend(project.notes().map(|(path, note)| Doc::note(project, path, note.meta(), note.prose())));
        }
        Self { docs }
    }

    /// The project's documents in `scope`, as last loaded or saved.
    pub fn build(project: &Project, scope: Scope) -> Self {
        let mut docs = Vec::new();
        if matches!(scope, Scope::Manuscript | Scope::Everything | Scope::Planning) {
            manuscript(project, &mut docs, scope == Scope::Planning);
        }
        if matches!(scope, Scope::Codex | Scope::Everything) {
            codex(project, &mut docs);
        }
        if scope == Scope::Everything {
            docs.extend(project.notes().map(|(path, note)| Doc::note(project, path, note.meta(), note.prose())));
        }
        if matches!(scope, Scope::Everything | Scope::Editorial) {
            for (guide, title) in [
                (Guide::Style, "Style sheet"),
                (Guide::Standing, "Standing instructions"),
                (Guide::Agents, "Agent instructions"),
            ] {
                // Optional guides are independent. An unreadable file should
                // not block the rest of a search or create a blank guide.
                if let Ok(Some(text)) = guide.read(project.root()) {
                    docs.push(Doc {
                        target: DocRef::Guide(guide),
                        title: title.into(),
                        group: "Editorial · Read only in search".into(),
                        fields: vec![(Field::Prose, text)],
                    });
                }
            }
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

fn manuscript_with_titles(project: &Project, docs: &mut Vec<Doc>) {
    let scene_doc = |id: &Slug, group: &str| {
        let scene = project.scene(id)?;
        let title = scene.meta().title.clone();
        Some(Doc {
            target: DocRef::Scene(id.clone()),
            title: title.clone(),
            group: group.to_owned(),
            fields: vec![(Field::Title, title), (Field::Prose, scene.prose().to_owned())],
        })
    };
    let places = project.chapter_places();
    for section in &project.structure.sections {
        if !section.is_file(project.levels()) {
            docs.push(Doc {
                target: DocRef::Section(section.id.clone()),
                title: section.title.clone(),
                group: "Folders".into(),
                fields: vec![(Field::Title, section.title.clone())],
            });
        }
        docs.extend(section.scenes.iter().filter_map(|id| {
            let group = places.get(id).map_or(section.title.as_str(), |c| c.section.title.as_str());
            scene_doc(id, group)
        }));
    }
    let mut unplaced: Vec<&Slug> = project.unplaced_scenes();
    unplaced.sort();
    docs.extend(unplaced.into_iter().filter_map(|id| scene_doc(id, "Unplaced scenes")));
}

fn manuscript(project: &Project, docs: &mut Vec<Doc>, planning: bool) {
    let fields = |target: &str, values: &crate::fields::Values| {
        project.manifest.manuscript.fields.iter().filter(|f| f.target == target).map(|f| {
            let text = values.get(&f.key).map_or_else(|| f.name.clone(), |v| {
                format!("{} — {}", f.name, f.display(project, v))
            });
            (Field::Value(f.key.clone()), text)
        }).collect()
    };
    let leaf_fields = |leaf: Option<&Slug>, values: &crate::fields::Values| {
        project
            .manifest
            .manuscript
            .fields
            .iter()
            .filter(|f| f.matches_leaf(leaf))
            .map(|f| {
                let text = values.get(&f.key).map_or_else(|| f.name.clone(), |v| {
                    format!("{} — {}", f.name, f.display(project, v))
                });
                (Field::Value(f.key.clone()), text)
            })
            .collect()
    };
    let scene_doc = |id: &Slug, group: &str| {
        let scene = project.scene(id)?;
        let title = scene.meta().title.clone();
        let leaf = project.scene_level(id).map(|l| &l.id);
        Some(if planning {
            Doc {
                target: DocRef::Scene(id.clone()), title, group: group.to_owned(),
                fields: leaf_fields(leaf, &scene.meta().custom),
            }
        } else {
            Doc::scene(id.clone(), title, group, scene.prose())
        })
    };
    let places = project.chapter_places();
    for section in &project.structure.sections {
        if planning && !section.is_file(project.levels()) {
            docs.push(Doc {
                target: DocRef::Section(section.id.clone()),
                title: section.title.clone(),
                group: "Sections".into(),
                fields: fields(&format!("level:{}", section.level), &section.custom),
            });
        }
        docs.extend(section.scenes.iter().filter_map(|id| {
            let group = places.get(id).map_or(section.title.as_str(), |c| c.section.title.as_str());
            scene_doc(id, group)
        }));
    }
    let mut unplaced: Vec<&Slug> = project.unplaced_scenes();
    unplaced.sort();
    docs.extend(unplaced.into_iter().filter_map(|id| scene_doc(id, "Unplaced scenes")));
}

fn codex(project: &Project, docs: &mut Vec<Doc>) {
    for (kind, _) in project.entity_types() {
        let ty = project.resolved_entity_type(kind);
        for entity in project.entities_of(kind) {
            docs.push(Doc::entity_with_type(ty.as_ref(), entity.meta(), entity.prose()));
        }
    }
    let by_title = |mut list: Vec<Doc>| {
        list.sort_by_key(|d| d.title.to_lowercase());
        list
    };
    docs.extend(by_title(project.records::<Fact>().values().map(Doc::fact).collect()));
    docs.extend(by_title(project.records::<Thread>().values().map(Doc::thread).collect()));
}

/// The text in a sheet's form: its aliases and its type's text and list
/// fields.
fn sheet_fields(ty: Option<&EntityType>, meta: &EntityMeta) -> Vec<(Field, String)> {
    let mut fields: Vec<_> = meta.aliases.iter().enumerate().map(|(i, a)| (Field::Alias(i), a.clone())).collect();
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
            (FieldKind::Appearance, Some(val)) => {
                if let Ok(app) = crate::entity::AppearanceValue::from_json(val) {
                    let summary = app.summary(&crate::entity::default_human_appearance_table());
                    if !summary.is_empty() {
                        fields.push((Field::Value(def.key.clone()), summary));
                    }
                }
            }
            (
                FieldKind::Text
                | FieldKind::Longtext
                | FieldKind::List
                | FieldKind::Number
                | FieldKind::Quantity
                | FieldKind::Enum
                | FieldKind::Ref
                | FieldKind::Bool
                | FieldKind::Scene
                | FieldKind::Section
                | FieldKind::Date
                | FieldKind::Time
                | FieldKind::Thread
                | FieldKind::Facts
                | FieldKind::Knowledge
                | FieldKind::Appearance
                | FieldKind::AppearanceTable,
                _,
            ) => {}
        }
    }
    fields
}
