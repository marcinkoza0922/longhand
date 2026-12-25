//! Genre and world-setting Codex schema presets offered when creating a new project.
//!
//! Every preset keeps all 16 built-in top-level types and the 3 default
//! character subtypes, customizing only `show_when_empty` and adding optional
//! starter subtypes.

use crate::Slug;
use crate::entity::{EntityType, FieldDef, FieldKind, builtins};

/// Broad genre categories that tailor which built-in types and starter subtypes
/// are shown in a new project.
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
            Self::General => "Characters, Locations, and Events",
            Self::Fantasy => "Shows Magic, Races, Creatures, and Plants",
            Self::SciFi => "Shows Technology, Vehicles, Races, and Starship subtype",
            Self::Mystery => "Shows Items, Factions, and adds Clues and Leads subtypes",
            Self::Historical => "Shows Polities, Institutions, Cultures, and Period Note subtype",
            Self::Nonfiction => "Shows Institutions, Concepts, and Source subtype",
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
            Self::SecondaryWorld => "Shows Polities, Cultures, Races, and Languages with Lore subtype",
        }
    }
}

/// Build the starter Codex entity types for `(genre, world)`.
///
/// Always includes all 16 built-in top-level types plus the 3 default
/// character subtypes. Genre and world settings only toggle `show_when_empty`
/// on relevant built-ins and append starter subtypes.
pub fn codex_preset_types(genre: GenrePreset, world: WorldSetting) -> Vec<(Slug, EntityType)> {
    let mut types = builtins::builtin_types();
    types.extend(builtins::default_subtypes());

    let show = |types: &mut Vec<(Slug, EntityType)>, ids: &[&str]| {
        for (id, ty) in types.iter_mut() {
            if ids.contains(&id.as_str()) {
                ty.show_when_empty = Some(true);
            }
        }
    };

    match genre {
        GenrePreset::General => {
            if world == WorldSetting::SecondaryWorld {
                show(&mut types, &["polity", "culture", "race", "language"]);
                types.push(make_subtype(
                    "concept",
                    "concept-lore",
                    "Lore",
                    "lore",
                    vec![text_field("era", "Era / Period")],
                ));
            }
        }
        GenrePreset::Fantasy => {
            show(&mut types, &["magic", "race", "creature", "plant"]);
            if world == WorldSetting::SecondaryWorld {
                show(&mut types, &["polity", "culture"]);
                types.push(make_subtype(
                    "concept",
                    "concept-lore",
                    "Lore",
                    "lore",
                    vec![text_field("era", "Era / Age")],
                ));
            }
        }
        GenrePreset::SciFi => {
            show(&mut types, &["technology", "vehicle", "race", "creature", "polity"]);
            types.push(make_subtype(
                "vehicle",
                "vehicle-starship",
                "Starship",
                "starships",
                Vec::new(),
            ));
        }
        GenrePreset::Mystery => {
            show(&mut types, &["item", "faction"]);
            types.push(make_subtype(
                "item",
                "item-clue",
                "Clue",
                "clues",
                vec![
                    enum_field("status", "Status", &["Unexamined", "Investigating", "Verified", "Red herring"]),
                    ref_field("found_at", "Found at", "location"),
                    ref_field("linked_to", "Points to", "character"),
                ],
            ));
            types.push(make_subtype(
                "concept",
                "concept-lead",
                "Lead",
                "leads",
                vec![enum_field("status", "Status", &["Open", "Dead end", "Solved"])],
            ));
        }
        GenrePreset::Historical => {
            show(&mut types, &["polity", "institution", "culture"]);
            types.push(make_subtype(
                "concept",
                "concept-period-note",
                "Period Note",
                "period-notes",
                vec![text_field("year", "Year / Era"), text_field("source", "Reference / Source")],
            ));
            if world == WorldSetting::SecondaryWorld {
                types.push(make_subtype(
                    "concept",
                    "concept-alternate-history",
                    "Alternate History",
                    "alternate-history",
                    vec![
                        text_field("divergence", "Point of divergence"),
                        longtext_field("consequences", "Consequences"),
                    ],
                ));
            }
        }
        GenrePreset::Nonfiction => {
            show(&mut types, &["institution", "concept"]);
            types.push(make_subtype(
                "concept",
                "concept-source",
                "Source",
                "sources",
                vec![
                    text_field("author", "Author"),
                    text_field("year", "Year"),
                    text_field("citation", "Citation / URL"),
                ],
            ));
        }
    }

    types
}

/// Build a blank custom Codex subtype under `parent` for quick addition during project setup.
pub fn custom_entity_subtype(parent: Slug, id: Slug, name: &str, plural: Slug) -> (Slug, EntityType) {
    let ty = EntityType {
        id: Some(id.clone()),
        name: name.to_owned(),
        plural,
        icon: None,
        parent: Some(parent),
        hidden_fields: Vec::new(),
        shown_fields: Vec::new(),
        no_auto_link: false,
        show_when_empty: None,
        fields: Vec::new(),
        extra: toml::Table::new(),
    };
    (id, ty)
}

fn make_subtype(
    parent: &str,
    id: &str,
    name: &str,
    plural: &str,
    fields: Vec<FieldDef>,
) -> (Slug, EntityType) {
    let slug = Slug::new(id).expect("preset subtype id is a valid slug");
    let plural = Slug::new(plural).expect("preset plural is a valid slug");
    let parent = Slug::new(parent).expect("preset parent id is a valid slug");
    let ty = EntityType {
        id: Some(slug.clone()),
        name: name.to_owned(),
        plural,
        icon: None,
        parent: Some(parent),
        hidden_fields: Vec::new(),
        shown_fields: Vec::new(),
        no_auto_link: false,
        show_when_empty: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_genre_and_world_preset_creates_a_clean_project() {
        let dir = tempfile::tempdir().unwrap();
        for (i, genre) in GenrePreset::ALL.into_iter().enumerate() {
            for (j, world) in WorldSetting::ALL.into_iter().enumerate() {
                let types = codex_preset_types(genre, world);
                assert!(types.len() >= 19, "{genre:?} / {world:?} should have all 16 built-ins + 3 character subtypes");
                for builtin_id in builtins::BUILTIN_IDS {
                    assert!(
                        types.iter().any(|(id, _)| id.as_str() == *builtin_id),
                        "{genre:?}/{world:?} missing built-in {builtin_id}"
                    );
                }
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
