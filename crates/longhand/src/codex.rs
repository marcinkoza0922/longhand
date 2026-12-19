//! Codex data the views share: short descriptions of entities for
//! hover cards, pickers and the inspector.

use std::collections::BTreeMap;
use std::ops::Deref;
use std::rc::Rc;

use longhand_core::story::Calendars;
use longhand_core::{Project, Slug};

use crate::create::Types;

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
}

impl EntityCard {
    /// Whether this entity's type is `target` or a subtype of `target`.
    pub fn matches_type(&self, target: &Slug) -> bool {
        &self.type_id == target || self.ancestor_types.iter().any(|a| a == target)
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
            },
        );
    }
    Cards { calendars: Rc::new(project.calendars().clone()), ..Cards::new(out, Types::of(project)) }
}

/// Cards resolved as of `scene_id` (using story time when dated, else reading
/// order). Entries without timed changes reuse `base` directly in O(1).
pub fn cards_for_scene(project: &Project, base: &Cards, scene_id: &Slug) -> Cards {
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
            let label = longhand_core::entity::humanize(key);
            let val = match &fv.value {
                Some(serde_json::Value::String(s)) => s.clone(),
                Some(serde_json::Value::Bool(b)) => if *b { "Yes".into() } else { "No".into() },
                Some(other) => other.to_string(),
                None => "cleared".into(),
            };
            notes.push(format!("{label}: {val}"));
        }
        let aliases = resolved.aliases();
        let time_note = (!notes.is_empty()).then(|| notes.join(" · "));
        out.insert(
            id.clone(),
            EntityCard {
                name: resolved.display_name,
                aliases,
                summary,
                time_note,
                ..card.clone()
            },
        );
    }
    Cards { calendars: base.calendars.clone(), ..Cards::new(out, base.types.clone()) }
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
