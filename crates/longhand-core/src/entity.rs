//! The Codex: entity types (`codex/types/<id>.toml`) and entity sheets
//! (`codex/<plural>/<id>.md`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Slug;
use crate::document::Document;
use crate::fields::Field;
pub use crate::fields::FieldKind;

pub mod changes;
pub mod presets;
pub mod resolve;
pub use presets::{GenrePreset, WorldSetting, codex_preset_types, custom_entity_type};

pub use changes::{
    CHANGES_KEY, ChangeAnchor, FIRST_NAME_KEY, FieldChange, LAST_NAME_KEY, NAME_KEY, compose_name,
    entity_composed_name, entity_first_name, entity_last_name, is_name_field, link_names, populate_name_parts,
    split_person_name, sync_name_from_parts, type_has_name_parts,
};
pub use resolve::{
    NameAnachronism, ResolvedEntity, ResolvedFieldValue, StoryPoint, active_names_at, resolve_entity_at,
    resolve_entity_at_with, scene_anachronisms,
};

pub const CODEX_DIR: &str = "codex";
pub const TYPES_DIR: &str = "codex/types";
/// Folders under `codex/` that aren't a type's: the type definitions and
/// built-in world records (calendars, facts, travel). No type may use one for its sheets.
pub const RESERVED_FOLDERS: &[&str] = &["types", "calendars", "facts", "travel"];

/// The entity types a new project starts with, as `(id, toml)`.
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
    ("species", include_str!("defaults/types/species.toml")),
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
    /// Keys of inherited parent fields disabled on this subtype.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_fields: Vec<String>,
    /// When `true`, entry names of this type are not auto-linked in prose
    /// (explicit `aliases` still link). Used by default on `event`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_auto_link: bool,
    #[serde(default, rename = "field", skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldDef>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// A field on a Codex type, either defined directly on it or inherited from
/// an ancestor type.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedField {
    pub def: FieldDef,
    /// `None` if defined directly on this type; `Some((ancestor_id, ancestor_name))`
    /// if inherited from an ancestor.
    pub inherited_from: Option<(Slug, String)>,
    /// `true` if inherited and disabled on this type.
    pub disabled: bool,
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
    /// Scenes this sheet was derived from, with their hashes then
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
pub const RESERVED_KEYS: &[&str] = &["id", "type", "name", "provenance", "source_hashes", CHANGES_KEY];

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
pub(crate) const ALIASES_KEY: &str = "aliases";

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
    /// A scene whose `pov` is the entity.
    ScenePov(Slug),
    /// An entity whose `ref` field `field` points to the entity.
    EntityField { entity: Slug, field: String },
}

#[cfg(test)]
mod tests_changes;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn default_types_parse() {
        for (id, text) in DEFAULT_TYPES {
            let ty: EntityType = toml::from_str(text).unwrap_or_else(|e| panic!("{id}: {e}"));
            if ty.parent.is_none() {
                assert!(!ty.fields.is_empty(), "{id} should have fields");
            }
        }
        let by_id = |id: &str| -> EntityType {
            let text = DEFAULT_TYPES.iter().find(|(k, _)| *k == id).unwrap().1;
            toml::from_str(text).unwrap()
        };
        let character = by_id("character");
        assert!(character.parent.is_none());
        let main = by_id("character-main");
        assert_eq!(main.parent.as_ref().map(Slug::as_str), Some("character"));
        assert!(main.fields.is_empty());
        let role = character.fields.iter().find(|f| f.key == "role").unwrap();
        assert!(!role.options.is_empty());
        let rels = character.fields.iter().find(|f| f.key == "relationships").unwrap();
        assert_eq!((rels.kind, rels.category.as_deref()), (FieldKind::Facts, Some("relationships")));
        let faction = by_id("faction");
        let aff = faction.fields.iter().find(|f| f.key == "affiliations").unwrap();
        assert_eq!((aff.kind, aff.category.as_deref()), (FieldKind::Facts, Some("affiliations")));
        let location = by_id("location");
        let within = location.fields.iter().find(|f| f.key == "within").unwrap();
        assert_eq!(within.to.as_ref().map(Slug::as_str), Some("location"));
        let institution = by_id("institution");
        assert_eq!(institution.plural.as_str(), "institutions");
        let item = by_id("item");
        let ownership = item.fields.iter().find(|f| f.key == "affiliations").unwrap();
        assert_eq!((ownership.kind, ownership.category.as_deref()), (FieldKind::Facts, Some("affiliations")));
    }

    fn meta() -> EntityMeta {
        EntityMeta::new(Slug::new("mara").unwrap(), Slug::new("character").unwrap(), "Mara")
    }

    #[test]
    fn aliases_are_a_field() {
        let mut m = meta();
        assert_eq!(m.field("aliases"), None);
        m.set_field("aliases", Some(json!(["Mara Voss", "  the Voss girl ", "", 7])));
        assert_eq!(m.aliases, vec!["Mara Voss", "the Voss girl", "7"]);
        assert_eq!(m.field("aliases"), Some(json!(["Mara Voss", "the Voss girl", "7"])));
        assert!(!m.extra.contains_key("aliases"));
        m.set_field("aliases", Some(json!("Miss Voss")));
        assert_eq!(m.aliases, vec!["Miss Voss"]);
        m.set_field("aliases", Some(json!([])));
        assert!(m.aliases.is_empty());
        assert_eq!(m.field("aliases"), None);
    }

    #[test]
    fn set_and_clear_fields() {
        let mut m = meta();
        m.set_field("role", Some(json!("protagonist")));
        m.set_field("age", Some(json!(32)));
        assert_eq!(m.field("role"), Some(json!("protagonist")));
        assert_eq!(m.field("age"), Some(json!(32)));
        m.set_field("role", Some(json!("  ")));
        m.set_field("age", None);
        m.set_field("tags", Some(json!(["a"])));
        m.set_field("tags", Some(json!([])));
        assert!(m.extra.is_empty(), "{:?}", m.extra);
    }

    #[test]
    fn reserved_keys_are_ignored() {
        let mut m = meta();
        for key in RESERVED_KEYS {
            m.set_field(key, Some(json!("changed")));
        }
        assert_eq!(m, meta());
        assert_eq!(m.field("name"), None);
    }

    #[test]
    fn refs_of_ref_fields() {
        let ty: EntityType = toml::from_str(
            r#"
                name = "Faction"
                plural = "factions"

                [[field]]
                key = "leader"
                kind = "ref"

                [[field]]
                key = "members"
                kind = "ref"
                multiple = true

                [[field]]
                key = "motto"
                kind = "text"
            "#,
        )
        .unwrap();
        let mut m = meta();
        m.set_field("leader", Some(json!("mara")));
        m.set_field("members", Some(json!(["tobin", "Not An Id", 3, "reyes"])));
        m.set_field("motto", Some(json!("not-a-ref")));
        let refs: Vec<_> = m.refs(&ty).into_iter().map(|(k, s)| (k, s.to_string())).collect();
        assert_eq!(
            refs,
            vec![("leader", "mara".into()), ("members", "tobin".into()), ("members", "reyes".into())]
        );
    }
}
