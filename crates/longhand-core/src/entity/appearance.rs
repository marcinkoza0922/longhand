//! Character appearance data and per-species appearance tables.
//!
//! By default, characters use the standard Human appearance table (height,
//! build, eye color, hair color, hair style, skin color) plus freeform
//! distinguishing features (scars, beauty marks, tattoos, etc.). Any `Species`
//! entry can define its own `appearance_table` field to customize the traits
//! shown for characters of that species.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{EntityMeta, humanize};
use crate::{Project, Slug};

/// Default field key for a character's appearance data.
pub const APPEARANCE_KEY: &str = "appearance";
/// Default field key for a species's custom appearance table.
pub const APPEARANCE_TABLE_KEY: &str = "appearance_table";
/// Default field key linking a character to its species entry.
pub const SPECIES_KEY: &str = "species";

/// One physical trait row in an appearance table (for humans or another species).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppearanceTraitDef {
    /// Stable snake_case key stored under `appearance.traits`, e.g. `"eye_color"`.
    pub key: String,
    /// Display label in the Appearance menu, e.g. `"Eye color"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Optional input hint/placeholder, e.g. `"e.g. hazel, dark brown"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub placeholder: String,
}

impl AppearanceTraitDef {
    pub fn new(key: impl Into<String>, label: impl Into<String>, placeholder: impl Into<String>) -> Self {
        Self { key: key.into(), label: label.into(), placeholder: placeholder.into() }
    }

    /// Display label, falling back to a humanized form of [`Self::key`].
    pub fn display_label(&self) -> String {
        if self.label.trim().is_empty() {
            humanize(&self.key)
        } else {
            self.label.trim().to_owned()
        }
    }

    /// Derive a stable `snake_case` trait key from a human label.
    pub fn key_from_label(label: &str) -> String {
        let mut out = String::new();
        let mut prev_sep = false;
        for ch in label.trim().chars() {
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_lowercase());
                prev_sep = false;
            } else if !prev_sep && !out.is_empty() {
                out.push('_');
                prev_sep = true;
            }
        }
        while out.ends_with('_') {
            out.pop();
        }
        out
    }
}

/// The built-in standard appearance table used for humans (and as the fallback
/// when a character's species has no custom appearance table).
pub fn default_human_appearance_table() -> Vec<AppearanceTraitDef> {
    vec![
        AppearanceTraitDef::new("height", "Height", "e.g. 5'8\", 172 cm, tall"),
        AppearanceTraitDef::new("build", "Build", "e.g. slender, athletic, stocky"),
        AppearanceTraitDef::new("eye_color", "Eye color", "e.g. hazel, dark brown"),
        AppearanceTraitDef::new("hair_color", "Hair color", "e.g. auburn, silver-streaked black"),
        AppearanceTraitDef::new("hair_style", "Hair style", "e.g. cropped short, braided"),
        AppearanceTraitDef::new("skin_color", "Skin color", "e.g. warm olive, pale, deep brown"),
    ]
}

/// A miscellaneous or distinguishing physical feature (scar, beauty mark,
/// tattoo, prosthetic, birthmark, etc.).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppearanceFeature {
    /// Short name or kind of feature, e.g. `"Scar"`, `"Beauty mark"`.
    pub feature: String,
    /// Optional placement or details, e.g. `"Jagged, across left eyebrow"`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

impl AppearanceFeature {
    pub fn new(feature: impl Into<String>, detail: impl Into<String>) -> Self {
        Self { feature: feature.into(), detail: detail.into() }
    }

    pub fn is_empty(&self) -> bool {
        self.feature.trim().is_empty() && self.detail.trim().is_empty()
    }

    pub fn display(&self) -> String {
        let feature = self.feature.trim();
        let detail = self.detail.trim();
        match (feature.is_empty(), detail.is_empty()) {
            (true, true) => String::new(),
            (false, true) => feature.to_owned(),
            (true, false) => detail.to_owned(),
            (false, false) => format!("{feature}: {detail}"),
        }
    }
}

/// Stored value of a `FieldKind::Appearance` field in entity frontmatter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppearanceValue {
    /// Trait values keyed by [`AppearanceTraitDef::key`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub traits: BTreeMap<String, String>,
    /// Miscellaneous / distinguishing features.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<AppearanceFeature>,
}

impl AppearanceValue {
    /// Return a normalized copy with trimmed strings and blank items dropped.
    pub fn cleaned(&self) -> Self {
        let traits = self
            .traits
            .iter()
            .filter_map(|(k, v)| {
                let k = k.trim();
                let v = v.trim();
                (!k.is_empty() && !v.is_empty()).then(|| (k.to_owned(), v.to_owned()))
            })
            .collect();
        let features = self
            .features
            .iter()
            .filter_map(|f| {
                let feature = f.feature.trim().to_owned();
                let detail = f.detail.trim().to_owned();
                (!feature.is_empty() || !detail.is_empty()).then_some(AppearanceFeature { feature, detail })
            })
            .collect();
        Self { traits, features }
    }

    pub fn is_empty(&self) -> bool {
        let c = self.cleaned();
        c.traits.is_empty() && c.features.is_empty()
    }

    /// Parse an appearance value from frontmatter JSON. Accepts both `{ feature, detail }`
    /// objects and plain strings in `features`.
    pub fn from_json(value: &Value) -> Result<Self, String> {
        let Value::Object(map) = value else {
            return Err("appearance must be an object with `traits` and/or `features`".into());
        };
        let mut out = Self::default();
        if let Some(traits_val) = map.get("traits") {
            let Value::Object(traits_map) = traits_val else {
                return Err("appearance `traits` must be a map of trait keys to strings".into());
            };
            for (k, v) in traits_map {
                let Some(s) = v.as_str() else {
                    return Err(format!("appearance trait `{k}` must be a string"));
                };
                if !s.trim().is_empty() {
                    out.traits.insert(k.clone(), s.trim().to_owned());
                }
            }
        }
        if let Some(features_val) = map.get("features") {
            let Value::Array(items) = features_val else {
                return Err("appearance `features` must be a list".into());
            };
            for item in items {
                match item {
                    Value::String(s) if !s.trim().is_empty() => {
                        out.features.push(AppearanceFeature::new(s.trim(), ""));
                    }
                    Value::String(_) => {}
                    Value::Object(obj) => {
                        let feature = obj.get("feature").and_then(Value::as_str).unwrap_or_default().trim().to_owned();
                        let detail = obj.get("detail").and_then(Value::as_str).unwrap_or_default().trim().to_owned();
                        if !feature.is_empty() || !detail.is_empty() {
                            out.features.push(AppearanceFeature { feature, detail });
                        }
                    }
                    Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => {
                        return Err("each appearance feature must be a string or { feature, detail } object".into());
                    }
                }
            }
        }
        Ok(out)
    }

    /// Serialize to frontmatter JSON, returning `None` when empty so the key is omitted.
    pub fn to_json(&self) -> Option<Value> {
        let clean = self.cleaned();
        if clean.traits.is_empty() && clean.features.is_empty() {
            return None;
        }
        serde_json::to_value(clean).ok()
    }

    /// Compact one-line summary for sheets, search, inspector and tracked facts.
    pub fn summary(&self, table: &[AppearanceTraitDef]) -> String {
        let clean = self.cleaned();
        let mut parts = Vec::new();
        let mut seen = Vec::new();
        for def in table {
            if let Some(val) = clean.traits.get(&def.key) {
                parts.push(format!("{}: {val}", def.display_label()));
                seen.push(def.key.as_str());
            }
        }
        for (k, val) in &clean.traits {
            if !seen.contains(&k.as_str()) {
                parts.push(format!("{}: {val}", humanize(k)));
            }
        }
        for feat in &clean.features {
            let text = feat.display();
            if !text.is_empty() {
                parts.push(text);
            }
        }
        parts.join(" · ")
    }
}

/// Parse a `FieldKind::AppearanceTable` JSON array into trait definitions.
pub fn parse_appearance_table(value: &Value) -> Result<Vec<AppearanceTraitDef>, String> {
    let Value::Array(items) = value else {
        return Err("appearance_table must be a list of trait objects".into());
    };
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for item in items {
        let def = match item {
            Value::String(label) => {
                let key = AppearanceTraitDef::key_from_label(label);
                if key.is_empty() {
                    return Err("appearance trait needs a non-empty label or key".into());
                }
                AppearanceTraitDef::new(key, label.trim(), "")
            }
            Value::Object(obj) => {
                let raw_label = obj.get("label").and_then(Value::as_str).unwrap_or_default().trim().to_owned();
                let raw_key = obj.get("key").and_then(Value::as_str).unwrap_or_default().trim().to_owned();
                let key = if raw_key.is_empty() {
                    AppearanceTraitDef::key_from_label(&raw_label)
                } else {
                    AppearanceTraitDef::key_from_label(&raw_key)
                };
                if key.is_empty() {
                    return Err("each appearance trait needs a `key` or `label`".into());
                }
                let placeholder = obj.get("placeholder").and_then(Value::as_str).unwrap_or_default().trim().to_owned();
                let label = if raw_label.is_empty() { humanize(&key) } else { raw_label };
                AppearanceTraitDef { key, label, placeholder }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => {
                return Err("each appearance trait must be a string or { key, label, placeholder } object".into());
            }
        };
        if !seen.contains(&def.key) {
            seen.push(def.key.clone());
            out.push(def);
        }
    }
    Ok(out)
}

/// Serialize a species appearance table to frontmatter JSON (`None` if empty).
pub fn appearance_table_to_json(traits: &[AppearanceTraitDef]) -> Option<Value> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for def in traits {
        let label = def.label.trim();
        let key = if def.key.trim().is_empty() {
            AppearanceTraitDef::key_from_label(label)
        } else {
            AppearanceTraitDef::key_from_label(&def.key)
        };
        if key.is_empty() || seen.contains(&key) {
            continue;
        }
        seen.push(key.clone());
        let mut obj = serde_json::Map::new();
        obj.insert("key".into(), json!(key));
        if !label.is_empty() {
            obj.insert("label".into(), json!(label));
        }
        let placeholder = def.placeholder.trim();
        if !placeholder.is_empty() {
            obj.insert("placeholder".into(), json!(placeholder));
        }
        out.push(Value::Object(obj));
    }
    (!out.is_empty()).then_some(Value::Array(out))
}

/// The active appearance table resolved for a character or species.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAppearanceTable {
    /// Display name of the active table (e.g. `"Human (default)"` or `"Elf"`).
    pub source_name: String,
    /// Species entry ID if resolved from (or linked to) a species entry.
    pub species_id: Option<Slug>,
    /// `true` when backed by a custom table on a species entry, `false` when
    /// falling back to the built-in Human table.
    pub is_custom: bool,
    /// Ordered physical traits for the Appearance menu.
    pub traits: Vec<AppearanceTraitDef>,
}

impl ResolvedAppearanceTable {
    /// Built-in Human default appearance table.
    pub fn human_default() -> Self {
        Self {
            source_name: "Human (default)".into(),
            species_id: None,
            is_custom: false,
            traits: default_human_appearance_table(),
        }
    }
}

impl Project {
    /// Resolve the appearance table for a Codex entity, checking its `species`
    /// field (or a `human` species entry when unset) before falling back to the
    /// built-in Human appearance table.
    pub fn appearance_table_for_entity(&self, meta: &EntityMeta) -> ResolvedAppearanceTable {
        let species_id = meta
            .extra
            .get(SPECIES_KEY)
            .and_then(Value::as_str)
            .and_then(|s| Slug::new(s).ok());
        self.appearance_table_for_species(species_id.as_ref())
    }

    /// Resolve the appearance table for a given species ID (or default Human
    /// when `None` or when the species defines no custom table).
    pub fn appearance_table_for_species(&self, species_id: Option<&Slug>) -> ResolvedAppearanceTable {
        if let Some(sid) = species_id
            && let Some(species) = self.entity(sid)
        {
            let name = species.meta().name.clone();
            if let Some(val) = species.meta().extra.get(APPEARANCE_TABLE_KEY)
                && let Ok(traits) = parse_appearance_table(val)
                && !traits.is_empty()
            {
                return ResolvedAppearanceTable {
                    source_name: name,
                    species_id: Some(sid.clone()),
                    is_custom: true,
                    traits,
                };
            }
            return ResolvedAppearanceTable {
                source_name: format!("{name} (Human default)"),
                species_id: Some(sid.clone()),
                is_custom: false,
                traits: default_human_appearance_table(),
            };
        }
        if species_id.is_none()
            && let Ok(human_id) = Slug::new("human")
            && let Some(human) = self.entity(&human_id)
            && self.entity_type_is_or_subtype_of(&human.meta().kind, &Slug::new(SPECIES_KEY).expect("valid"))
            && let Some(val) = human.meta().extra.get(APPEARANCE_TABLE_KEY)
            && let Ok(traits) = parse_appearance_table(val)
            && !traits.is_empty()
        {
            return ResolvedAppearanceTable {
                source_name: human.meta().name.clone(),
                species_id: Some(human_id),
                is_custom: true,
                traits,
            };
        }
        ResolvedAppearanceTable {
            source_name: "Human (default)".into(),
            species_id: None,
            is_custom: false,
            traits: default_human_appearance_table(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_default_table_and_appearance_round_trip() {
        let table = default_human_appearance_table();
        assert!(table.iter().any(|t| t.key == "height"));
        assert!(table.iter().any(|t| t.key == "eye_color"));
        assert!(table.iter().any(|t| t.key == "hair_color"));
        assert!(table.iter().any(|t| t.key == "skin_color"));

        let mut val = AppearanceValue::default();
        val.traits.insert("height".into(), "5'9\"".into());
        val.traits.insert("eye_color".into(), "hazel".into());
        val.features.push(AppearanceFeature::new("Scar", "Across left eyebrow"));
        val.features.push(AppearanceFeature::new("Beauty mark", ""));

        let json = val.to_json().expect("non-empty");
        let parsed = AppearanceValue::from_json(&json).unwrap();
        assert_eq!(parsed, val);
        assert_eq!(
            parsed.summary(&table),
            "Height: 5'9\" · Eye color: hazel · Scar: Across left eyebrow · Beauty mark"
        );
    }

    #[test]
    fn species_table_resolves_for_linked_character() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let mara = project.create_entity(&Slug::new("character").unwrap(), "Mara").unwrap();
        let table = project.appearance_table_for_entity(project.entity(&mara).unwrap().meta());
        assert!(!table.is_custom);
        assert_eq!(table.source_name, "Human (default)");

        let dragonkin = project.create_entity(&Slug::new("species").unwrap(), "Dragonkin").unwrap();
        let custom = vec![
            AppearanceTraitDef::new("scale_color", "Scale color", "e.g. bronze"),
            AppearanceTraitDef::new("horn_shape", "Horn shape", "e.g. swept back"),
        ];
        let mut sp_meta = project.entity(&dragonkin).unwrap().meta().clone();
        sp_meta.extra.insert(APPEARANCE_TABLE_KEY.into(), appearance_table_to_json(&custom).unwrap());
        project.save_entity(sp_meta, "").unwrap();

        let mut char_meta = project.entity(&mara).unwrap().meta().clone();
        char_meta.extra.insert(SPECIES_KEY.into(), json!(dragonkin.as_str()));
        project.save_entity(char_meta, "").unwrap();

        let resolved = project.appearance_table_for_entity(project.entity(&mara).unwrap().meta());
        assert!(resolved.is_custom);
        assert_eq!(resolved.source_name, "Dragonkin");
        assert_eq!(resolved.species_id.as_ref(), Some(&dragonkin));
        assert_eq!(resolved.traits.len(), 2);
        assert_eq!(resolved.traits[0].key, "scale_color");
    }
}
