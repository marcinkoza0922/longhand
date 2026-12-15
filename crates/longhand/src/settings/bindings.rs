//! Settings › Key bindings
//! (`docs/design/ui/keymaps.md#the-key-binding-editor-milestone-12`): every
//! command with its keys in one preset, to add, change, remove and reset
//! them, written to the writer's `keymap.toml`.
//!
//! - [`search`]: finding commands by title, name, keyword and description.
//! - `record`: recording keys (for a binding, or to find commands by key),
//!   then choosing the context and seeing what the keys would take.
//! - `render`: drawing it.
//!
//! The bindings come from [`crate::keymap::table`], built for the preset
//! being edited (the active one at first, or another from the selector);
//! changes go through [`crate::keymap::edit`] and reload the keymaps at once.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use crate::config::{Config, Preset};
use crate::keymap::table::{Change, Table};
use crate::keymap::{self, Keymaps};

mod record;
mod render;
pub mod search;

#[cfg(test)]
mod tests;

use record::Recording;
use search::{CommandRow, Found};

actions!(
    key_bindings,
    [
        /// Move to the next command (from the filter, the first).
        SelectNext,
        /// Move to the previous command (from the first, the filter).
        SelectPrevious,
        /// Add a key binding to the selected command.
        AddBinding,
        /// Save the binding being made.
        Confirm,
        /// Stop making a binding, or finding by key.
        Cancel,
        /// Clear the filter, or go back.
        Back,
    ]
);

/// The page's name in Settings.
pub const PAGE: &str = "Key bindings";
/// The view's key context.
pub const CONTEXT: &str = "KeyBindings";
/// A command's row.
pub const ROW_CONTEXT: &str = "KeyBindingRow";
/// The filter field's wrapper.
pub const FILTER_CONTEXT: &str = "KeyBindingFilter";
/// Choosing the context of recorded keys, before saving them.
pub const REVIEW_CONTEXT: &str = "KeyBindingReview";

/// What the page asks of Settings.
#[derive(Debug, Clone, PartialEq)]
pub enum KeyBindingsEvent {
    /// Escape with nothing to clear: leave, as Escape in Settings does.
    Back,
    /// Open the manual at this section.
    OpenManual(&'static str),
}

pub struct KeyBindingsView {
    /// The preset being edited.
    preset: Preset,
    /// Whether the writer chose it; if not, it follows the active one.
    chosen: bool,
    table: Table,
    /// Why the writer's file can't be changed: it can't be read, doesn't
    /// parse, or there is no configuration folder.
    problem: Option<SharedString>,
    commands: Vec<CommandRow>,
    filter: Entity<InputState>,
    query: String,
    /// Keys recorded to find the commands bound to them.
    find_keys: Option<Vec<String>>,
    found: Vec<Found>,
    recording: Option<Recording>,
    /// Each command's row focus handle, by name.
    rows: std::collections::HashMap<&'static str, FocusHandle>,
    /// What went wrong with the last change.
    error: Option<SharedString>,
    /// Reset all was pressed once and waits to be confirmed.
    confirm_reset_all: bool,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<KeyBindingsEvent> for KeyBindingsView {}

impl KeyBindingsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let preset = active_preset(cx);
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter commands"));
        let this = cx.entity().downgrade();
        let intercept = cx.intercept_keystrokes(move |event, window, cx| {
            this.update(cx, |view, cx| view.intercept_key(event, window, cx)).ok();
        });
        let subscriptions = vec![
            cx.subscribe_in(&filter, window, Self::on_filter_event),
            intercept,
            cx.observe_global::<Keymaps>(|this, cx| this.rebuild(cx)),
            cx.observe_global::<Config>(|this, cx| {
                if !this.chosen {
                    this.preset = active_preset(cx);
                }
                this.rebuild(cx);
            }),
        ];
        let commands = search::commands(cx);
        let (table, problem) = build(preset, cx);
        let found = search::search("", &commands);
        Self {
            preset,
            chosen: false,
            table,
            problem,
            commands,
            filter,
            query: String::new(),
            find_keys: None,
            found,
            recording: None,
            rows: std::collections::HashMap::new(),
            error: None,
            confirm_reset_all: false,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Give the filter field the keyboard.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.filter.focus_handle(cx).focus(window, cx);
    }

    /// Filter by `query`, as if it had been typed.
    pub fn set_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.filter.update(cx, |filter, cx| filter.set_value(query.to_owned(), window, cx));
        self.query_changed(query.to_owned(), cx);
    }

    /// Edit `preset`'s bindings.
    pub fn set_preset(&mut self, preset: Preset, cx: &mut Context<Self>) {
        self.preset = preset;
        self.chosen = preset != active_preset(cx) || self.chosen;
        self.recording = None;
        self.confirm_reset_all = false;
        self.rebuild(cx);
    }

    #[cfg(test)]
    pub fn preset(&self) -> Preset {
        self.preset
    }

    #[cfg(test)]
    pub fn table(&self) -> &Table {
        &self.table
    }

    /// The commands shown, in order.
    pub fn visible(&self) -> Vec<&CommandRow> {
        self.found.iter().filter_map(|f| self.commands.get(f.index)).collect()
    }

    /// How many commands match `query`, and the first few titles: for
    /// Settings' search to mention.
    pub fn matches(query: &str, cx: &App) -> (usize, Vec<SharedString>) {
        let commands = search::commands(cx);
        let found = search::search(query, &commands);
        let titles = found.iter().take(3).filter_map(|f| commands.get(f.index)).map(|c| c.title.clone()).collect();
        (found.len(), titles)
    }

    /// Read the writer's file again and rebuild the table.
    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let (table, problem) = build(self.preset, cx);
        self.table = table;
        self.problem = problem;
        self.update_found();
        cx.notify();
    }

    fn on_filter_event(&mut self, filter: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let query = filter.read(cx).value().to_string();
                self.query_changed(query, cx);
            }
            InputEvent::PressEnter { .. } => self.select(0, window, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn query_changed(&mut self, query: String, cx: &mut Context<Self>) {
        if query == self.query {
            return;
        }
        self.query = query;
        self.update_found();
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn update_found(&mut self) {
        let mut found = search::search(&self.query, &self.commands);
        if let Some(keys) = &self.find_keys {
            let bound = self.table.commands_for_keys(keys);
            found.retain(|f| self.commands.get(f.index).is_some_and(|c| bound.iter().any(|b| b == c.name)));
        }
        self.found = found;
    }

    /// The visible row that has the keyboard, or holds what has it.
    fn selected(&self, window: &Window, cx: &App) -> Option<usize> {
        self.visible().iter().position(|c| self.rows.get(c.name).is_some_and(|row| row.contains_focused(window, cx)))
    }

    fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.visible().get(ix).map(|c| c.name) else { return };
        let row = self.rows.entry(name).or_insert_with(|| cx.focus_handle()).clone();
        row.focus(window, cx);
        self.scroll.scroll_to_item(ix);
        cx.notify();
    }

    fn on_select_next(&mut self, _: &SelectNext, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.selected(window, cx).map_or(0, |ix| ix + 1);
        if next < self.visible().len() {
            self.select(next, window, cx);
        }
    }

    fn on_select_previous(&mut self, _: &SelectPrevious, window: &mut Window, cx: &mut Context<Self>) {
        match self.selected(window, cx) {
            Some(0) | None => self.focus(window, cx),
            Some(ix) => self.select(ix - 1, window, cx),
        }
    }

    fn on_add(&mut self, _: &AddBinding, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(name) = self.selected(window, cx).and_then(|ix| self.visible().get(ix).map(|c| c.name)) {
            self.start_recording(record::Target::Binding { command: name, replacing: None }, window, cx);
        }
    }

    fn on_back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if self.find_keys.is_some() {
            self.stop_finding(window, cx);
        } else if !self.query.is_empty() {
            self.set_query("", window, cx);
            self.focus(window, cx);
        } else {
            cx.emit(KeyBindingsEvent::Back);
        }
    }

    /// Stop finding by key: list every command again.
    fn stop_finding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_keys = None;
        self.update_found();
        self.focus(window, cx);
        cx.notify();
    }

    /// Make `changes` to the writer's file, then reload the keymaps.
    fn apply(&mut self, changes: &[Change], cx: &mut Context<Self>) {
        self.error = apply_changes(changes, &self.table.leader, cx).err().map(Into::into);
        // Reloading the keymaps rebuilds the table (`observe_global`).
        cx.notify();
    }

    /// Put `command`'s keys back as the preset has them.
    fn reset(&mut self, command: &str, cx: &mut Context<Self>) {
        let changes = self.table.reset(command);
        self.apply(&changes, cx);
    }

    /// Remove one of a command's bindings, by its entry in the table.
    fn remove(&mut self, entry: usize, cx: &mut Context<Self>) {
        if let Some(change) = self.table.remove(entry) {
            self.apply(&[change], cx);
        }
    }

    /// Remove every change the writer made to the preset edited, in its
    /// sections and in those for every preset.
    fn reset_all(&mut self, cx: &mut Context<Self>) {
        self.confirm_reset_all = false;
        let scopes = [Some(self.preset), None];
        self.error = write_user_file(cx, |text| keymap::edit::remove_all(text, &scopes)).err().map(Into::into);
        cx.notify();
    }

    /// How many commands the writer changed in this preset.
    fn changed_count(&self) -> usize {
        self.commands.iter().filter(|c| self.table.is_changed(c.name)).count()
    }

    fn read_only(&self) -> bool {
        self.problem.is_some()
    }
}

/// The active preset.
fn active_preset(cx: &App) -> Preset {
    cx.try_global::<Config>().map(|c| c.keymap.preset).unwrap_or_default()
}

/// The table of `preset`'s bindings with the writer's file, and why the
/// file can't be changed, if it can't.
fn build(preset: Preset, cx: &App) -> (Table, Option<SharedString>) {
    let leader = cx.try_global::<Config>().map(|c| c.keymap.leader.clone()).unwrap_or_else(|| "space".into());
    let (mine, problem) = match keymap::read_user_file(cx) {
        Ok(Some((name, text))) => {
            let problem = text.parse::<toml_edit::DocumentMut>().err().map(|e| format!("{name}: {e}"));
            (Some((name, text)), problem)
        }
        Ok(None) => (None, Some("There is no configuration folder to keep key bindings in.".to_owned())),
        Err(e) => (None, Some(e)),
    };
    let table = Table::build(preset, &leader, mine.as_ref().map(|(n, t)| (n.as_str(), t.as_str())), cx);
    (table, problem.map(Into::into))
}

/// Make `changes` to the writer's keymap file.
pub fn apply_changes(changes: &[Change], leader: &str, cx: &mut App) -> Result<(), String> {
    write_user_file(cx, |text| changes.iter().try_fold(text.to_owned(), |text, change| change.apply(&text, leader)))
}

/// Rewrite the writer's keymap file with `edit`, then reload the keymaps.
fn write_user_file(cx: &mut App, edit: impl FnOnce(&str) -> Result<String, String>) -> Result<(), String> {
    let path = keymap::user_file(cx).ok_or("There is no configuration folder to keep key bindings in.")?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let new = edit(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if new != text {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    keymap::reload(cx);
    super::watch::ensure_watching(cx);
    cx.refresh_windows();
    Ok(())
}

impl Focusable for KeyBindingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
