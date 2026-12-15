//! Keymaps: TOML files that bind keystrokes to commands
//! (`docs/design/ui/keymaps.md`).
//!
//! The presets live in `crates/longhand/keymaps/` and are built into the
//! binary. The Helix and Vim presets are applied on top of Standard, so its
//! Ctrl-chords work in every preset. The writer's own
//! `~/.config/longhand/keymap.toml` is applied last and wins.
//!
//! ```toml
//! [[section]]
//! context = "Workspace"          # a GPUI key context predicate; omit for everywhere
//!
//! [section.bindings]
//! "ctrl-n" = "workspace::NewScene"        # a command name
//! "ctrl-alt-n" = false                    # unbind what an earlier file bound here
//! "leader f" = "picker::Scenes"           # `leader` is the configured leader key
//! "3" = ["modal::Count", 3]               # a command with an argument
//! ```
//!
//! Command names are GPUI action names, the same names the command palette
//! lists, so every command can be bound.

use std::path::PathBuf;

use gpui_kit::{App, Global, KeyBinding, KeyBindingContextPredicate, NoAction};
use serde::Deserialize;

use crate::config::{Config, Preset};

const STANDARD: &str = include_str!("../keymaps/standard.toml");
const HELIX: &str = include_str!("../keymaps/helix.toml");
const VIM: &str = include_str!("../keymaps/vim.toml");

/// The keymap files a preset is made of, in the order they apply.
fn preset_files(preset: Preset) -> Vec<(&'static str, &'static str)> {
    let mut files = vec![("standard.toml", STANDARD)];
    match preset {
        Preset::Standard => {}
        Preset::Helix => files.push(("helix.toml", HELIX)),
        Preset::Vim => files.push(("vim.toml", VIM)),
    }
    files
}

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
    #[serde(default)]
    bindings: toml::Table,
}

/// The bindings loaded from one file, and what was wrong with the rest.
#[derive(Default)]
pub struct Parsed {
    pub bindings: Vec<KeyBinding>,
    pub problems: Vec<String>,
}

/// Parse one keymap file. A bad entry is reported and skipped; the rest of
/// the file still applies.
pub fn parse(name: &str, source: &str, leader: &str, cx: &App) -> Parsed {
    let mut parsed = Parsed::default();
    let file: KeymapFile = match toml::from_str(source) {
        Ok(file) => file,
        Err(e) => {
            parsed.problems.push(format!("{name}: {e}"));
            return parsed;
        }
    };
    for section in file.section {
        let context = section.context.as_deref().unwrap_or("everywhere");
        let predicate = match section.context.as_deref().map(KeyBindingContextPredicate::parse) {
            None => None,
            Some(Ok(predicate)) => Some(predicate.into()),
            Some(Err(e)) => {
                parsed.problems.push(format!("{name}: context “{context}”: {e}"));
                continue;
            }
        };
        for (keys, value) in section.bindings {
            let problem = |message: String| format!("{name}: [{context}] “{keys}”: {message}");
            let action = match build_action(&value, cx) {
                Ok(action) => action,
                Err(message) => {
                    parsed.problems.push(problem(message));
                    continue;
                }
            };
            let keystrokes = expand_leader(&keys, leader);
            match KeyBinding::load(&keystrokes, action, predicate.clone(), false, None, cx) {
                Ok(binding) => parsed.bindings.push(binding),
                Err(e) => parsed.problems.push(problem(e.to_string())),
            }
        }
    }
    parsed
}

fn build_action(value: &toml::Value, cx: &App) -> Result<Box<dyn gpui_kit::Action>, String> {
    let (name, argument) = match value {
        toml::Value::Boolean(false) => return Ok(Box::new(NoAction)),
        toml::Value::String(name) => (name.as_str(), None),
        toml::Value::Array(items) => match items.as_slice() {
            [toml::Value::String(name), argument] => {
                let argument = serde_json::to_value(argument).map_err(|e| e.to_string())?;
                (name.as_str(), Some(argument))
            }
            _ => return Err("expected [\"command\", argument]".into()),
        },
        toml::Value::Integer(_)
        | toml::Value::Float(_)
        | toml::Value::Boolean(true)
        | toml::Value::Datetime(_)
        | toml::Value::Table(_) => return Err("expected a command name, [\"command\", argument] or false".into()),
    };
    cx.build_action(name, argument).map_err(|e| e.to_string())
}

/// Replace each `leader` keystroke with the configured leader key.
fn expand_leader(keys: &str, leader: &str) -> String {
    keys.split_whitespace().map(|k| if k == "leader" { leader } else { k }).collect::<Vec<_>>().join(" ")
}

/// The app's keymap state.
pub struct Keymaps {
    /// GPUI Kit's own bindings (text input and the like), kept so a reload
    /// can restore them under ours.
    base: Vec<KeyBinding>,
    /// The writer's keymap file, if there is a config directory.
    user_file: Option<PathBuf>,
    /// Problems from the last load, for the status bar.
    pub problems: Vec<String>,
    /// What was wrong with `config.toml` when it was last read (it is read
    /// again with the keymaps), for the status bar.
    pub config_problem: Option<String>,
}

/// Note what is wrong with `config.toml`, or that nothing is.
pub fn set_config_problem(problem: Option<String>, cx: &mut App) {
    if cx.has_global::<Keymaps>() {
        cx.global_mut::<Keymaps>().config_problem = problem;
    }
}

impl Global for Keymaps {}

/// Load the keymaps for the first time. Call after GPUI Kit has bound its
/// own keys and every action is registered.
pub fn init(user_file: Option<PathBuf>, cx: &mut App) {
    let base = cx.key_bindings().borrow().bindings().cloned().collect();
    cx.set_global(Keymaps { base, user_file, problems: Vec::new(), config_problem: None });
    reload(cx);
}

/// Rebind everything from the preset in [`Config`] and the user's file.
pub fn reload(cx: &mut App) {
    let keymap = cx.global::<Config>().keymap.clone();
    let user_file = cx.global::<Keymaps>().user_file.clone();
    let mut bindings = Vec::new();
    let mut problems = Vec::new();
    let mut add = |parsed: Parsed| {
        bindings.extend(parsed.bindings);
        problems.extend(parsed.problems);
    };
    for (name, source) in preset_files(keymap.preset) {
        add(parse(name, source, &keymap.leader, cx));
    }
    // Alt and a menu's letter opens it, in Standard only: Helix and Vim
    // keymaps may bind Alt-letters. Before the writer's file, which can unbind them.
    if keymap.preset == Preset::Standard {
        add(Parsed { bindings: crate::menus::mnemonic_bindings(cx), problems: Vec::new() });
    }
    if let Some(path) = user_file {
        match std::fs::read_to_string(&path) {
            Ok(source) => add(parse(&path.display().to_string(), &source, &keymap.leader, cx)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => problems.push(format!("{}: {e}", path.display())),
        }
    }
    for problem in &problems {
        eprintln!("longhand: keymap: {problem}");
    }
    let base = cx.global::<Keymaps>().base.clone();
    cx.clear_key_bindings();
    cx.bind_keys(base);
    cx.bind_keys(bindings);
    cx.global_mut::<Keymaps>().problems = problems;
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::{HELIX, STANDARD, VIM, expand_leader, parse};

    fn init(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::init_with(crate::config::Config::default(), None, cx);
        });
    }

    #[gpui::test]
    fn the_presets_load_cleanly(cx: &mut TestAppContext) {
        init(cx);
        cx.update(|cx| {
            for (name, source) in [("standard.toml", STANDARD), ("helix.toml", HELIX), ("vim.toml", VIM)] {
                let parsed = parse(name, source, "space", cx);
                assert_eq!(parsed.problems, Vec::<String>::new());
                assert!(parsed.bindings.len() > 10, "{name}");
            }
        });
    }

    #[gpui::test]
    fn bad_entries_are_reported_and_skipped(cx: &mut TestAppContext) {
        init(cx);
        cx.update(|cx| {
            let source = r#"
                [[section]]
                context = "Workspace"
                [section.bindings]
                "ctrl-n" = "workspace::NewScene"
                "ctrl-m" = "workspace::NoSuchCommand"
                "ctrl-alt-n" = false
                "ctrl-wat-n" = "workspace::NewChapter"

                [[section]]
                context = "Workspace &&"
                [section.bindings]
                "ctrl-x" = "workspace::Save"
            "#;
            let parsed = parse("test.toml", source, "space", cx);
            assert_eq!(parsed.bindings.len(), 2, "the valid binding and the unbinding");
            assert_eq!(parsed.problems.len(), 3, "{:?}", parsed.problems);
            assert!(parsed.problems[0].contains("NoSuchCommand"), "{:?}", parsed.problems);
        });
    }

    #[test]
    fn leader_expands_as_a_whole_keystroke() {
        assert_eq!(expand_leader("leader f", "space"), "space f");
        assert_eq!(expand_leader("ctrl-k  leader", ","), "ctrl-k ,");
        assert_eq!(expand_leader("leaders", "space"), "leaders");
    }
}
