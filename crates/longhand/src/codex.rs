//! Codex data the views share: short descriptions of entities for
//! hover cards, pickers and the inspector.

use std::collections::BTreeMap;
use std::ops::Deref;
use std::rc::Rc;

use longhand_core::entity::{ALIASES_KEY, CHANGES_KEY, EntityMeta, FieldKind, NAME_KEY, humanize};
use longhand_core::mentions::rename::format_field_value;
use longhand_core::story::Calendars;
use longhand_core::{Project, Slug};
use serde_json::Value;

use crate::create::Types;

/// One linkable field value on an [`EntityCard`], used by the field-link
/// picker, hover cards, and manual-link drift detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardField {
    /// Stable field key (`"first_name"`, `"last_name"`, `"aliases"`, `"born"`, …).
    pub key: String,
    /// Human-readable label (`"First name"`, `"Alias"`, `"Born"`, …).
    pub label: String,
    /// Formatted current value (e.g. `"Michael"`, `"Mike"`, `"10 April 1990"`).
    pub value: String,
    /// For list fields like `aliases`, the exact list item (`Some("Mike")`).
    pub item_value: Option<String>,
    /// Whether this field is a calendar date.
    pub is_date: bool,
    /// Alternate yearless forms for dates (`"April 10"`, `"10 April"`), used
    /// for picker matching and drift detection.
    pub alt_values: Vec<String>,
}

impl CardField {
    /// Whether `text` (from prose) matches this field's current value or one
    /// of its date alternate spellings (case-insensitively).
    pub fn matches_prose(&self, text: &str) -> bool {
        let needle = text.trim();
        if needle.is_empty() || self.value.is_empty() {
            return false;
        }
        self.value.eq_ignore_ascii_case(needle)
            || self.alt_values.iter().any(|alt| alt.eq_ignore_ascii_case(needle))
    }

    /// Best-effort prose update when a manual field link has drifted from this
    /// field's current value.
    pub fn suggested_update(&self, prose: &str) -> Option<String> {
        if self.value.is_empty() || self.matches_prose(prose) {
            return None;
        }
        if self.is_date
            && !self.alt_values.is_empty()
            && prose.chars().any(|c| c.is_ascii_digit())
            && !looks_like_has_year(prose)
        {
            let month_first = prose.trim_start().chars().next().is_some_and(char::is_alphabetic);
            let chosen = if month_first { self.alt_values.first() } else { self.alt_values.get(1) };
            if let Some(alt) = chosen {
                return Some(alt.clone());
            }
        }
        Some(longhand_core::search::matching_case(prose, &self.value))
    }
}

fn looks_like_has_year(prose: &str) -> bool {
    prose
        .split(|c: char| !c.is_ascii_digit())
        .any(|digits| digits.len() >= 3)
}

/// What a view needs to show an entity without the project.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityCard {
    pub id: Slug,
    pub name: String,
    pub type_id: Slug,
    /// Ancestor type IDs (parent, grandparent, …) for subtype matching.
    pub ancestor_types: Vec<Slug>,
    /// The type's display name ("Character" or "Character › Main").
    pub type_name: String,
    pub aliases: Vec<String>,
    /// The `summary` field if set, else the first paragraph of the sheet's
    /// prose, trimmed to a few sentences. May be empty.
    pub summary: String,
    /// When resolved in a scene's time context, a short note on what changed
    /// (e.g. `"Was Mara Voss · from The Wedding"`).
    pub time_note: Option<String>,
    /// Linkable field values on this entry (for field-level links and drift checks).
    pub fields: Vec<CardField>,
}

impl EntityCard {
    /// Whether this entity's type is `target` or a subtype of `target`.
    pub fn matches_type(&self, target: &Slug) -> bool {
        &self.type_id == target || self.ancestor_types.iter().any(|a| a == target)
    }

    /// Look up a linkable field by key (and optional item value for `aliases`).
    pub fn field(&self, key: &str, item: Option<&str>) -> Option<&CardField> {
        if let Some(item) = item {
            self.fields
                .iter()
                .find(|f| f.key == key && f.item_value.as_deref() == Some(item))
                .or_else(|| self.fields.iter().find(|f| f.key == key))
        } else {
            self.fields.iter().find(|f| f.key == key)
        }
    }

    /// True if any field on this card matches `text`.
    pub fn has_matching_field(&self, text: &str) -> bool {
        self.fields.iter().any(|f| f.matches_prose(text))
    }
}

/// All entities, by id, and the types there are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cards {
    cards: Rc<BTreeMap<Slug, EntityCard>>,
    pub types: Types,
    /// The novel's calendars, for the date fields.
    pub calendars: Rc<Calendars>,
}

impl Cards {
    pub fn new(cards: BTreeMap<Slug, EntityCard>, types: Types) -> Self {
        Self { cards: Rc::new(cards), types, calendars: Rc::default() }
    }

    /// Cheap pointer-identity check for detecting unchanged Codex snapshots.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.cards, &other.cards) && Rc::ptr_eq(&self.calendars, &other.calendars)
    }
}

impl Deref for Cards {
    type Target = BTreeMap<Slug, EntityCard>;

    fn deref(&self) -> &Self::Target {
        &self.cards
    }
}

/// Cards for every entity in the project.
pub fn cards(project: &Project) -> Cards {
    let mut type_meta: std::collections::HashMap<&Slug, (String, Vec<Slug>)> = std::collections::HashMap::new();
    for (kind, _) in project.entity_types() {
        type_meta.insert(kind, (project.entity_type_breadcrumb(kind), project.entity_type_ancestors(kind)));
    }
    let mut out = BTreeMap::new();
    for (id, entity) in project.entities() {
        let meta = entity.meta();
        let (type_name, ancestor_types) = type_meta
            .get(&meta.kind)
            .cloned()
            .unwrap_or_else(|| (meta.kind.to_string(), Vec::new()));
        let summary = meta
            .extra
            .get("summary")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| first_paragraph(entity.prose()));
        let fields = card_fields(project, meta, None);
        out.insert(
            id.clone(),
            EntityCard {
                id: id.clone(),
                name: meta.name.clone(),
                type_id: meta.kind.clone(),
                ancestor_types,
                type_name,
                aliases: meta.aliases.clone(),
                summary,
                time_note: None,
                fields,
            },
        );
    }
    Cards { calendars: Rc::new(project.calendars().clone()), ..Cards::new(out, Types::of(project)) }
}

/// Cards resolved as of `scene_id` (using story time when dated, else reading
/// order). Entries without timed changes reuse `base` directly in O(1).
pub fn cards_for_document(project: &Project, base: &Cards, scene_id: &Slug) -> Cards {
    let any_timed = project.entities().any(|(_, e)| !e.meta().changes.is_empty());
    if !any_timed {
        return base.clone();
    }
    let reading = project.reading_order();
    let timeline = project.timeline();
    let point = longhand_core::entity::StoryPoint::Scene(scene_id.clone());
    let mut out = BTreeMap::new();
    for (id, card) in base.iter() {
        let Some(entity) = project.entity(id) else {
            out.insert(id.clone(), card.clone());
            continue;
        };
        let meta = entity.meta();
        if meta.changes.is_empty() {
            out.insert(id.clone(), card.clone());
            continue;
        }
        let resolved = longhand_core::entity::resolve_entity_at_with(project, &timeline, &reading, meta, &point);
        let summary = resolved
            .field_value("summary")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| card.summary.clone());
        let mut notes = Vec::new();
        if resolved.name_changed {
            let from = resolved
                .name_change_index
                .and_then(|i| meta.changes.get(i))
                .map(|c| format!(" · from {}", c.from.display(project)))
                .unwrap_or_default();
            notes.push(format!("Was {}{from}", meta.name));
        }
        for (key, fv) in resolved.changed_fields() {
            if matches!(key, "name" | "first_name" | "last_name" | "aliases" | "summary") {
                continue;
            }
            let label = humanize(key);
            let val = match &fv.value {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Bool(b)) => if *b { "Yes".into() } else { "No".into() },
                Some(other) => other.to_string(),
                None => "cleared".into(),
            };
            notes.push(format!("{label}: {val}"));
        }
        let aliases = resolved.aliases();
        let fields = card_fields(project, meta, Some(&resolved));
        let time_note = (!notes.is_empty()).then(|| notes.join(" · "));
        out.insert(
            id.clone(),
            EntityCard {
                name: resolved.display_name,
                aliases,
                summary,
                time_note,
                fields,
                ..card.clone()
            },
        );
    }
    Cards { calendars: base.calendars.clone(), ..Cards::new(out, base.types.clone()) }
}

fn card_fields(
    project: &Project,
    meta: &EntityMeta,
    resolved: Option<&longhand_core::entity::ResolvedEntity>,
) -> Vec<CardField> {
    let ty = project.resolved_entity_type(&meta.kind);
    let mut out = Vec::new();
    let display_name = resolved.map_or(meta.name.as_str(), |r| r.display_name.as_str()).trim();
    if !display_name.is_empty() {
        out.push(CardField {
            key: NAME_KEY.to_owned(),
            label: "Name".to_owned(),
            value: display_name.to_owned(),
            item_value: None,
            is_date: false,
            alt_values: Vec::new(),
        });
    }

    let aliases: Vec<String> = resolved.map_or_else(|| meta.aliases.clone(), |r| r.aliases());
    let mut seen_keys = std::collections::BTreeSet::new();
    seen_keys.insert(NAME_KEY.to_owned());
    seen_keys.insert(ALIASES_KEY.to_owned());
    seen_keys.insert(CHANGES_KEY.to_owned());

    let push_field = |out: &mut Vec<CardField>, key: &str, label: String, kind: FieldKind, val: Option<&Value>| {
        if matches!(
            kind,
            FieldKind::Facts
                | FieldKind::Knowledge
                | FieldKind::AppearanceTable
                | FieldKind::Lexicon
                | FieldKind::Travel
        ) {
            return;
        }
        let Some(val) = val else { return };
        let formatted = format_field_value(project, kind, val);
        if formatted.is_empty() {
            return;
        }
        let alt_values = if kind == FieldKind::Date { date_alt_values(project, val) } else { Vec::new() };
        out.push(CardField {
            key: key.to_owned(),
            label,
            value: formatted,
            item_value: None,
            is_date: kind == FieldKind::Date,
            alt_values,
        });
    };

    if let Some(ty) = &ty {
        for def in &ty.fields {
            if def.key == ALIASES_KEY {
                for alias in &aliases {
                    let trimmed = alias.trim();
                    if !trimmed.is_empty() {
                        out.push(CardField {
                            key: ALIASES_KEY.to_owned(),
                            label: "Alias".to_owned(),
                            value: trimmed.to_owned(),
                            item_value: Some(trimmed.to_owned()),
                            is_date: false,
                            alt_values: Vec::new(),
                        });
                    }
                }
                continue;
            }
            if def.key == "summary" || !seen_keys.insert(def.key.clone()) {
                continue;
            }
            let val = match resolved {
                Some(r) => r.field_value(&def.key),
                None => meta.extra.get(&def.key),
            };
            push_field(&mut out, &def.key, def.label(), def.kind, val);
        }
    } else {
        for alias in &aliases {
            let trimmed = alias.trim();
            if !trimmed.is_empty() {
                out.push(CardField {
                    key: ALIASES_KEY.to_owned(),
                    label: "Alias".to_owned(),
                    value: trimmed.to_owned(),
                    item_value: Some(trimmed.to_owned()),
                    is_date: false,
                    alt_values: Vec::new(),
                });
            }
        }
    }

    for (key, val) in &meta.extra {
        if key == "summary" || !seen_keys.insert(key.clone()) {
            continue;
        }
        let val = match resolved {
            Some(r) => r.field_value(key),
            None => Some(val),
        };
        push_field(&mut out, key, humanize(key), FieldKind::Text, val);
    }

    out
}

fn date_alt_values(project: &Project, val: &Value) -> Vec<String> {
    let (at, cal) = match val {
        Value::String(s) => (s.trim(), None),
        Value::Object(map) => {
            let Some(at) = map.get("at").and_then(Value::as_str) else { return Vec::new() };
            let cal = map
                .get("calendar")
                .and_then(Value::as_str)
                .and_then(|s| Slug::new(s.trim()).ok());
            (at.trim(), cal)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) => return Vec::new(),
    };
    let Ok(span) = project.calendars().span(at, cal.as_ref()) else {
        return Vec::new();
    };
    vec![
        project.calendars().format_month_day(span.start, cal.as_ref(), true),
        project.calendars().format_month_day(span.start, cal.as_ref(), false),
    ]
}

/// The first non-heading paragraph of `prose`, at most ~300 characters.
fn first_paragraph(prose: &str) -> String {
    let para = prose
        .split("\n\n")
        .map(str::trim)
        .find(|p| !p.is_empty() && !p.starts_with('#'))
        .unwrap_or("");
    let para = para.split_whitespace().collect::<Vec<_>>().join(" ");
    if para.chars().count() <= 300 {
        return para;
    }
    let cut: String = para.chars().take(300).collect();
    let kept = cut.rfind(' ').and_then(|end| cut.get(..end)).unwrap_or(&cut);
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    #[test]
    fn first_paragraph_skips_headings_and_trims() {
        assert_eq!(super::first_paragraph("\n## Voice\n\nDry,   wry.\nShort.\n\nMore."), "Dry, wry. Short.");
        let long = "word ".repeat(100);
        assert!(super::first_paragraph(&long).ends_with('…'));
    }
}
