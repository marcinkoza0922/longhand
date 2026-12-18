//! Genre and world-setting Codex schema presets offered when creating a new project.

use crate::Slug;
use crate::entity::{DEFAULT_TYPES, EntityType, FieldDef, FieldKind};

/// Broad genre categories that tailor the initial Codex entity types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GenrePreset {
    #[default]
    General,
    Fantasy,
    SciFi,
    Mystery,
    Historical,
    Nonfiction,
}

impl GenrePreset {
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Fantasy,
        Self::SciFi,
        Self::Mystery,
        Self::Historical,
        Self::Nonfiction,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::General => "General fiction",
            Self::Fantasy => "Fantasy",
            Self::SciFi => "Science fiction",
            Self::Mystery => "Mystery & thriller",
            Self::Historical => "Historical",
            Self::Nonfiction => "Nonfiction",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::General => "Characters, Places, Items, and Factions",
            Self::Fantasy => "Adds Magic, Creatures, and Lore",
            Self::SciFi => "Adds Technology, Vessels, and Species",
            Self::Mystery => "Adds Clues and Leads alongside Characters and Places",
            Self::Historical => "Adds Period Notes and Alternate History",
            Self::Nonfiction => "People, Places, Concepts, and Sources",
        }
    }
}

/// Whether the project takes place in the real world or an invented setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorldSetting {
    #[default]
    RealWorld,
    SecondaryWorld,
}

impl WorldSetting {
    pub const ALL: [Self; 2] = [Self::RealWorld, Self::SecondaryWorld];

    pub const fn label(self) -> &'static str {
        match self {
            Self::RealWorld => "Real world",
            Self::SecondaryWorld => "Another world",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::RealWorld => "Standard Gregorian calendar and real-world baseline",
            Self::SecondaryWorld => "Adds worldbuilding types (Lore, Cultures / Species) for invented settings",
        }
    }
}

/// Build the recommended starter Codex entity types for `(genre, world)`.
pub fn codex_preset_types(genre: GenrePreset, world: WorldSetting) -> Vec<(Slug, EntityType)> {
    let mut types = default_parsed_types();

    match genre {
        GenrePreset::General => {
            if world == WorldSetting::SecondaryWorld {
                types.push(make_type(
                    "lore",
                    "Lore",
                    "lore",
                    "book-open",
                    vec![
                        text_field("era", "Era / Period"),
                        longtext_field("summary", "Summary"),
                        facts_field(),
                    ],
                ));
                types.push(make_type(
                    "culture",
                    "Culture",
                    "cultures",
                    "globe",
                    vec![
                        text_field("region", "Region"),
                        longtext_field("customs", "Customs & traditions"),
                        facts_field(),
                    ],
                ));
            }
        }
        GenrePreset::Fantasy => {
            types.push(make_type(
                "magic",
                "Magic",
                "magic",
                "sparkles",
                vec![
                    text_field("cost", "Cost / limit"),
                    longtext_field("rules", "How it works"),
                    facts_field(),
                ],
            ));
            types.push(make_type(
                "creature",
                "Creature",
                "creatures",
                "paw-print",
                vec![
                    text_field("habitat", "Habitat"),
                    longtext_field("traits", "Traits & behavior"),
                    facts_field(),
                ],
            ));
            if world == WorldSetting::SecondaryWorld {
                types.push(make_type(
                    "lore",
                    "Lore",
                    "lore",
                    "book-open",
                    vec![
                        text_field("era", "Era / Age"),
                        longtext_field("summary", "Summary"),
                        facts_field(),
                    ],
                ));
            }
        }
        GenrePreset::SciFi => {
            types.push(make_type(
                "technology",
                "Technology",
                "technology",
                "cpu",
                vec![
                    text_field("limits", "Constraints"),
                    longtext_field("function", "How it works"),
                    facts_field(),
                ],
            ));
            types.push(make_type(
                "vessel",
                "Vessel",
                "vessels",
                "rocket",
                vec![
                    text_field("class", "Class"),
                    ref_field("captain", "Captain / Owner", "character"),
                    facts_field(),
                ],
            ));
            if world == WorldSetting::SecondaryWorld {
                types.push(make_type(
                    "species",
                    "Species",
                    "species",
                    "globe",
                    vec![
                        text_field("homeworld", "Homeworld"),
                        longtext_field("traits", "Traits & culture"),
                        facts_field(),
                    ],
                ));
            }
        }
        GenrePreset::Mystery => {
            types.push(make_type(
                "clue",
                "Clue",
                "clues",
                "search",
                vec![
                    enum_field("status", "Status", &["Unexamined", "Investigating", "Verified", "Red herring"]),
                    ref_field("found_at", "Found at", "place"),
                    ref_field("linked_to", "Points to", "character"),
                    facts_field(),
                ],
            ));
            types.push(make_type(
                "lead",
                "Lead",
                "leads",
                "compass",
                vec![
                    enum_field("status", "Status", &["Open", "Dead end", "Solved"]),
                    longtext_field("summary", "Summary"),
                    facts_field(),
                ],
            ));
        }
        GenrePreset::Historical => {
            types.push(make_type(
                "era-note",
                "Period Note",
                "period-notes",
                "scroll-text",
                vec![
                    text_field("year", "Year / Era"),
                    longtext_field("details", "Historical details"),
                    text_field("source", "Reference / Source"),
                    facts_field(),
                ],
            ));
            if world == WorldSetting::SecondaryWorld {
                types.push(make_type(
                    "lore",
                    "Alternate History",
                    "alternate-history",
                    "book-open",
                    vec![
                        text_field("divergence", "Point of divergence"),
                        longtext_field("consequences", "Consequences"),
                        facts_field(),
                    ],
                ));
            }
        }
        GenrePreset::Nonfiction => {
            types.retain(|(id, _)| matches!(id.as_str(), "place" | "location" | "institution"));
            types.insert(
                0,
                make_type(
                    "person",
                    "Person",
                    "people",
                    "user",
                    vec![
                        text_field("role", "Role / Profession"),
                        text_field("era", "Dates / Era"),
                        fact_section("relationships", "Relationships", "relationships"),
                        fact_section("preferences", "Likes & dislikes", "preferences"),
                        fact_section("affiliations", "Places & affiliations", "affiliations"),
                        facts_field(),
                        knowledge_field(),
                    ],
                ),
            );
            types.push(make_type(
                "concept",
                "Concept",
                "concepts",
                "lightbulb",
                vec![longtext_field("definition", "Definition"), facts_field()],
            ));
            types.push(make_type(
                "source",
                "Source",
                "sources",
                "book-open",
                vec![
                    text_field("author", "Author"),
                    text_field("year", "Year"),
                    text_field("citation", "Citation / URL"),
                    facts_field(),
                ],
            ));
        }
    }

    types
}

/// Build a blank custom Codex entity type for quick addition during project setup.
pub fn custom_entity_type(id: Slug, name: &str, plural: Slug) -> (Slug, EntityType) {
    let ty = EntityType {
        id: Some(id.clone()),
        name: name.to_owned(),
        plural,
        icon: Some("file-text".to_owned()),
        parent: None,
        disabled_fields: Vec::new(),
        fields: vec![longtext_field("summary", "Summary"), facts_field()],
        extra: toml::Table::new(),
    };
    (id, ty)
}

fn default_parsed_types() -> Vec<(Slug, EntityType)> {
    DEFAULT_TYPES
        .iter()
        .filter_map(|(id, text)| {
            let slug = Slug::new(*id).ok()?;
            let mut ty: EntityType = toml::from_str(text).ok()?;
            ty.id = Some(slug.clone());
            Some((slug, ty))
        })
        .collect()
}

fn make_type(id: &str, name: &str, plural: &str, icon: &str, fields: Vec<FieldDef>) -> (Slug, EntityType) {
    let slug = Slug::new(id).expect("preset type id is a valid slug");
    let plural = Slug::new(plural).expect("preset plural is a valid slug");
    let ty = EntityType {
        id: Some(slug.clone()),
        name: name.to_owned(),
        plural,
        icon: Some(icon.to_owned()),
        parent: None,
        disabled_fields: Vec::new(),
        fields,
        extra: toml::Table::new(),
    };
    (slug, ty)
}

fn text_field(key: &str, label: &str) -> FieldDef {
    let mut f = FieldDef::new(key, FieldKind::Text);
    f.name = label.to_owned();
    f
}

fn longtext_field(key: &str, label: &str) -> FieldDef {
    let mut f = FieldDef::new(key, FieldKind::Longtext);
    f.name = label.to_owned();
    f
}

fn enum_field(key: &str, label: &str, options: &[&str]) -> FieldDef {
    let mut f = FieldDef::new(key, FieldKind::Enum);
    f.name = label.to_owned();
    f.options = options.iter().map(|s| (*s).to_owned()).collect();
    f
}

fn ref_field(key: &str, label: &str, target: &str) -> FieldDef {
    let mut f = FieldDef::new(key, FieldKind::Ref);
    f.name = label.to_owned();
    f.to = Some(Slug::new(target).expect("preset target is a valid slug"));
    f
}

fn fact_section(key: &str, label: &str, category: &str) -> FieldDef {
    let mut f = FieldDef::new(key, FieldKind::Facts);
    f.name = label.to_owned();
    f.category = Some(category.to_owned());
    f
}

fn facts_field() -> FieldDef {
    let mut f = FieldDef::new("facts", FieldKind::Facts);
    f.name = "Other facts".to_owned();
    f
}

fn knowledge_field() -> FieldDef {
    let mut f = FieldDef::new("knowledge", FieldKind::Knowledge);
    f.name = "Knowledge".to_owned();
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_genre_and_world_preset_creates_a_clean_project() {
        let dir = tempfile::tempdir().unwrap();
        for (i, genre) in GenrePreset::ALL.into_iter().enumerate() {
            for (j, world) in WorldSetting::ALL.into_iter().enumerate() {
                let types = codex_preset_types(genre, world);
                assert!(!types.is_empty(), "{genre:?} / {world:?} should have types");
                for (id, ty) in &types {
                    let knowledge_count = ty.fields.iter().filter(|f| f.kind == FieldKind::Knowledge).count();
                    assert!(knowledge_count <= 1, "{id} has more than one knowledge field");
                }
                let p = crate::Project::create_with_setup(
                    dir.path().join(format!("p-{i}-{j}")),
                    "Test",
                    crate::levels::ProjectPreset::ActChapter,
                    &[],
                    &types,
                )
                .unwrap();
                assert!(p.problems.is_empty(), "{genre:?}/{world:?} problems: {:?}", p.problems);
            }
        }
    }
}
