//! The menu bar (`docs/design/ui/menus.md`): the menus in [`table`], turned
//! into GPUI menus for the screen showing.
//!
//! GPUI Kit's `AppMenuBar` draws them in the window on Linux and Windows; on
//! macOS the same menus are the native ones. The keys beside the items come
//! from [`crate::keys`], through a hook in the vendored `gpui-component`
//! (`vendor/gpui-component/LONGHAND.md`), so they agree with tooltips and the
//! manual. Items whose command has no handler where the menu dispatches are
//! greyed out when the menu opens.
//!
//! `F10`, or Alt pressed and released alone, moves the keyboard to the menu
//! bar in every preset ([`FocusMenuBar`]); in the Standard preset, Alt and a
//! menu's underlined letter opens it ([`OpenMenu`], [`mnemonic_bindings`]).

use std::rc::Rc;

use gpui_kit::{Action, App, Global, KeyBinding, KeyBindingContextPredicate, Menu, MenuItem, SharedString, actions};

use crate::config::{Config, Preset};

mod table;
#[cfg(test)]
mod tests;

use table::Scope;
pub use table::{Item, MENUS};

actions!(
    longhand,
    [
        /// Move the keyboard to the menu bar (F10), or back.
        FocusMenuBar,
    ]
);

/// Open the menu named `menu` (`File`): Alt and its underlined letter.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = longhand, no_json)]
pub struct OpenMenu {
    pub menu: SharedString,
}

/// The key context the mnemonics apply in: the whole window.
const MNEMONIC_CONTEXT: &str = "Longhand";

/// Label the keys beside menu items, in the menu bar and every other menu,
/// as tooltips and the manual do.
pub fn init(cx: &mut App) {
    gpui_kit::component::menu::set_key_labels(cx, crate::keys::keys_shared);
}

/// A menu's name without its `&` mnemonic marker (`&&` is a literal `&`).
pub fn plain_name(name: &str) -> String {
    split_mnemonic(name).0
}

/// The letter after the `&` in a menu's name, lower case.
fn mnemonic(name: &str) -> Option<char> {
    split_mnemonic(name).1.map(|c| c.to_ascii_lowercase())
}

fn split_mnemonic(name: &str) -> (String, Option<char>) {
    let mut plain = String::with_capacity(name.len());
    let mut letter = None;
    let mut chars = name.chars();
    while let Some(c) = chars.next() {
        if c != '&' {
            plain.push(c);
            continue;
        }
        match chars.next() {
            Some('&') => plain.push('&'),
            Some(c) => {
                letter = letter.or(Some(c));
                plain.push(c);
            }
            None => {}
        }
    }
    (plain, letter)
}

/// `Alt+` each menu's letter, opening it. Added to the Standard keymap only,
/// before the writer's keymap file: Helix and Vim keymaps may bind
/// Alt-letters.
pub fn mnemonic_bindings(cx: &App) -> Vec<KeyBinding> {
    let context = KeyBindingContextPredicate::parse(MNEMONIC_CONTEXT).ok().map(Rc::new);
    MENUS
        .iter()
        .filter_map(|menu| {
            let letter = mnemonic(menu.name)?;
            let action = OpenMenu { menu: plain_name(menu.name).into() };
            KeyBinding::load(&format!("alt-{letter}"), Box::new(action), context.clone(), false, None, cx).ok()
        })
        .collect()
}

/// How menus are built: for which screen, and how their names are written.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// With a project open; otherwise the welcome screen's menus.
    pub project: bool,
    /// Keep the `&` before each menu's mnemonic letter, for the menu bar
    /// to underline.
    pub mnemonics: bool,
}

/// The menus for the screen showing. Commands that don't exist are left out
/// (a test checks there are none), and so are menus left empty.
pub fn build(options: Options, cx: &App) -> Vec<Menu> {
    MENUS
        .iter()
        .filter_map(|menu| {
            let items = items(menu.items, options, cx);
            if items.is_empty() {
                return None;
            }
            let name = if options.mnemonics { menu.name.to_owned() } else { plain_name(menu.name) };
            Some(Menu::new(name).items(items))
        })
        .collect()
}

/// Live on/off state for View menu toggles outside
/// [`crate::editor::MarkSettings`] and the keymap preset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuToggles {
    pub toolbars: crate::ui_state::Toolbars,
    pub binder: bool,
    pub inspector: bool,
    pub bottom_panel: bool,
    pub focus_mode: bool,
    pub reading_mode: bool,
    pub suggesting: bool,
    pub can_suggest: bool,
    pub typewriter: bool,
    pub has_cuts: bool,
    pub has_related: bool,
    pub has_media: bool,
    pub two_panes: bool,
    pub folder_combination: bool,
    pub merge_previous: bool,
    pub merge_next: bool,
    pub split: crate::workspace::drafting::SplitMenu,
}

impl Global for MenuToggles {}

impl MenuToggles {
    /// Whether `command` is currently toggled on.
    pub fn checked(self, command: &str) -> bool {
        match command {
            "workspace::ToggleBinder" => self.binder,
            "workspace::ToggleFormattingToolbar" => !self.toolbars.hide_formatting,
            "workspace::ToggleNavigationControls" => !self.toolbars.hide_navigation,
            "workspace::ToggleEditorialToolbar" => !self.toolbars.hide_editorial,
            "workspace::ToggleInspector" => self.inspector,
            "workspace::ToggleBottomPanel" => self.bottom_panel,
            "workspace::ToggleFocusMode" => self.focus_mode,
            "workspace::ReadingMode" => self.reading_mode,
            "workspace::Suggesting" => self.suggesting,
            "workspace::ToggleTypewriterScrolling" => self.typewriter,
            _ => false,
        }
    }
}

fn is_checked(command: &str, cx: &App) -> bool {
    if cx.try_global::<crate::editor::MarkSettings>().is_some_and(|m| m.checked(command)) {
        return true;
    }
    if let Some(page) = command.strip_prefix("workspace::Page") {
        use crate::config::PageAppearance;
        return page == match cx.try_global::<Config>().map(|c| c.prose.page).unwrap_or_default() {
            PageAppearance::Theme => "FollowTheme",
            PageAppearance::White => "White",
            PageAppearance::Sepia => "Sepia",
            PageAppearance::Dark => "Dark",
        };
    }
    if command == "workspace::ToggleTypewriterScrolling" {
        return cx.try_global::<Config>().is_some_and(|c| c.editor.typewriter);
    }
    cx.try_global::<MenuToggles>().is_some_and(|t| t.checked(command))
}

fn items(items: &[Item], options: Options, cx: &App) -> Vec<MenuItem> {
    let preset = cx.try_global::<Config>().map(|c| c.keymap.preset);
    let mut out = Vec::new();
    for item in items {
        match item {
            Item::Command { label, command, scope } => {
                if options.project || *scope == Scope::App {
                    let checked = is_checked(command, cx);
                    out.extend(command_item(label, command, checked, cx));
                }
            }
            Item::Separator => out.push(MenuItem::Separator),
            Item::Submenu { label, items } => {
                let inner = self::items(items, options, cx);
                if !inner.is_empty() {
                    out.push(MenuItem::Submenu(Menu::new(*label).items(inner)));
                }
            }
            Item::Preset { label, command, preset: p } => {
                out.extend(command_item(label, command, preset == Some(*p), cx));
            }
            Item::RecentProjects => out.extend(recent_items(cx)),
            Item::Split => {
                if options.project {
                    let split = cx.try_global::<MenuToggles>().map_or_default(|t| t.split);
                    out.push(MenuItem::submenu(split.menu()));
                }
            }
        }
    }
    tidy_separators(out)
}

fn command_item(label: &str, command: &str, checked: bool, cx: &App) -> Option<MenuItem> {
    let action = cx.build_action(command, None).ok()?;
    let name = label.to_owned().into();
    let toggles = cx.try_global::<MenuToggles>();
    let disabled = crate::editor::ProseSelection::shown(cx).lacks(command).is_some()
        || (command == "workspace::Suggesting" && !toggles.is_some_and(|t| t.can_suggest))
        || (command == "workspace::ShowCuts" && !toggles.is_some_and(|t| t.has_cuts))
        || (command == "workspace::RelatedItems" && !toggles.is_some_and(|t| t.has_related))
        || ((command == "workspace::PlayRecording" || command.starts_with("workspace::Recording"))
            && !toggles.is_some_and(|t| t.has_media))
        || (command == "workspace::ClosePane" && !toggles.is_some_and(|t| t.two_panes))
        || (command == "workspace::ConsolidateFolder" && !toggles.is_some_and(|t| t.folder_combination))
        || (command == "workspace::MergeWithPreviousFile" && !toggles.is_some_and(|t| t.merge_previous))
        || (command == "workspace::MergeWithNextScene" && !toggles.is_some_and(|t| t.merge_next));
    Some(MenuItem::Action { name, action, os_action: None, checked, disabled })
}

/// Open Recent's items: the projects opened last, or a note that there are none.
fn recent_items(cx: &App) -> Vec<MenuItem> {
    let projects = crate::recent_projects::list(cx);
    if projects.is_empty() {
        return vec![MenuItem::action("No Recent Projects", crate::recent_projects::OpenRecent).disabled(true)];
    }
    projects
        .into_iter()
        .map(|path| {
            let label = crate::recent_projects::display_path(&path);
            MenuItem::action(label, crate::recent_projects::OpenRecentProject { path })
        })
        .collect()
}

/// No separator first, last, or after another: items left out can leave them so.
fn tidy_separators(items: Vec<MenuItem>) -> Vec<MenuItem> {
    let mut out: Vec<MenuItem> = Vec::with_capacity(items.len());
    for item in items {
        let separator = matches!(item, MenuItem::Separator);
        if separator && out.last().is_none_or(|last| matches!(last, MenuItem::Separator)) {
            continue;
        }
        out.push(item);
    }
    if out.last().is_some_and(|last| matches!(last, MenuItem::Separator)) {
        out.pop();
    }
    out
}

/// Whether the menus get mnemonics: in the Standard preset only.
pub fn mnemonics(cx: &App) -> bool {
    cx.try_global::<Config>().is_some_and(|c| c.keymap.preset == Preset::Standard)
}
