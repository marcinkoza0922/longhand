//! A preset's bindings as the key binding editor shows them
//! (`docs/design/ui/keymaps.md#the-key-binding-editor-milestone-12`): each
//! command's keys, where each comes from, which the writer removed or gave
//! to another command; what a new binding would take from other commands;
//! and the edits to `keymap.toml` that Remove and Reset make.
//!
//! Built from the same [`layers`](super::layers) as the keymap itself, for
//! any preset, so the preset being edited need not be the active one.

use std::collections::HashMap;

use gpui_kit::{App, KeyBinding, KeyContext, Keymap, NoAction};

use super::edit::{self, Binding, Scope};
use super::layers::{self, Entry, Origin, Value};
use crate::config::Preset;

/// What has become of a binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// It works (unless a deeper context hides it somewhere).
    Active,
    /// The writer removed it (`false`).
    Removed,
    /// The writer gave its keys to another command, by name.
    Taken(String),
}

/// One of a command's bindings, for its row.
#[derive(Debug, Clone)]
pub struct Shown {
    /// Its entry in [`Table::entries`].
    pub entry: usize,
    /// The keys, formatted for reading: `Ctrl+Alt+V T`, `Space f`.
    pub keys: String,
    pub context: Option<String>,
    pub origin: Origin,
    pub state: State,
}

/// A key a new binding would take, or that would keep it from working.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Conflict {
    /// The keys run this command there now; the new binding takes them.
    Takes { command: String, place: String },
    /// A binding in a deeper context keeps the keys there.
    HiddenBy { command: String, place: String },
}

/// A change to `keymap.toml`.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Set { scope: Scope, context: Option<String>, keys: String, binding: Owned },
    Remove { scope: Scope, context: Option<String>, keys: String },
}

/// [`Binding`], owning its command's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owned {
    Command(String),
    Unbind,
}

impl Change {
    /// `text` with the change made.
    pub fn apply(&self, text: &str, leader: &str) -> Result<String, String> {
        match self {
            Self::Set { scope, context, keys, binding } => {
                let binding = match binding {
                    Owned::Command(name) => Binding::Command(name),
                    Owned::Unbind => Binding::Unbind,
                };
                edit::set(text, *scope, context.as_deref(), keys, binding, leader)
            }
            Self::Remove { scope, context, keys } => edit::remove(text, *scope, context.as_deref(), keys, leader),
        }
    }
}

pub struct Table {
    pub preset: Preset,
    pub leader: String,
    /// Every entry, in the order they apply.
    pub entries: Vec<Entry>,
    /// For each entry, the later entry with the same keys and context that
    /// replaces it, if any.
    replaced_by: Vec<Option<usize>>,
    /// Each command's entries, in order, by name.
    by_command: HashMap<String, Vec<usize>>,
    /// Every binding in order, with its entry (`None` for the menus'
    /// Alt-letters), for working out what keys do.
    bindings: Vec<(Option<usize>, KeyBinding)>,
}

impl Table {
    /// The bindings of `preset`, with the writer's file `mine` (`(name, text)`).
    pub fn build(preset: Preset, leader: &str, mine: Option<(&str, &str)>, cx: &App) -> Self {
        let (layers, _) = layers::layers(preset, mine);
        let mut entries = Vec::new();
        let mut bindings = Vec::new();
        for layer in layers {
            if layer.menus_before {
                bindings.extend(crate::menus::mnemonic_bindings(cx).into_iter().map(|b| (None, b)));
            }
            for entry in layer.entries {
                let ix = entries.len();
                let loaded = super::load("", std::slice::from_ref(&entry), leader, cx);
                bindings.extend(loaded.bindings.into_iter().map(|b| (Some(ix), b)));
                entries.push(entry);
            }
        }
        let identity: Vec<Option<(Vec<String>, String)>> = entries
            .iter()
            .map(|e| {
                let keys = edit::normalize(&e.keys, leader)?;
                let context = super::predicate(e.context.as_deref()).ok()?.map(|p| p.to_string()).unwrap_or_default();
                Some((keys, context))
            })
            .collect();
        let mut last: HashMap<&(Vec<String>, String), usize> = HashMap::new();
        for (ix, id) in identity.iter().enumerate() {
            if let Some(id) = id {
                last.insert(id, ix);
            }
        }
        let replaced_by = (identity.iter().enumerate())
            .map(|(ix, id)| id.as_ref().and_then(|id| last.get(id).copied()).filter(|l| *l != ix))
            .collect();
        let mut by_command: HashMap<String, Vec<usize>> = HashMap::new();
        for (ix, entry) in entries.iter().enumerate() {
            if let Some(name) = entry.value.command() {
                by_command.entry(name.to_owned()).or_default().push(ix);
            }
        }
        Self { preset, leader: leader.to_owned(), entries, replaced_by, by_command, bindings }
    }

    /// `command`'s bindings, in the order they apply. A preset's binding
    /// that another preset file replaced isn't part of this preset, and
    /// isn't shown; one the writer removed or gave away is.
    pub fn bindings_of(&self, command: &str) -> Vec<Shown> {
        let mut shown = Vec::new();
        let ixs = self.by_command.get(command).map_or(&[][..], Vec::as_slice);
        for (ix, entry) in ixs.iter().filter_map(|ix| self.entries.get(*ix).map(|e| (*ix, e))) {
            let state = match self.replaced_by.get(ix).copied().flatten().and_then(|j| self.entries.get(j)) {
                None => State::Active,
                Some(later) if !later.origin.is_mine() => continue,
                Some(later) => match &later.value {
                    Value::Unbind => State::Removed,
                    Value::Command { name, argument: None } if name == command => continue,
                    Value::Command { name, .. } => State::Taken(name.clone()),
                    // A broken entry doesn't load, so it replaces nothing.
                    Value::Invalid(_) => State::Active,
                },
            };
            shown.push(Shown {
                entry: ix,
                keys: crate::keys::format_written(&super::expand_leader(&entry.keys, &self.leader)),
                context: entry.context.clone(),
                origin: entry.origin,
                state,
            });
        }
        shown
    }

    /// Whether the writer changed `command`'s keys: bound it, or removed or
    /// took one of the preset's.
    pub fn is_changed(&self, command: &str) -> bool {
        self.bindings_of(command).iter().any(|s| s.origin.is_mine() || s.state != State::Active)
    }

    /// The changes that put `command` back as the preset binds it: the
    /// writer's bindings of it go, and so do the writer's entries that
    /// removed or took one of the preset's.
    pub fn reset(&self, command: &str) -> Vec<Change> {
        let mut changes = Vec::new();
        for shown in self.bindings_of(command) {
            let entry = match (shown.origin, &shown.state) {
                (Origin::Mine(_), _) => self.entries.get(shown.entry),
                (Origin::Preset(_), State::Removed | State::Taken(_)) => {
                    self.replaced_by.get(shown.entry).copied().flatten().and_then(|j| self.entries.get(j))
                }
                (Origin::Preset(_), State::Active) => None,
            };
            if let Some(Entry { origin: Origin::Mine(scope), context, keys, .. }) = entry {
                let change = Change::Remove { scope: *scope, context: context.clone(), keys: keys.clone() };
                if !changes.contains(&change) {
                    changes.push(change);
                }
            }
        }
        changes
    }

    /// The change that removes entry `ix`: the writer's own is deleted; one
    /// of the preset's is unbound, in the section for the preset edited.
    pub fn remove(&self, ix: usize) -> Option<Change> {
        let entry = self.entries.get(ix)?;
        Some(match entry.origin {
            Origin::Mine(scope) => Change::Remove { scope, context: entry.context.clone(), keys: entry.keys.clone() },
            Origin::Preset(_) => Change::Set {
                scope: Some(self.preset),
                context: entry.context.clone(),
                keys: entry.keys.clone(),
                binding: Owned::Unbind,
            },
        })
    }

    /// The change that binds `keys` to `command` in `context`, for the
    /// preset edited.
    pub fn add(&self, command: &str, keys: &str, context: Option<&str>) -> Change {
        Change::Set {
            scope: Some(self.preset),
            context: context.map(str::to_owned),
            keys: keys.to_owned(),
            binding: Owned::Command(command.to_owned()),
        }
    }

    /// The context a new binding of `command` gets unless the writer picks
    /// another: that of its first binding, else its namespace's usual one.
    pub fn usual_context(&self, command: &str) -> Option<String> {
        if let Some(shown) = self.bindings_of(command).into_iter().find(|s| s.state == State::Active) {
            return shown.context;
        }
        let modal = self.preset != Preset::Standard;
        let namespace = command.split_once("::").map_or("", |(ns, _)| ns);
        let context = match namespace {
            "workspace" | "picker" => "Workspace",
            "scene_editor" if modal => "SceneEditor && mode == normal > Input",
            "scene_editor" => "SceneEditor",
            "entity_sheet" => "EntitySheet",
            "timeline_view" => "TimelineView",
            "knowledge_view" => "KnowledgeView",
            "thread_graph" => "ThreadGraph",
            "findings_view" => "FindingsView",
            "manuscript_view" => "Outline",
            "record_sheet" => "RecordSheet",
            "calendar_editor" => "CalendarEditor",
            "manual" => "ManualPage",
            "progress" => "Progress",
            "import_view" => "ImportView",
            _ => return None,
        };
        Some(context.to_owned())
    }

    /// The contexts a binding can be given: everywhere, then each one the
    /// preset's files use, once.
    pub fn contexts(&self) -> Vec<Option<String>> {
        let mut contexts: Vec<Option<String>> = vec![None];
        for entry in &self.entries {
            if !contexts.iter().any(|c| edit::same_context(c.as_deref(), entry.context.as_deref())) {
                contexts.push(entry.context.clone());
            }
        }
        contexts
    }

    /// Commands bound to keys that start with `keys` (written as typed,
    /// `ctrl-k`), in any context, by name.
    pub fn commands_for_keys(&self, keys: &[String]) -> Vec<String> {
        let mut names = Vec::new();
        for (ix, entry) in self.entries.iter().enumerate() {
            let Some(name) = entry.value.command() else { continue };
            let Some(strokes) = edit::normalize(&entry.keys, &self.leader) else { continue };
            if strokes.starts_with(keys) && !names.iter().any(|n| n == name) && self.is_live(ix) {
                names.push(name.to_owned());
            }
        }
        names
    }

    /// Whether entry `ix` is in force: no later entry replaced it.
    fn is_live(&self, ix: usize) -> bool {
        self.replaced_by.get(ix).is_some_and(Option::is_none)
    }

    /// What binding `keys` to `command` in `context` would take from other
    /// commands, or where a deeper binding would keep the keys, in the
    /// places Longhand checks (`keys::places`). `replacing` is the entry
    /// being edited, left out. Empty if the keys or context can't be read.
    pub fn conflicts(&self, command: &str, keys: &str, context: Option<&str>, replacing: Option<usize>, cx: &App) -> Vec<Conflict> {
        let Ok(predicate) = super::predicate(context) else { return Vec::new() };
        let Ok(action) = cx.build_action(command, None) else { return Vec::new() };
        let expanded = super::expand_leader(keys, &self.leader);
        let Ok(new) = KeyBinding::load(&expanded, action, predicate.clone(), false, None, cx) else { return Vec::new() };
        let before: Vec<KeyBinding> =
            self.bindings.iter().filter(|(e, _)| e.is_none() || *e != replacing).map(|(_, b)| b.clone()).collect();
        let mut after = before.clone();
        after.push(new.clone());
        let (before, after) = (Keymap::new(before), Keymap::new(after));
        let mut conflicts: Vec<Conflict> = Vec::new();
        for stack in places(self.preset != Preset::Standard) {
            if predicate.as_ref().is_some_and(|p| p.depth_of(&stack).is_none()) {
                continue;
            }
            let runs = |keymap: &Keymap| keymap.bindings_for_input(new.keystrokes(), &stack).0.into_iter().next();
            let place = place_label(&stack);
            let name = |binding: &KeyBinding| binding.action().name().to_owned();
            let conflict = match (runs(&before), runs(&after)) {
                (old, Some(now)) if now.action().partial_eq(new.action()) && now.predicate() == new.predicate() => {
                    match old.filter(|o| !o.action().partial_eq(new.action()) && !o.action().partial_eq(&NoAction)) {
                        Some(old) => Conflict::Takes { command: name(&old), place },
                        None => continue,
                    }
                }
                (_, Some(now)) if !now.action().partial_eq(&NoAction) && !now.action().partial_eq(new.action()) => {
                    Conflict::HiddenBy { command: name(&now), place }
                }
                (_, Some(_) | None) => continue,
            };
            // One line per command and kind: the first place says enough.
            let same = |c: &Conflict| match (c, &conflict) {
                (Conflict::Takes { command: a, .. }, Conflict::Takes { command: b, .. })
                | (Conflict::HiddenBy { command: a, .. }, Conflict::HiddenBy { command: b, .. }) => a == b,
                (Conflict::Takes { .. }, Conflict::HiddenBy { .. }) | (Conflict::HiddenBy { .. }, Conflict::Takes { .. }) => false,
            };
            if !conflicts.iter().any(same) {
                conflicts.push(conflict);
            }
        }
        conflicts
    }
}

/// The places conflicts are looked for: those the keys of the manual and
/// tooltips come from, and in Helix and Vim the editor in each mode.
fn places(modal: bool) -> Vec<Vec<KeyContext>> {
    let mut places = crate::keys::places(modal);
    if modal {
        let editors: Vec<Vec<KeyContext>> =
            places.iter().filter(|stack| stack.iter().any(|c| c.contains("SceneEditor"))).cloned().collect();
        for mode in ["select", "insert", "operator"] {
            for stack in &editors {
                let mut stack = stack.clone();
                for context in stack.iter_mut().filter(|c| c.contains("SceneEditor")) {
                    context.set("mode", mode);
                }
                places.push(stack);
            }
        }
    }
    places
}

/// A place in words: "in the editor, normal mode".
fn place_label(stack: &[KeyContext]) -> String {
    let parts: Vec<String> = stack
        .iter()
        .map(|context| {
            let mut terms: Vec<String> = context.primary().map(|p| p.key.to_string()).into_iter().collect();
            terms.extend(context.secondary().filter_map(|e| match &e.value {
                Some(value) if e.key.as_ref() == "mode" => Some(format!("mode == {value}")),
                Some(_) => None,
                None => Some(e.key.to_string()),
            }));
            terms.join(" && ")
        })
        .filter(|part| !part.is_empty())
        .collect();
    super::describe::describe(Some(&parts.join(" > ")))
}

#[cfg(test)]
mod tests;
