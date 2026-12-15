//! The keymap's layers: every entry of the preset files and the writer's
//! `keymap.toml`, in the order they apply, each with where it comes from
//! (`docs/design/ui/keymaps.md#the-key-binding-editor-milestone-12`).
//!
//! The order for a preset:
//!
//! 1. `standard.toml`;
//! 2. the menus' Alt-letters, in the Standard preset only (added by the
//!    loader, which has the menus);
//! 3. the writer's sections for `preset = "standard"`;
//! 4. `helix.toml` or `vim.toml`, if that is the preset;
//! 5. the writer's sections for that preset;
//! 6. the writer's sections without a preset, for every preset.
//!
//! So a change to Standard reaches Helix and Vim unless they bind that key
//! themselves, as `standard.toml` does, and a change to Helix or Vim stays
//! in that preset.

use serde::Deserialize;

use crate::config::Preset;

pub const STANDARD: &str = include_str!("../../keymaps/standard.toml");
pub const HELIX: &str = include_str!("../../keymaps/helix.toml");
pub const VIM: &str = include_str!("../../keymaps/vim.toml");

/// Where an entry comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A bundled preset file: `standard.toml` for [`Preset::Standard`].
    Preset(Preset),
    /// The writer's `keymap.toml`: a section for one preset, or (`None`)
    /// for every preset.
    Mine(Option<Preset>),
}

impl Origin {
    /// Whether the writer wrote it.
    pub fn is_mine(self) -> bool {
        matches!(self, Self::Mine(_))
    }
}

/// What an entry binds its keys to.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A command, by name, with its argument if it takes one.
    Command { name: String, argument: Option<toml::Value> },
    /// `false`: unbind what an earlier entry bound to these keys here.
    Unbind,
    /// Something that isn't a binding; the loader reports why.
    Invalid(String),
}

impl Value {
    /// The command it runs, if it is one without an argument.
    pub fn command(&self) -> Option<&str> {
        match self {
            Self::Command { name, argument: None } => Some(name),
            Self::Command { argument: Some(_), .. } | Self::Unbind | Self::Invalid(_) => None,
        }
    }

    fn from_toml(value: &toml::Value) -> Self {
        match value {
            toml::Value::Boolean(false) => Self::Unbind,
            toml::Value::String(name) => Self::Command { name: name.clone(), argument: None },
            toml::Value::Array(items) => match items.as_slice() {
                [toml::Value::String(name), argument] => {
                    Self::Command { name: name.clone(), argument: Some(argument.clone()) }
                }
                _ => Self::Invalid("expected [\"command\", argument]".into()),
            },
            toml::Value::Integer(_)
            | toml::Value::Float(_)
            | toml::Value::Boolean(true)
            | toml::Value::Datetime(_)
            | toml::Value::Table(_) => Self::Invalid("expected a command name, [\"command\", argument] or false".into()),
        }
    }
}

/// One binding as a file writes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub origin: Origin,
    /// The section's context, as written; `None` is everywhere.
    pub context: Option<String>,
    /// The keys, as written: `leader f` stays `leader f`.
    pub keys: String,
    pub value: Value,
}

/// One keymap file's sections, as read.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeymapFile {
    #[serde(default)]
    section: Vec<Section>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    context: Option<String>,
    /// Only under this preset; `None` under every one.
    preset: Option<Preset>,
    #[serde(default)]
    bindings: toml::Table,
}

/// A file's entries, in order, or why it can't be read. `origin` says
/// where an entry of a section for a preset (or every preset) comes from.
fn read(source: &str, origin: impl Fn(Option<Preset>) -> Origin) -> Result<Vec<Entry>, String> {
    let file: KeymapFile = toml::from_str(source).map_err(|e| e.to_string())?;
    Ok(file
        .section
        .into_iter()
        .flat_map(|section| {
            let context = section.context;
            let origin = origin(section.preset);
            section.bindings.into_iter().map(move |(keys, value)| Entry {
                origin,
                context: context.clone(),
                keys,
                value: Value::from_toml(&value),
            })
        })
        .collect())
}

/// One file's part of a layer stack, for the loader to report problems by
/// file name.
pub struct Layer {
    /// The file's name, for problems: `standard.toml`, or the path of the
    /// writer's file.
    pub file: String,
    /// Whether the menus' Alt-letters come before this layer (the loader
    /// adds them).
    pub menus_before: bool,
    pub entries: Vec<Entry>,
}

/// The layers of `preset`, in order. `mine` is the writer's file as
/// `(name, text)`, if there is one. Problems reading a file (a TOML
/// mistake) are returned alongside; that file adds no entries.
pub fn layers(preset: Preset, mine: Option<(&str, &str)>) -> (Vec<Layer>, Vec<String>) {
    let mut problems = Vec::new();
    let bundled = |preset: Preset| -> Vec<Entry> {
        let source = match preset {
            Preset::Standard => STANDARD,
            Preset::Helix => HELIX,
            Preset::Vim => VIM,
        };
        // The bundled files are checked by a test.
        read(source, |_| Origin::Preset(preset)).unwrap_or_default()
    };
    let user = match mine {
        Some((name, text)) => match read(text, Origin::Mine) {
            Ok(entries) => entries,
            Err(e) => {
                problems.push(format!("{name}: {e}"));
                Vec::new()
            }
        },
        None => Vec::new(),
    };
    let user_name = mine.map_or_else(|| "keymap.toml".to_owned(), |(name, _)| name.to_owned());
    let user_for =
        |wanted: Option<Preset>| -> Vec<Entry> { user.iter().filter(|e| e.origin == Origin::Mine(wanted)).cloned().collect() };
    let mut layers = vec![
        Layer { file: "standard.toml".into(), menus_before: false, entries: bundled(Preset::Standard) },
        Layer {
            file: user_name.clone(),
            menus_before: preset == Preset::Standard,
            entries: user_for(Some(Preset::Standard)),
        },
    ];
    match preset {
        Preset::Standard => {}
        Preset::Helix | Preset::Vim => {
            let file = format!("{}.toml", preset.key());
            layers.push(Layer { file, menus_before: false, entries: bundled(preset) });
            layers.push(Layer { file: user_name.clone(), menus_before: false, entries: user_for(Some(preset)) });
        }
    }
    layers.push(Layer { file: user_name, menus_before: false, entries: user_for(None) });
    (layers, problems)
}

#[cfg(test)]
mod tests {
    use super::{Origin, Value, layers};
    use crate::config::Preset;

    const MINE: &str = r#"
        [[section]]
        context = "Workspace"
        [section.bindings]
        "ctrl-alt-h" = "workspace::ToggleInspector"

        [[section]]
        context = "Workspace"
        preset = "vim"
        [section.bindings]
        "g w" = "workspace::Save"

        [[section]]
        preset = "standard"
        [section.bindings]
        "ctrl-q" = false
    "#;

    fn origins(preset: Preset) -> Vec<Origin> {
        let (layers, problems) = layers(preset, Some(("keymap.toml", MINE)));
        assert!(problems.is_empty(), "{problems:?}");
        let mut origins: Vec<Origin> = layers.iter().flat_map(|l| l.entries.iter().map(|e| e.origin)).collect();
        origins.dedup();
        origins
    }

    #[test]
    fn sections_apply_after_their_preset() {
        use Origin::{Mine, Preset as P};
        assert_eq!(origins(Preset::Standard), [P(Preset::Standard), Mine(Some(Preset::Standard)), Mine(None)]);
        assert_eq!(
            origins(Preset::Vim),
            [P(Preset::Standard), Mine(Some(Preset::Standard)), P(Preset::Vim), Mine(Some(Preset::Vim)), Mine(None)]
        );
        assert_eq!(
            origins(Preset::Helix),
            [P(Preset::Standard), Mine(Some(Preset::Standard)), P(Preset::Helix), Mine(None)],
            "the Vim section isn't in Helix"
        );
    }

    #[test]
    fn values_and_problems() {
        let (layers, problems) = layers(Preset::Standard, Some(("keymap.toml", "[[section]]\nwat = 1\n")));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(layers.iter().all(|l| l.entries.iter().all(|e| !e.origin.is_mine())));
        let (layers, _) = layers_of("[[section]]\n[section.bindings]\n\"a\" = false\n\"b\" = 3\n\"c\" = [\"x::Y\", 2]\n");
        let values: Vec<Value> = layers;
        assert_eq!(values.first(), Some(&Value::Unbind));
        assert!(matches!(values.get(1), Some(Value::Invalid(_))));
        assert_eq!(values.get(2).and_then(Value::command), None, "a command with an argument isn't listed");
    }

    fn layers_of(text: &str) -> (Vec<Value>, Vec<String>) {
        let (layers, problems) = layers(Preset::Standard, Some(("keymap.toml", text)));
        let values = layers.into_iter().flat_map(|l| l.entries).filter(|e| e.origin.is_mine()).map(|e| e.value).collect();
        (values, problems)
    }
}
