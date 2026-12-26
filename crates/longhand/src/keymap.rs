//! Keymaps: TOML files that bind keystrokes to commands
//! (`docs/design/ui/keymaps.md`).
//!
//! The presets live in `crates/longhand/keymaps/` and are built into the
//! binary. The Helix and Vim presets are applied on top of Standard, so its
//! Ctrl-chords work in every preset. The writer's own
//! `~/.config/longhand/keymap.toml` is applied after them and wins; a
//! section of it can name a preset, and then applies only under that one
//! ([`layers`] has the order).
//!
//! ```toml
//! [[section]]
//! context = "Workspace"          # a GPUI key context predicate; omit for everywhere
//! preset = "vim"                 # only in the Vim preset; omit for every preset
//!
//! [section.bindings]
//! "ctrl-n" = "workspace::NewScene"        # a command name
//! "ctrl-alt-n" = false                    # unbind what an earlier file bound here
//! "leader f" = "picker::Scenes"           # `leader` is the configured leader key
//! "3" = ["modal::Count", 3]               # a command with an argument
//! ```
//!
//! Command names are GPUI action names, the same names the command palette
//! lists, so every command can be bound. The key binding editor in Settings
//! reads the same layers ([`table`]), describes contexts ([`describe`]) and
//! writes the writer's file ([`edit`]).

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::{App, Global, KeyBinding, KeyBindingContextPredicate, NoAction};

use crate::config::Config;
#[cfg(test)]
use crate::config::Preset;

pub mod describe;
pub mod edit;
pub mod layers;
pub mod table;

use layers::{Entry, Value};

/// A section's context, parsed; `None` is everywhere.
type Predicate = Option<Rc<KeyBindingContextPredicate>>;

/// The bindings loaded from one file, and what was wrong with the rest.
#[derive(Default)]
pub struct Parsed {
    pub bindings: Vec<KeyBinding>,
    pub problems: Vec<String>,
}

/// Turn entries into bindings. A bad entry is reported and skipped; the
/// rest still apply.
pub fn load(file: &str, entries: &[Entry], leader: &str, cx: &App) -> Parsed {
    let mut parsed = Parsed::default();
    // Each section's context is parsed once, though its entries share it.
    let mut predicates: Vec<(Option<String>, Result<Predicate, String>)> = Vec::new();
    for entry in entries {
        let context = entry.context.as_deref().unwrap_or("everywhere");
        let predicate = match predicates.iter().find(|(c, _)| *c == entry.context) {
            Some((_, predicate)) => predicate.clone(),
            None => {
                let predicate = predicate(entry.context.as_deref());
                predicates.push((entry.context.clone(), predicate.clone()));
                if let Err(e) = &predicate {
                    parsed.problems.push(format!("{file}: context “{context}”: {e}"));
                }
                predicate
            }
        };
        let Ok(predicate) = predicate else { continue };
        let problem = |message: String| format!("{file}: [{context}] “{}”: {message}", entry.keys);
        let action = match build_action(&entry.value, cx) {
            Ok(action) => action,
            Err(message) => {
                parsed.problems.push(problem(message));
                continue;
            }
        };
        let keystrokes = expand_leader(&entry.keys, leader);
        match KeyBinding::load(&keystrokes, action, predicate, false, None, cx) {
            Ok(binding) => parsed.bindings.push(binding),
            Err(e) => parsed.problems.push(problem(e.to_string())),
        }
    }
    parsed
}

/// A section's context, parsed; `None` is everywhere.
pub fn predicate(context: Option<&str>) -> Result<Predicate, String> {
    match context.map(KeyBindingContextPredicate::parse) {
        None => Ok(None),
        Some(Ok(predicate)) => Ok(Some(Rc::new(predicate))),
        Some(Err(e)) => Err(e.to_string()),
    }
}

/// The action an entry runs: [`NoAction`] for `false`.
pub fn build_action(value: &Value, cx: &App) -> Result<Box<dyn gpui_kit::Action>, String> {
    match value {
        Value::Unbind => Ok(Box::new(NoAction)),
        Value::Invalid(message) => Err(message.clone()),
        Value::Command { name, argument } => {
            let argument = argument.as_ref().map(serde_json::to_value).transpose().map_err(|e| e.to_string())?;
            cx.build_action(name, argument).map_err(|e| e.to_string())
        }
    }
}

/// Parse one keymap file as if it were the only one, every section
/// applying: for tests of the bundled files.
#[cfg(test)]
pub fn parse(name: &str, source: &str, leader: &str, cx: &App) -> Parsed {
    let (layers, problems) = layers::layers(Preset::Standard, Some((name, source)));
    let entries: Vec<Entry> = layers.into_iter().flat_map(|l| l.entries).filter(|e| e.origin.is_mine()).collect();
    let mut parsed = load(name, &entries, leader, cx);
    parsed.problems.splice(0..0, problems);
    parsed
}

/// Replace each `leader` keystroke with the configured leader key.
pub fn expand_leader(keys: &str, leader: &str) -> String {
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

/// The writer's keymap file, if there is a config directory.
pub fn user_file(cx: &App) -> Option<PathBuf> {
    cx.try_global::<Keymaps>().and_then(|k| k.user_file.clone())
}

/// The writer's keymap file's text: empty if there is none. `Err` if it
/// can't be read.
pub fn read_user_file(cx: &App) -> Result<Option<(String, String)>, String> {
    let Some(path) = user_file(cx) else { return Ok(None) };
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some((path.display().to_string(), text))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Some((path.display().to_string(), String::new()))),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Rebind everything from the preset in [`Config`] and the user's file.
pub fn reload(cx: &mut App) {
    let keymap = cx.global::<Config>().keymap.clone();
    let mut problems = Vec::new();
    let mine = read_user_file(cx).unwrap_or_else(|e| {
        problems.push(e);
        None
    });
    let (layers, read_problems) = layers::layers(keymap.preset, mine.as_ref().map(|(n, t)| (n.as_str(), t.as_str())));
    problems.extend(read_problems);
    let mut bindings = Vec::new();
    for layer in layers {
        // Alt and a menu's letter opens it, in Standard only: Helix and Vim
        // keymaps may bind Alt-letters. Before the writer's file, which can unbind them.
        if layer.menus_before {
            bindings.extend(crate::menus::mnemonic_bindings(cx));
        }
        let parsed = load(&layer.file, &layer.entries, &keymap.leader, cx);
        bindings.extend(parsed.bindings);
        problems.extend(parsed.problems);
    }
    for problem in &problems {
        eprintln!("longhand: keymap: {problem}");
    }
    let base = cx.global::<Keymaps>().base.clone();
    cx.clear_key_bindings();
    cx.bind_keys(base);
    cx.bind_keys(bindings);
    crate::keys::clear_cache(cx);
    cx.global_mut::<Keymaps>().problems = problems;
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::layers::{HELIX, STANDARD, VIM};
    use super::{expand_leader, parse};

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
    fn retired_review_commands_cannot_bind_other_actions(cx: &mut TestAppContext) {
        init(cx);
        cx.update(|cx| {
            let parsed = parse("keymap.toml", r#"
                [[section]]
                context = "Workspace"
                [section.bindings]
                "ctrl-r" = "workspace::ShowReview"
                "ctrl-f" = "workspace::OpenFindings"
                "ctrl-a" = "workspace::AcceptProposal"
                "ctrl-x" = "scene_editor::ApplySuggestion"
            "#, "space", cx);
            assert!(parsed.bindings.is_empty());
            assert_eq!(parsed.problems.len(), 4);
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
                "ctrl-wat-n" = "workspace::NewSection"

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
