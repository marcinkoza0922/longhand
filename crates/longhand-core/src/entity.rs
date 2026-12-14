//! The story bible: entity types (`bible/types/<id>.toml`) and entity sheets
//! (`bible/<plural>/<id>.md`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Slug;
use crate::document::Document;

pub const BIBLE_DIR: &str = "bible";
pub const TYPES_DIR: &str = "bible/types";

/// The entity types a new project starts with, as `(id, toml)`.
pub const DEFAULT_TYPES: &[(&str, &str)] = &[
    ("character", include_str!("defaults/types/character.toml")),
    ("location", include_str!("defaults/types/location.toml")),
    ("item", include_str!("defaults/types/item.toml")),
    ("faction", include_str!("defaults/types/faction.toml")),
    ("concept", include_str!("defaults/types/concept.toml")),
];

/// A user-defined kind of entity, with the fields its sheets carry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityType {
    /// Taken from the file name; not stored in the file.
    #[serde(skip)]
    pub id: Option<Slug>,
    pub name: String,
    /// Folder name under `bible/` for sheets of this type.
    pub plural: Slug,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, rename = "field", skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldDef>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDef {
    pub key: String,
    pub kind: FieldKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub help: String,
    /// For `ref` fields: the entity type the reference must point to. Any
    /// entity if absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Slug>,
    /// For `ref` fields: a list of references rather than one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiple: bool,
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl FieldDef {
    pub fn new(key: impl Into<String>, kind: FieldKind) -> Self {
        Self {
            key: key.into(),
            kind,
            options: Vec::new(),
            help: String::new(),
            to: None,
            multiple: false,
            extra: toml::Table::new(),
        }
    }
}

impl FieldKind {
    pub const ALL: [FieldKind; 7] = [
        FieldKind::Text,
        FieldKind::Longtext,
        FieldKind::Number,
        FieldKind::Enum,
        FieldKind::List,
        FieldKind::Ref,
        FieldKind::Date,
    ];

    /// The name used in type files: `text`, `longtext`, …
    pub fn key(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Longtext => "longtext",
            Self::Number => "number",
            Self::Enum => "enum",
            Self::List => "list",
            Self::Ref => "ref",
            Self::Date => "date",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Longtext => "Long text",
            Self::Number => "Number",
            Self::Enum => "Choice",
            Self::List => "List",
            Self::Ref => "Reference",
            Self::Date => "Date",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    Text,
    Longtext,
    Number,
    Enum,
    List,
    Ref,
    Date,
}

/// Who produced a record, which decides what an agent may do with it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provenance {
    /// Generated and not reviewed; agents may overwrite it.
    Agent,
    /// Written or edited by the writer; agents may only propose changes.
    #[default]
    Human,
    /// Generated, then reviewed by the writer; agents may only propose changes.
    Confirmed,
}

pub type EntityFile = Document<EntityMeta>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityMeta {
    pub id: Slug,
    #[serde(rename = "type")]
    pub kind: Slug,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub provenance: Provenance,
    /// Type-specific fields (see [`EntityType::fields`]) and anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Keys of [`EntityMeta`] that aren't type fields.
pub const RESERVED_KEYS: &[&str] = &["id", "type", "name", "provenance"];

impl EntityMeta {
    pub fn new(id: Slug, kind: Slug, name: impl Into<String>) -> Self {
        Self { id, kind, name: name.into(), aliases: Vec::new(), provenance: Provenance::Human, extra: BTreeMap::new() }
    }

    /// The value of a type field. `aliases` is a field like any other here,
    /// though it is stored in [`Self::aliases`].
    pub fn field(&self, key: &str) -> Option<serde_json::Value> {
        let _ = key;
        todo!("core agent")
    }

    /// Set a type field; `None` (or an empty string or list) removes it.
    pub fn set_field(&mut self, key: &str, value: Option<serde_json::Value>) {
        let _ = (key, value);
        todo!("core agent")
    }

    /// Ids this entity's `ref` fields point to, as `(field key, target)`.
    pub fn refs<'a>(&'a self, ty: &'a EntityType) -> Vec<(&'a str, Slug)> {
        let _ = ty;
        todo!("core agent")
    }
}

impl Provenance {
    pub fn label(self) -> &'static str {
        match self {
            Self::Agent => "Generated, not reviewed",
            Self::Human => "Written by you",
            Self::Confirmed => "Generated, reviewed",
        }
    }
}

/// Something that refers to an entity by id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reference {
    /// A scene whose `pov` is the entity.
    ScenePov(Slug),
    /// An entity whose `ref` field `field` points to the entity.
    EntityField { entity: Slug, field: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_types_parse() {
        for (id, text) in DEFAULT_TYPES {
            let ty: EntityType = toml::from_str(text).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(!ty.fields.is_empty());
        }
    }
}
