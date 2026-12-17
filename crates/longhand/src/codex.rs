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
    let mut out = BTreeMap::new();
    for (id, entity) in project.entities() {
        let meta = entity.meta();
        let type_name = project
            .entity_type(&meta.kind)
            .map(|_| project.entity_type_breadcrumb(&meta.kind))
            .unwrap_or_else(|| meta.kind.to_string());
        let ancestor_types = project.entity_type_ancestors(&meta.kind);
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
            },
        );
    }
    Cards { calendars: Rc::new(project.calendars().clone()), ..Cards::new(out, Types::of(project)) }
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
