//! The registry's novel settings against `longhand.toml`'s types: every key
//! the manifest takes has an entry (or is said not to be a setting), every
//! entry's key, choices, bounds and default are ones it takes.
//!
//! The manifest's sections keep unknown keys (`#[serde(flatten)]`), which
//! hides their fields from `keys::keys_of`. So the keys are read from a
//! manifest with every field set instead, written out in full below: a new
//! field doesn't compile until it is added there, and then fails this test
//! until it has a registry entry.

use longhand_core::Slug;
use longhand_core::levels::{Levels, ManuscriptSettings};
use longhand_core::manifest::{
    AgentSettings, ExportSettings, Goals, IgnoredDiagnostic, LanguageSettings, Manifest,
    NarrationStyle, NarrativeTense, QuoteStyle, SINGLE_FORMAT, StyleSettings, ThoughtStyle,
    TimelineSettings, Versioning, WorldType,
};
use longhand_core::research::{Convert, Downscale, ImageOverrides};
use longhand_core::scene::DocumentStatus;

use crate::settings::file;
use crate::settings::keys::keys_under;
use crate::settings::registry::{self, Control, GIT_REMOTE, Lit, Scope};

/// Keys of `longhand.toml` that aren't settings: the project's identity,
/// ignored grammar
/// issues (managed inline from the diagnostic card, menu or command).
const NOT_SETTINGS: &[&str] = &["format", "id", "language.ignored"];

/// Levels that aren't the default.
fn levels() -> Levels {
    Levels::from_chain(&["Act", "Scene group"], None)
}

/// A manifest with every field set, so that writing it names every key.
fn full_manifest() -> Manifest {
    let slug = |s: &str| Slug::new(s).unwrap();
    Manifest {
        color_palette: Default::default(),
        styles: Default::default(),
        templates: longhand_core::templates::Templates {
            offer: longhand_core::templates::Offers {
                chapters: vec![slug("default")],
                scenes: vec![slug("default")],
            },
            ..Default::default()
        },
        format: SINGLE_FORMAT,
        id: uuid::Uuid::nil(),
        title: "Harbour".into(),
        author: "Mara Voss".into(),
        versioning: Versioning {
            max_file_mb: 5.,
            max_binaries_mb: 50.,
            allow_large: vec!["a.png".into()],
            auto_push: true,
        },
        manuscript: ManuscriptSettings {
            levels: levels(),
            stage: Some(longhand_core::levels::Stage::Plan),
            numbering_scope: longhand_core::levels::NumberingScope::DirectParent,
            style: StyleSettings {
                narration: Some(NarrationStyle::ThirdLimited),
                tense: Some(NarrativeTense::Past),
                world_type: Some(WorldType::Historical),
                setting: Some("1920s London".into()),
                quotes: Some(QuoteStyle::Single),
                thoughts: Some(ThoughtStyle::Plain),
                tone: Some("Dry, restrained".into()),
                extra: toml::Table::new(),
            },
            agent: AgentSettings {
                guidelines: Some(vec!["anachronisms".into()]),
                instructions: Some("Keep it tight.".into()),
                extra: toml::Table::new(),
            },
            ..ManuscriptSettings::default()
        },
        language: LanguageSettings {
            dialect: Some("british".into()),
            dictionary: vec!["Calder".into()],
            disabled_rules: vec!["Dashes".into()],
            enabled_rules: vec!["AvoidCurses".into()],
            ignored: vec![IgnoredDiagnostic {
                rule: "AnA".into(),
                text: "a apple".into(),
            }],
            check_tense: false,
        },
        timeline: TimelineSettings {
            calendar: Some(slug("reckoning")),
            extra: toml::Table::new(),
        },
        goals: Goals {
            words: Some(90_000),
            deadline: Some("2027-06-30".into()),
            daily: Some(1_000),
            session: Some(500),
            extra: toml::Table::new(),
        },
        export: ExportSettings {
            byline: "M. K. Hale".into(),
            scene_break: Some("#".into()),
            include: Some(DocumentStatus::Revised),
            cover: Some("research/cover.jpg".into()),
            extra: toml::Table::new(),
        },
        images: ImageOverrides {
            convert: Some(Convert::Webp),
            downscale: Some(Downscale::Max(1920)),
            quality: Some(80),
            extra: toml::Table::new(),
        },
        extra: toml::Table::new(),
    }
}

/// The dotted keys of every value in `table` that isn't a table.
fn leaf_keys(table: &toml::Table, prefix: &str, out: &mut Vec<String>) {
    for (key, value) in table {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            toml::Value::Table(inner) => leaf_keys(inner, &path, out),
            toml::Value::String(_)
            | toml::Value::Integer(_)
            | toml::Value::Float(_)
            | toml::Value::Boolean(_)
            | toml::Value::Datetime(_)
            | toml::Value::Array(_) => out.push(path),
        }
    }
}

/// A new manifest's table, as `longhand.toml` starts.
fn minimal() -> toml::Table {
    // The same id every time, so two tables compare by their settings.
    let manifest = Manifest {
        id: uuid::Uuid::nil(),
        ..Manifest::new("Harbour")
    };
    match toml::Value::try_from(manifest) {
        Ok(toml::Value::Table(table)) => table,
        other => panic!("{other:?}"),
    }
}

/// `minimal()` with `key` set to `value`, read as a manifest.
fn with_value(key: &str, value: Option<toml::Value>) -> Result<Manifest, String> {
    let mut table = minimal();
    file::set(&mut table, key, value);
    toml::Value::Table(table)
        .try_into()
        .map_err(|e: toml::de::Error| e.to_string())
}

#[test]
fn the_registry_names_every_key_longhand_toml_accepts() {
    let full = match toml::Value::try_from(full_manifest()) {
        Ok(toml::Value::Table(table)) => table,
        other => panic!("{other:?}"),
    };
    let mut accepted = Vec::new();
    leaf_keys(&full, "", &mut accepted);
    // The sections without unknown keys read the same through their types.
    for key in keys_under::<Versioning>("versioning")
        .into_iter()
        .chain(keys_under::<LanguageSettings>("language"))
    {
        assert!(
            accepted.contains(&key),
            "{key} isn't set in full_manifest()"
        );
    }
    accepted.retain(|k| !NOT_SETTINGS.contains(&k.as_str()));

    let settings = registry::settings(Scope::Novel);
    let registered: Vec<&str> = settings
        .iter()
        .flat_map(|s| s.keys())
        .filter(|k| *k != GIT_REMOTE && *k != "world.travel" && *k != "manuscript.field")
        .collect();
    for key in &accepted {
        assert!(
            registered.contains(&key.as_str()),
            "longhand.toml takes `{key}`, which has no entry in the settings registry"
        );
    }
    for key in &registered {
        assert!(
            accepted.iter().any(|a| a == key),
            "the settings registry has `{key}`, which longhand.toml doesn't take"
        );
    }
    let mut unique = registered.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(
        unique.len(),
        registered.len(),
        "a key is in the registry twice"
    );
    assert!(settings.iter().all(|s| s.scope == Scope::Novel));
}

#[test]
fn defaults_choices_and_bounds_are_what_longhand_toml_takes() {
    for s in registry::settings(Scope::Novel)
        .iter()
        .filter(|s| s.key != GIT_REMOTE && s.key != "world.travel")
    {
        // Writing the default is the same as leaving the key out.
        if let Some(default) = s.default.to_value() {
            let written = with_value(s.key, Some(default))
                .unwrap_or_else(|e| panic!("{}: the default isn't taken: {e}", s.key));
            let left_out = with_value(s.key, None).unwrap_or_else(|e| panic!("{}: {e}", s.key));
            assert_eq!(
                toml::Value::try_from(&written).ok(),
                toml::Value::try_from(&left_out).ok(),
                "{}: the registry's default isn't the manifest's",
                s.key
            );
        }
        match &s.control {
            Control::Choice(choices) => {
                for choice in *choices {
                    if let Err(e) = with_value(s.key, choice.value.to_value()) {
                        panic!("{}: “{}” isn't taken: {e}", s.key, choice.label);
                    }
                }
            }
            Control::Number(range) => {
                for n in [range.min, range.max] {
                    let value = if range.integer {
                        toml::Value::Integer(n.round().to_string().parse().unwrap())
                    } else {
                        toml::Value::Float(n)
                    };
                    if let Err(e) = with_value(s.key, Some(value)) {
                        panic!("{}: {n} isn't taken: {e}", s.key);
                    }
                }
            }
            Control::Rules { .. } | Control::Lines { .. } | Control::Guidelines => {
                assert!(
                    with_value(s.key, Some(toml::Value::Array(vec!["x".into()]))).is_ok(),
                    "{}",
                    s.key
                );
            }
            Control::Folder
            | Control::Cover
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Multiline { .. }
            | Control::Date
            | Control::Options { .. } => {
                assert!(with_value(s.key, Some("x".into())).is_ok(), "{}", s.key);
            }
            Control::Switch => assert!(with_value(s.key, Some(true.into())).is_ok(), "{}", s.key),
            Control::Fields => {}
            Control::Templates => {
                let templates = full_manifest().templates;
                let value = toml::Value::try_from(&templates).unwrap();
                assert_eq!(with_value(s.key, Some(value)).unwrap().templates, templates);
            }
            Control::World => {}
            Control::Levels => {
                let value = toml::Value::try_from(levels()).unwrap();
                assert_eq!(
                    with_value(s.key, Some(value)).unwrap().manuscript.levels,
                    levels()
                );
            }
            Control::Key | Control::Theme { .. } | Control::Font { .. } => {
                panic!("{}: not a novel's kind of setting", s.key)
            }
        }
    }
    assert_eq!(
        registry::find(Scope::Novel, "title").map(|s| s.default),
        Some(Lit::Required)
    );
}

#[test]
fn overrides_have_the_writers_key() {
    // "My default" names the writer's value by finding the same key.
    for key in ["images.convert", "images.downscale", "images.quality"] {
        assert!(registry::find(Scope::Novel, key).is_some(), "{key}");
        assert!(registry::find(Scope::Config, key).is_some(), "{key}");
    }
}
