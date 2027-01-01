//! The Codex: entity types (`codex/types/<id>.toml`) and entity sheets
//! (`codex/<plural>/<id>.md`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Slug;
use crate::document::Document;
use crate::fields::Field;
pub use crate::fields::FieldKind;

pub mod appearance;
pub mod builtins;
pub mod changes;
pub mod lexicon;
pub mod presets;
pub mod resolve;
pub use appearance::{
    APPEARANCE_KEY, APPEARANCE_TABLE_KEY, AppearanceFeature, AppearanceTraitDef, AppearanceValue,
    RACE_KEY, ResolvedAppearanceTable, appearance_table_to_json, default_human_appearance_table,
    parse_appearance_table,
};
pub use builtins::{
    BUILTIN_IDS, DEFAULT_SUBTYPE_IDS, builtin_fields, builtin_type, builtin_types, default_subtypes,
    is_builtin_field, is_builtin_top_level, is_default_subtype, merge_builtin_type, overlay_for_disk,
};
pub use lexicon::{
    LEXICON_KEY, LexiconEntry, lexicon_spell_terms, lexicon_summary_text, lexicon_to_json, parse_lexicon,
};
pub use presets::{GenrePreset, WorldSetting, codex_preset_types, custom_entity_subtype};

pub use changes::{
    CHANGES_KEY, ChangeAnchor, FIRST_NAME_KEY, FieldChange, LAST_NAME_KEY, LinkNameParts, NAME_KEY, compose_name,
    entity_composed_name, entity_first_name, entity_last_name, is_name_field, link_name_parts, link_names,
    populate_name_parts, split_person_name, sync_name_from_parts, sync_parts_from_name, type_has_name_parts,
};
pub use resolve::{
    NameAnachronism, ResolvedEntity, ResolvedFieldValue, StoryPoint, active_names_at, resolve_entity_at,
    resolve_entity_at_with, document_anachronisms,
};

pub const CODEX_DIR: &str = "codex";
pub const TYPES_DIR: &str = "codex/types";
/// Folders under `codex/` that aren't a type's: the type definitions and
/// built-in world records (calendars, facts, travel). No type may use one for its sheets.
pub const RESERVED_FOLDERS: &[&str] = &["types", "calendars", "facts", "travel"];

/// The entity types a new project starts with, as `(id, toml)`:
/// the 16 built-in top-level types plus the 3 default character subtypes.
pub const DEFAULT_TYPES: &[(&str, &str)] = &[
    ("character", include_str!("defaults/types/character.toml")),
    ("character-main", include_str!("defaults/types/character-main.toml")),
    ("character-supporting", include_str!("defaults/types/character-supporting.toml")),
    ("character-minor", include_str!("defaults/types/character-minor.toml")),
    ("location", include_str!("defaults/types/location.toml")),
    ("event", include_str!("defaults/types/event.toml")),
    ("polity", include_str!("defaults/types/polity.toml")),
    ("institution", include_str!("defaults/types/institution.toml")),
    ("item", include_str!("defaults/types/item.toml")),
    ("faction", include_str!("defaults/types/faction.toml")),
    ("vehicle", include_str!("defaults/types/vehicle.toml")),
    ("race", include_str!("defaults/types/race.toml")),
    ("creature", include_str!("defaults/types/creature.toml")),
    ("plant", include_str!("defaults/types/plant.toml")),
    ("language", include_str!("defaults/types/language.toml")),
    ("magic", include_str!("defaults/types/magic.toml")),
    ("technology", include_str!("defaults/types/technology.toml")),
    ("culture", include_str!("defaults/types/culture.toml")),
    ("concept", include_str!("defaults/types/concept.toml")),
];

/// A user-defined kind of entity, with the fields its sheets carry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityType {
    /// Taken from the file name; not stored in the file.
    #[serde(skip)]
    pub id: Option<Slug>,
    pub name: String,
    /// Folder name under `codex/` for sheets of this type.
    pub plural: Slug,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Parent type id when this is a subtype (`docs/design/sections/codex.md`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Slug>,
    /// Keys of built-in or inherited fields hidden on this type.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_fields: Vec<String>,
    /// Keys of ancestor-hidden fields explicitly re-shown on this subtype.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown_fields: Vec<String>,
    /// When `true`, entry names of this type are not auto-linked in prose
    /// (explicit `aliases` still link). Used by default on `event`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_auto_link: bool,
    /// Whether this Codex type is listed in the binder even when it has no
    /// entries. `None` uses the default rule: Characters, Locations, Events,
    /// subtypes and custom types are shown; other default types hide until used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_when_empty: Option<bool>,
    #[serde(default, rename = "field", skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldDef>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl EntityType {
    /// Default binder visibility when a type has no entries, before any
    /// explicit `show_when_empty` setting on the schema.
    ///
    /// Built-in top-level types default to visible only for `character`,
    /// `location`, and `event`. Default prebaked subtypes inherit their
    /// parent's default visibility. Writer-created subtypes default to shown.
    pub fn default_shown_when_empty(id: &Slug, is_subtype: bool) -> bool {
        if is_builtin_top_level(id) {
            return matches!(id.as_str(), "character" | "location" | "event");
        }
        if is_default_subtype(id) {
            return false;
        }
        let _ = is_subtype;
        true
    }

    /// Whether this Codex type is listed in the binder while it has no entries.
    pub fn is_shown_when_empty(&self, id: &Slug) -> bool {
        self.show_when_empty.unwrap_or_else(|| {
            if is_default_subtype(id)
                && let Some(parent) = &self.parent
            {
                return Self::default_shown_when_empty(parent, false);
            }
            Self::default_shown_when_empty(id, self.parent.is_some())
        })
    }
}

/// Where a resolved field on a Codex type originates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldOrigin {
    /// Built-in field defined by a hardcoded top-level type (cannot be deleted).
    BuiltIn { root_id: Slug, root_name: String },
    /// Custom field defined directly on this type (can be edited, reordered, deleted).
    Own,
    /// Custom field inherited from an ancestor type.
    Inherited { ancestor_id: Slug, ancestor_name: String },
}

/// A field on a Codex type, with its origin and effective visibility.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedField {
    pub def: FieldDef,
    pub origin: FieldOrigin,
    /// Effective visibility on this type.
    pub hidden: bool,
    /// Whether the parent chain supplied this field as hidden
    /// (for UI badges like "Hidden on Character" vs "Shown · overrides Character").
    pub inherited_hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldDef {
    pub key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub kind: FieldKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// For `FieldKind::Enum`, allows custom values outside `options`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_custom: bool,
    /// For `FieldKind::Quantity`, optional unit dimension (e.g. `"length"`, `"mass"`, `"speed"`, `"currency"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub help: String,
    /// Restrict a reference to an entity type or a manuscript level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Slug>,
    /// For choices and references.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiple: bool,
    /// For `FieldKind::Facts`, optional predicate category (e.g. `"relationships"`,
    /// `"preferences"`, `"affiliations"`). `None` shows other/uncategorized facts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// When `true`, this field holds authorial/editorial metadata (such as
    /// `role` or `summary`) rather than a canonical in-world fact.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub metadata: bool,
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl FieldDef {
    pub fn new(key: impl Into<String>, kind: FieldKind) -> Self {
        Self {
            key: key.into(),
            name: String::new(),
            min: None,
            max: None,
            kind,
            options: Vec::new(),
            allow_custom: false,
            dimension: None,
            help: String::new(),
            to: None,
            multiple: false,
            category: None,
            metadata: false,
            extra: toml::Table::new(),
        }
    }

    pub fn label(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        humanize(&self.key)
    }

    /// The containing type supplies the target, so it stays out of the file.
    pub fn field(&self, target: &str) -> Field {
        Field {
            target: target.to_owned(),
            key: self.key.clone(),
            name: self.label(),
            kind: self.kind,
            options: self.options.clone(),
            allow_custom: self.allow_custom,
            dimension: self.dimension.clone(),
            help: self.help.clone(),
            to: self.to.clone(),
            multiple: self.multiple,
            category: self.category.clone(),
            metadata: self.metadata,
            min: self.min,
            max: self.max,
            extra: self.extra.clone(),
        }
    }
}

pub fn humanize(key: &str) -> String {
    let words = key.replace(['_', '-'], " ");
    let mut chars = words.trim().chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl From<Field> for FieldDef {
    fn from(f: Field) -> Self {
        let name = if f.name == humanize(&f.key) { String::new() } else { f.name };
        Self {
            key: f.key,
            name,
            kind: f.kind,
            options: f.options,
            allow_custom: f.allow_custom,
            dimension: f.dimension,
            help: f.help,
            to: f.to,
            multiple: f.multiple,
            category: f.category,
            metadata: f.metadata,
            min: f.min,
            max: f.max,
            extra: f.extra,
        }
    }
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
    /// Source documents and their prose hashes when this entry was derived
    /// (`docs/design/file-formats/story-records.md`, "Staleness").
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_hashes: crate::story::records::SourceHashes,
    /// Time-spanned values for fields (and `name`) across the story.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<FieldChange>,
    /// Type-specific fields (see [`EntityType::fields`]) and anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// Keys of [`EntityMeta`] that aren't type fields.
pub const RESERVED_KEYS: &[&str] = &["id", "type", "name", "provenance", "source_hashes", "source_agent", CHANGES_KEY];

impl EntityMeta {
    pub fn new(id: Slug, kind: Slug, name: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            name: name.into(),
            aliases: Vec::new(),
            provenance: Provenance::Human,
            source_hashes: BTreeMap::new(),
            changes: Vec::new(),
            extra: BTreeMap::new(),
        }
    }

    /// The value of a type field. `aliases` is a field like any other here,
    /// though it is stored in [`Self::aliases`].
    pub fn field(&self, key: &str) -> Option<serde_json::Value> {
        if key == ALIASES_KEY {
            return (!self.aliases.is_empty()).then(|| {
                serde_json::Value::Array(self.aliases.iter().cloned().map(serde_json::Value::String).collect())
            });
        }
        self.extra.get(key).cloned()
    }

    /// Set a type field; `None` (or an empty string or list) removes it.
    /// Reserved keys ([`RESERVED_KEYS`]) can't be set this way and are
    /// ignored. A string of only whitespace counts as empty.
    pub fn set_field(&mut self, key: &str, value: Option<serde_json::Value>) {
        if RESERVED_KEYS.contains(&key) {
            return;
        }
        let value = value.filter(|v| !is_empty_value(v));
        if key == ALIASES_KEY {
            self.aliases = match value {
                Some(serde_json::Value::Array(items)) => items.iter().filter_map(alias_text).collect(),
                Some(single) => alias_text(&single).into_iter().collect(),
                None => Vec::new(),
            };
            return;
        }
        match value {
            Some(value) => {
                self.extra.insert(key.to_owned(), value);
            }
            None => {
                self.extra.remove(key);
            }
        }
    }

    /// Ids this entity's `ref` fields point to, as `(field key, target)`.
    /// A field holds one id or a list of them; anything that isn't a valid
    /// id is skipped.
    pub fn refs<'a>(&'a self, ty: &'a EntityType) -> Vec<(&'a str, Slug)> {
        let mut out = Vec::new();
        for field in ty.fields.iter().filter(|f| f.kind == FieldKind::Ref) {
            let Some(value) = self.extra.get(&field.key) else { continue };
            let ids: Vec<&serde_json::Value> = match value {
                serde_json::Value::Array(items) => items.iter().collect(),
                other @ (serde_json::Value::Null
                | serde_json::Value::Bool(_)
                | serde_json::Value::Number(_)
                | serde_json::Value::String(_)
                | serde_json::Value::Object(_)) => vec![other],
            };
            for id in ids {
                if let Some(slug) = id.as_str().and_then(|s| Slug::new(s).ok()) {
                    out.push((field.key.as_str(), slug));
                }
            }
        }
        out.extend(changes::change_refs(self, ty));
        out
    }
}

/// The field stored in [`EntityMeta::aliases`].
pub const ALIASES_KEY: &str = "aliases";

fn is_empty_value(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => true,
        serde_json::Value::String(s) => s.trim().is_empty(),
        serde_json::Value::Array(items) => items.is_empty(),
        serde_json::Value::Object(map) => map.is_empty(),
        serde_json::Value::Bool(_) | serde_json::Value::Number(_) => false,
    }
}

/// An alias from a list item: strings are trimmed, numbers written out,
/// anything else (or anything blank) skipped.
fn alias_text(value: &serde_json::Value) -> Option<String> {
    let text = match value {
        serde_json::Value::String(s) => s.trim().to_owned(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Array(_)
        | serde_json::Value::Object(_) => return None,
    };
    (!text.is_empty()).then_some(text)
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
    /// A document whose `pov` refers to the entry.
    ScenePov(Slug),
    /// A document whose `location` refers to the entry.
    SceneLocation(Slug),
    /// An entity whose `ref` field `field` points to the entity.
    EntityField { entity: Slug, field: String },
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_changes;
