//! Notes: whatever the writer wants to keep, as files in `notes/`
//! (`docs/design/sections/notes.md`). The folders on disk are the only
//! organisation, so a note is known by its path.
//!
//! A Markdown note whose frontmatter names a `template`, an entity type,
//! has that type's fields ([`NoteMeta`]). Any other frontmatter is the
//! writer's own, and part of the note's text.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::document::Document;
use crate::entity::{EntityMeta, FieldChange, RESERVED_KEYS};
use crate::frontmatter;
use crate::{Error, Result, Slug};

pub mod web;
use web::Bookmark;

/// The folder of the writer's notes.
pub const NOTES_DIR: &str = "notes";

/// Frontmatter keys a note with fields keeps for itself, which no field can
/// have.
pub const NOTE_KEYS: &[&str] = &["template", "codex_id"];

/// Where a note or a folder of notes is: its path from `notes/`, with `/`
/// between its parts (`Act two/Ideas.md`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NotePath(String, crate::items::Section);

impl NotePath {
    /// `None` if `path` leads out of `notes/`, or is hidden.
    pub fn new(path: impl Into<String>) -> Option<Self> {
        let path = path.into();
        let shown = |part: &str| !part.is_empty() && !part.starts_with('.') && !part.contains('\0');
        path.split('/').all(shown).then_some(Self(path, crate::items::Section::Notes))
    }

    /// From a path from the project's root (`notes/Ideas.md`).
    pub fn from_project(path: &str) -> Option<Self> {
        Self::new(path.strip_prefix(NOTES_DIR)?.strip_prefix('/')?)
    }

    pub fn page_path(path: &str) -> Option<Self> {
        let item = crate::items::ItemPath::parse(path)?;
        Some(Self(item.relative().to_owned(), item.section))
    }

    pub fn section(&self) -> crate::items::Section {
        self.1
    }

    /// The path from the project's root, with `/` separators.
    pub fn to_project(&self) -> String {
        format!("{}/{}", self.1.directory(), self.0)
    }

    /// `name` in `folder`, or in `notes/` itself.
    pub(crate) fn join(folder: Option<&Self>, name: &str) -> Self {
        Self(folder.map_or_else(|| name.to_owned(), |folder| format!("{}/{name}", folder.0)), folder.map_or(crate::items::Section::Notes, Self::section))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The last part: the file's or folder's name on disk.
    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    /// The folder it is in; `None` at the top of Notes.
    pub fn parent(&self) -> Option<Self> {
        self.0.rsplit_once('/').map(|(folder, _)| Self(folder.to_owned(), self.1))
    }

    /// What a note is called: its file's name without `.md` or `.txt`.
    pub fn name(&self) -> &str {
        let name = self.file_name();
        name.get(..name.len() - self.extension().len()).unwrap_or(name)
    }

    /// `.md` or `.txt` as the file has it; empty for anything else.
    pub(crate) fn extension(&self) -> &str {
        let name = self.file_name();
        let dot = name.rfind('.').filter(|dot| *dot > 0);
        let extension = dot.and_then(|dot| name.get(dot..)).unwrap_or_default();
        let note = [".md", ".txt"].iter().any(|e| extension.eq_ignore_ascii_case(e));
        if note { extension } else { "" }
    }

    /// Whether a file here is a note; others in `notes/` are left alone.
    pub fn is_note(&self) -> bool {
        !self.extension().is_empty()
    }

    /// Whether it is a plain text file, not Markdown.
    pub fn is_plain_text(&self) -> bool {
        self.extension().eq_ignore_ascii_case(".txt")
    }

    /// Whether it is somewhere in `folder`.
    pub fn is_in(&self, folder: &Self) -> bool {
        self.1 == folder.1 && self.0.strip_prefix(&folder.0).is_some_and(|rest| rest.starts_with('/'))
    }

    /// Where this is once `from`, it or a folder it is in, has become `to`.
    pub fn moved(&self, from: &Self, to: &Self) -> Option<Self> {
        if self == from {
            return Some(to.clone());
        }
        if self.1 != from.1 { return None; }
        let rest = self.0.strip_prefix(&from.0)?.strip_prefix('/')?;
        Some(Self::join(Some(to), rest))
    }
}

impl std::fmt::Display for NotePath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The frontmatter of a note with fields.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NoteMeta {
    /// The entity type whose fields it has, by id. Any text is kept, so a
    /// mistyped one costs nothing.
    pub template: String,
    /// The id it had in the Codex, to have it again there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codex_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// Time-spanned values for fields across the story.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<FieldChange>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl NoteMeta {
    /// The template, if it can be a type's id at all.
    pub fn kind(&self) -> Option<Slug> {
        Slug::new(self.template.as_str()).ok()
    }

    /// Its fields as an entity's, for what works on those (the form, the
    /// search). It isn't one: the id stands for nothing.
    pub fn as_entity(&self, name: &str) -> EntityMeta {
        let stand_in = || Slug::new("note").expect("a valid id");
        let mut meta = EntityMeta::new(stand_in(), self.kind().unwrap_or_else(stand_in), name);
        meta.aliases = self.aliases.clone();
        meta.changes = self.changes.clone();
        meta.extra = self.extra.clone();
        meta
    }

    /// This with the fields of `entity`, as edited ([`Self::as_entity`]).
    pub fn with_fields(&self, entity: &EntityMeta) -> Self {
        let mut extra = entity.extra.clone();
        extra.retain(|key, _| !NOTE_KEYS.contains(&key.as_str()));
        Self {
            template: self.template.clone(),
            codex_id: self.codex_id.clone(),
            aliases: entity.aliases.clone(),
            changes: entity.changes.clone(),
            extra,
        }
    }

    /// What an entity becomes in Notes. Fails if it has a field whose key a
    /// note needs.
    pub(crate) fn from_entity(entity: &EntityMeta) -> Result<Self> {
        if let Some(key) = entity.extra.keys().find(|key| NOTE_KEYS.contains(&key.as_str())) {
            return Err(Error::Invalid(format!("a note can't keep a field called “{key}”; rename the field first")));
        }
        let blank = Self { template: entity.kind.to_string(), codex_id: Some(entity.id.to_string()), ..Self::default() };
        Ok(blank.with_fields(entity))
    }

    /// The entity this becomes in the Codex. Frontmatter of the writer's
    /// with a key that a sheet has for itself (`name`) becomes `note_name`.
    pub(crate) fn into_entity(self, id: Slug, kind: Slug, name: &str) -> EntityMeta {
        let mut meta = EntityMeta::new(id, kind, name);
        meta.aliases = self.aliases;
        meta.changes = self.changes;
        for (key, value) in self.extra {
            let key = if RESERVED_KEYS.contains(&key.as_str()) { format!("note_{key}") } else { key };
            meta.extra.insert(key, value);
        }
        meta
    }
}

/// A note as last read or written.
#[derive(Debug, Clone)]
pub struct Note {
    body: Body,
}

#[derive(Debug, Clone)]
enum Body {
    Web(Box<Bookmark>, String),
    Damaged(String, usize),
    /// The whole file, including literal .txt pages.
    Text(String),
    Literal(String),
    /// A note with fields, and the prose under them.
    Fields(Box<Document<NoteMeta>>),
}

impl Note {
    /// The note in `text`. Frontmatter that can't be read is text like any
    /// other, for the writer to mend.
    pub fn parse(path: &NotePath, text: &str) -> Self {
        if path.is_plain_text() {
            return Self { body: Body::Literal(text.to_owned()) };
        }
        if path.is_note() && !path.is_plain_text() && web::reserved(text) {
            return Self::web_body(text);
        }
        let fields = || {
            frontmatter::split(text).yaml?;
            let document = Document::parse(Path::new(path.as_str()), text, NoteMeta::default).ok()?;
            (!document.meta().template.trim().is_empty()).then_some(document)
        };
        Self { body: fields().map_or_else(|| Body::Text(text.to_owned()), |d| Body::Fields(Box::new(d))) }
    }

    pub(crate) fn reparse_repair(path: &NotePath, text: &str) -> Self {
        let parsed = Self::parse(path, text);
        if parsed.has_web_block() {
            return parsed;
        }
        Self { body: Body::Damaged(text.to_owned(), web::repair_header_end(text)) }
    }

    fn web_body(text: &str) -> Self {
        let body = match Bookmark::read(text) {
            Ok((page, prose)) => Body::Web(Box::new(page), prose.to_owned()),
            Err(end) => Body::Damaged(text.to_owned(), end),
        };
        Self { body }
    }

    pub fn bookmark(&self) -> Option<&Bookmark> {
        if let Body::Web(page, _) = &self.body { Some(page) } else { None }
    }

    /// A prose editor can only be reused with the same hidden bytes and
    /// the same interpretation of its visible text.
    pub fn same_page_kind(&self, other: &Self) -> bool {
        match (&self.body, &other.body) {
            (Body::Web(a, _), Body::Web(b, _)) => a.header() == b.header(),
            (Body::Damaged(a, end), Body::Damaged(b, other_end)) => {
                a.get(..*end) == b.get(..*other_end)
            }
            (Body::Text(_), Body::Text(_)) | (Body::Literal(_), Body::Literal(_))
            | (Body::Fields(_), Body::Fields(_)) => true,
            _ => false,
        }
    }

    pub fn check_flatten(&self) -> Result<()> {
        if self.has_web_block() {
            return Err(Error::Invalid(web::COPY_OBSERVATIONS.into()));
        }
        Ok(())
    }

    pub fn has_web_block(&self) -> bool {
        matches!(self.body, Body::Web(..) | Body::Damaged(..))
    }

    /// Bytes reserved for repair in the current raw editor text.
    pub fn protected_range(&self) -> Option<std::ops::Range<usize>> {
        if let Body::Damaged(_, end) = &self.body { Some(0..*end) } else { None }
    }

    /// Its fields, if it has a template.
    pub fn meta(&self) -> Option<&NoteMeta> {
        match &self.body {
            Body::Text(_) | Body::Literal(_) | Body::Web(..) | Body::Damaged(..) => None,
            Body::Fields(document) => Some(document.meta()),
        }
    }

    /// What the editor shows: the prose under the fields, or everything.
    pub fn prose(&self) -> &str {
        match &self.body {
            Body::Text(text) | Body::Literal(text) | Body::Damaged(text, _) | Body::Web(_, text) => text,
            Body::Fields(document) => document.prose(),
        }
    }

    /// The whole file.
    pub fn to_text(&self) -> String {
        match &self.body {
            Body::Text(text) | Body::Literal(text) | Body::Damaged(text, _) => text.clone(),
            Body::Web(page, prose) => format!("{}{prose}", page.header()),
            Body::Fields(document) => document.to_text(),
        }
    }

    /// This with these fields and the prose under them, as edited; or,
    /// without fields, with `prose` as the whole file.
    pub fn edited(&self, meta: Option<&NoteMeta>, prose: &str) -> Result<Self> {
        let body = match (&self.body, meta) {
            (Body::Web(page, _), None) => Body::Web(page.clone(), prose.to_owned()),
            (Body::Literal(_), None) => Body::Literal(prose.to_owned()),
            (Body::Text(_) | Body::Damaged(..), None) if web::reserved(prose) => return Ok(Self::web_body(prose)),
            (Body::Damaged(..), None) => Body::Damaged(prose.to_owned(), web::repair_header_end(prose)),
            (Body::Web(..) | Body::Damaged(..), Some(_)) => return Err(Error::Invalid(web::COPY_OBSERVATIONS.into())),
            (_, None) => Body::Text(prose.to_owned()),
            (Body::Text(_) | Body::Literal(_), Some(meta)) => return Self::with_meta(meta.clone(), prose),
            (Body::Fields(document), Some(meta)) => {
                let mut document = document.clone();
                if meta != document.meta() {
                    document.set_meta(meta.clone())?;
                }
                if document.prose() != prose {
                    document.set_prose(prose);
                }
                Body::Fields(document)
            }
        };
        Ok(Self { body })
    }

    /// This as a note with the fields of `kind`. Frontmatter it has already
    /// is kept as fields.
    pub(crate) fn with_template(&self, kind: &Slug) -> Result<Self> {
        let document = match &self.body {
            Body::Web(..) | Body::Damaged(..) => return Err(Error::Invalid(web::COPY_OBSERVATIONS.into())),
            Body::Fields(document) => {
                let mut document = document.clone();
                document.set_meta(NoteMeta { template: kind.to_string(), ..document.meta().clone() })?;
                document
            }
            Body::Text(text) | Body::Literal(text) => {
                let split = frontmatter::split(text);
                let unreadable = |e: String| Error::Invalid(format!("the frontmatter of this note can't be read: {e}"));
                let mut keys = match split.yaml.filter(|yaml| !yaml.trim().is_empty()) {
                    Some(yaml) => serde_saphyr::from_str::<Map<String, Value>>(yaml).map_err(|e| unreadable(e.to_string()))?,
                    None => Map::new(),
                };
                keys.insert("template".into(), Value::String(kind.to_string()));
                let meta = serde_json::from_value(Value::Object(keys)).map_err(|e| unreadable(e.to_string()))?;
                Box::new(Document::new(meta, split.body.trim_start_matches(['\n', '\r']))?)
            }
        };
        Ok(Self { body: Body::Fields(document) })
    }

    /// This without a template: what its fields hold stays in the file, as
    /// frontmatter of the writer's own.
    pub(crate) fn without_template(&self) -> Result<Self> {
        self.check_flatten()?;
        let Body::Fields(document) = &self.body else { return Ok(self.clone()) };
        let serialize = |e: String| Error::serialize("frontmatter", e);
        let mut value = serde_json::to_value(document.meta()).map_err(|e| serialize(e.to_string()))?;
        let keys = value.as_object_mut().ok_or_else(|| serialize("not a map".into()))?;
        keys.remove("template");
        if keys.is_empty() {
            return Ok(Self { body: Body::Text(document.prose().to_owned()) });
        }
        let yaml = serde_saphyr::to_string(&value).map_err(|e| serialize(e.to_string()))?;
        Ok(Self { body: Body::Text(frontmatter::join(&yaml, &format!("\n{}", document.prose()))) })
    }

    /// A new note, with the fields of `kind` if there is one.
    pub(crate) fn new(kind: Option<&Slug>) -> Result<Self> {
        let empty = Self { body: Body::Text(String::new()) };
        kind.map_or(Ok(empty.clone()), |kind| empty.with_template(kind))
    }

    /// A note with these fields.
    pub(crate) fn with_meta(meta: NoteMeta, prose: &str) -> Result<Self> {
        Ok(Self { body: Body::Fields(Box::new(Document::new(meta, prose)?)) })
    }
}

#[cfg(test)]
mod tests;
