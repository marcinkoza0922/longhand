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
    #[serde(flatten)]
    pub extra: toml::Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
