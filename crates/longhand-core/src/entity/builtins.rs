//! Hardcoded built-in top-level Codex entity types and default subtypes.
//!
//! Top-level types always exist in every project with fixed `id`, `name`,
//! `plural`, `no_auto_link` and built-in `fields`. Project files under
//! `codex/types/<id>.toml` act as overlays that store only customizable
//! metadata (`icon`, `show_when_empty`, `hidden_fields`, `extra`) and custom
//! fields added by the writer.

use std::sync::LazyLock;

use super::{EntityType, FieldDef};
use crate::Slug;

/// The 16 hardcoded top-level Codex type IDs in canonical display order.
pub const BUILTIN_IDS: &[&str] = &[
    "character",
    "location",
    "event",
    "polity",
    "institution",
    "faction",
    "item",
    "vehicle",
    "race",
    "creature",
    "plant",
    "language",
    "magic",
    "technology",
    "culture",
    "concept",
];

/// Prebaked default subtypes created under built-in top-level types.
pub const DEFAULT_SUBTYPE_IDS: &[&str] = &[
    "character-main",
    "character-supporting",
    "character-minor",
];

/// Embedded default TOML definitions for all 16 built-in top-level types.
const BUILTIN_TOMLS: &[(&str, &str)] = &[
    ("character", include_str!("../defaults/types/character.toml")),
    ("location", include_str!("../defaults/types/location.toml")),
    ("event", include_str!("../defaults/types/event.toml")),
    ("polity", include_str!("../defaults/types/polity.toml")),
    ("institution", include_str!("../defaults/types/institution.toml")),
    ("faction", include_str!("../defaults/types/faction.toml")),
    ("item", include_str!("../defaults/types/item.toml")),
    ("vehicle", include_str!("../defaults/types/vehicle.toml")),
    ("race", include_str!("../defaults/types/race.toml")),
    ("creature", include_str!("../defaults/types/creature.toml")),
    ("plant", include_str!("../defaults/types/plant.toml")),
    ("language", include_str!("../defaults/types/language.toml")),
    ("magic", include_str!("../defaults/types/magic.toml")),
    ("technology", include_str!("../defaults/types/technology.toml")),
    ("culture", include_str!("../defaults/types/culture.toml")),
    ("concept", include_str!("../defaults/types/concept.toml")),
];

/// Embedded default TOML definitions for the 3 default character subtypes.
const DEFAULT_SUBTYPE_TOMLS: &[(&str, &str)] = &[
    ("character-main", include_str!("../defaults/types/character-main.toml")),
    ("character-supporting", include_str!("../defaults/types/character-supporting.toml")),
    ("character-minor", include_str!("../defaults/types/character-minor.toml")),
];

static PARSED_BUILTINS: LazyLock<Vec<(Slug, EntityType)>> = LazyLock::new(|| {
    BUILTIN_TOMLS
        .iter()
        .map(|(id, text)| {
            let slug = Slug::new(*id).expect("built-in type id is a valid slug");
            let mut ty: EntityType = toml::from_str(text).expect("built-in type TOML is valid");
            ty.id = Some(slug.clone());
            (slug, ty)
        })
        .collect()
});

static PARSED_SUBTYPES: LazyLock<Vec<(Slug, EntityType)>> = LazyLock::new(|| {
    DEFAULT_SUBTYPE_TOMLS
        .iter()
        .map(|(id, text)| {
            let slug = Slug::new(*id).expect("default subtype id is a valid slug");
            let mut ty: EntityType = toml::from_str(text).expect("default subtype TOML is valid");
            ty.id = Some(slug.clone());
            (slug, ty)
        })
        .collect()
});

/// Whether `id` is one of the 16 hardcoded top-level Codex types.
pub fn is_builtin_top_level(id: &Slug) -> bool {
    BUILTIN_IDS.contains(&id.as_str())
}

/// Whether `id` is one of the prebaked default subtypes (`character-main`, etc.).
pub fn is_default_subtype(id: &Slug) -> bool {
    DEFAULT_SUBTYPE_IDS.contains(&id.as_str())
}

/// Look up the authoritative built-in definition for a top-level Codex type.
pub fn builtin_type(id: &Slug) -> Option<&'static EntityType> {
    PARSED_BUILTINS.iter().find(|(bid, _)| bid == id).map(|(_, ty)| ty)
}

/// Clone of all 16 built-in top-level type definitions in canonical order.
pub fn builtin_types() -> Vec<(Slug, EntityType)> {
    PARSED_BUILTINS.clone()
}

/// Clone of the 3 prebaked default subtypes.
pub fn default_subtypes() -> Vec<(Slug, EntityType)> {
    PARSED_SUBTYPES.clone()
}

/// Built-in field definitions for a top-level type, or empty if not built in.
pub fn builtin_fields(id: &Slug) -> &'static [FieldDef] {
    builtin_type(id).map_or(&[], |ty| ty.fields.as_slice())
}

/// Whether `key` is a built-in field key on top-level type `id`.
pub fn is_builtin_field(id: &Slug, key: &str) -> bool {
    builtin_fields(id).iter().any(|f| f.key == key)
}

/// Merge an optional on-disk overlay for a built-in top-level type with its
/// authoritative hardcoded definition.
///
/// Immutable metadata (`id`, `name`, `plural`, `parent = None`, `no_auto_link`)
/// and built-in `fields` always come from the built-in definition; custom
/// metadata (`icon`, `show_when_empty`, `hidden_fields`, `extra`) and any
/// custom (non-built-in) `fields` are kept from `on_disk`.
pub fn merge_builtin_type(id: &Slug, on_disk: Option<EntityType>) -> EntityType {
    let base = builtin_type(id).expect("merge_builtin_type called with a built-in type id").clone();
    let Some(disk) = on_disk else {
        return base;
    };
    let mut fields = base.fields.clone();
    for field in disk.fields {
        if !fields.iter().any(|b| b.key == field.key) {
            fields.push(field);
        }
    }
    EntityType {
        id: Some(id.clone()),
        name: base.name,
        plural: base.plural,
        icon: disk.icon.or(base.icon),
        parent: None,
        hidden_fields: disk.hidden_fields,
        shown_fields: Vec::new(),
        no_auto_link: base.no_auto_link,
        show_when_empty: disk.show_when_empty,
        fields,
        extra: disk.extra,
    }
}

/// Prepare a built-in top-level type for writing to `codex/types/<id>.toml`:
/// strips built-in field definitions so only custom fields are persisted on disk.
pub fn overlay_for_disk(id: &Slug, ty: &EntityType) -> EntityType {
    let base = builtin_type(id).expect("overlay_for_disk called with a built-in type id");
    let custom_fields = ty
        .fields
        .iter()
        .filter(|f| !base.fields.iter().any(|b| b.key == f.key))
        .cloned()
        .collect();
    EntityType {
        id: Some(id.clone()),
        name: base.name.clone(),
        plural: base.plural.clone(),
        icon: ty.icon.clone(),
        parent: None,
        hidden_fields: ty.hidden_fields.clone(),
        shown_fields: Vec::new(),
        no_auto_link: base.no_auto_link,
        show_when_empty: ty.show_when_empty,
        fields: custom_fields,
        extra: ty.extra.clone(),
    }
}
