//! The command registry: every command the palette lists
//! (`docs/design/ui/keymaps.md`).
//!
//! Commands are GPUI actions. Every action in one of Longhand's namespaces is
//! a command, so a new feature is in the palette as soon as its action
//! exists. The palette, the keymap files and the menus all use the action's
//! name (`workspace::NewScene`). Its title is derived from the name unless
//! [`TITLES`] says otherwise.

use gpui_kit::{Action, App, Global, SharedString};

mod suggested;
mod tables;

pub use suggested::suggested;
use tables::{ALIASES, HIDDEN, KEYWORDS, TITLES};

/// Namespaces whose actions are commands. GPUI Kit's own actions (text
/// input, lists) and the modal editing primitives (`modal::NextWordStart`)
/// are bound in keymaps but not listed.
const NAMESPACES: &[&str] = &[
    "longhand",
    "workspace",
    "scene_editor",
    "entity_sheet",
    "picker",
    "timeline_view",
    "knowledge_view",
    "thread_graph",
    "findings_view",
    "manuscript_view",
    "record_sheet",
    "calendar_editor",
    "manual",
    "progress",
    "import_view",
    "inspector",
];

/// The places with commands of their own, in the words the palette uses
/// beside a command that can't run where the writer is.
const WORKS_IN: &[(&str, &str)] = &[
    ("scene_editor", "in the editor"),
    ("entity_sheet", "in an entry"),
    ("timeline_view", "in the timeline"),
    ("knowledge_view", "in the knowledge matrix"),
    ("thread_graph", "in the thread graph"),
    ("findings_view", "in the findings"),
    ("manuscript_view", "in Corkboard, Outline or Continuous draft"),
    ("record_sheet", "in an event, fact or thread"),
    ("calendar_editor", "in a calendar"),
    ("manual", "in the manual"),
    ("progress", "in Progress"),
    ("import_view", "while importing a manuscript"),
    ("inspector", "in the inspector"),
];

pub struct Command {
    pub name: &'static str,
    pub title: SharedString,
    pub action: Box<dyn Action>,
    pub aliases: &'static [&'static str],
    /// Other words the palette finds it by ([`KEYWORDS`]).
    pub keywords: &'static [&'static str],
}

/// What the open novel calls its lowest level ("Chapter"), for the titles of
/// the command that makes one. The workspace keeps it.
pub struct LowestLevel(pub SharedString);

impl Global for LowestLevel {}

impl LowestLevel {
    pub fn name(cx: &App) -> SharedString {
        cx.try_global::<Self>().map_or_else(|| "Chapter".into(), |level| level.0.clone())
    }

    /// Change it, if it did: the menus follow.
    pub fn set(name: &str, cx: &mut App) {
        if Self::name(cx).as_ref() != name {
            cx.set_global(Self(name.to_owned().into()));
        }
    }
}

/// The command that makes a section of the lowest level.
pub const NEW_SECTION: &str = "workspace::NewSection";

/// Its title: "New chapter".
pub fn new_section(cx: &App) -> SharedString {
    format!("New {}", LowestLevel::name(cx).to_lowercase()).into()
}

/// Every listed command, sorted by title.
pub fn all(cx: &App) -> Vec<Command> {
    let mut commands: Vec<Command> = cx
        .all_action_names()
        .iter()
        .copied()
        .filter(|name| is_command(name))
        // Commands that need an argument can only be bound, not listed.
        .filter_map(|name| {
            let action = cx.build_action(name, None).ok()?;
            let aliases = ALIASES.iter().find(|(n, _)| *n == name).map_or(&[][..], |(_, a)| *a);
            let keywords = KEYWORDS.iter().find(|(n, _)| *n == name).map_or(&[][..], |(_, k)| *k);
            let title = if name == NEW_SECTION { new_section(cx) } else { title(name).into() };
            Some(Command { name, title, action, aliases, keywords })
        })
        .collect();
    commands.sort_by(|a, b| a.title.cmp(&b.title));
    commands
}

fn is_command(name: &str) -> bool {
    let namespace = name.split_once("::").map_or("", |(ns, _)| ns);
    NAMESPACES.contains(&namespace) && !HIDDEN.contains(&name)
}

/// Where the commands of `name`'s namespace work, for those that belong to
/// one place: "in the timeline".
pub fn works_in(name: &str) -> &'static str {
    let namespace = name.split_once("::").map_or("", |(ns, _)| ns);
    WORKS_IN.iter().find(|(ns, _)| *ns == namespace).map_or("in a project", |(_, place)| *place)
}

/// The title shown for a command.
pub fn title(name: &str) -> String {
    if let Some((_, title)) = TITLES.iter().find(|(n, _)| *n == name) {
        return (*title).to_owned();
    }
    humanize(name.rsplit("::").next().unwrap_or(name))
}

/// `NewScene` → `New scene`.
fn humanize(ident: &str) -> String {
    let mut out = String::with_capacity(ident.len() + 4);
    for (i, c) in ident.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::suggested::SUGGESTED;
    use super::{ALIASES, KEYWORDS, TITLES, all, humanize, title, works_in};

    #[test]
    fn titles_come_from_names() {
        assert_eq!(humanize("NewScene"), "New scene");
        assert_eq!(title("workspace::ToggleBinder"), "Toggle binder");
        assert_eq!(title("workspace::RenameItem"), "Rename…");
    }

    /// The words that the app's own replaced (`docs/design/ui/README.md`,
    /// "One word per thing") still find the commands.
    #[test]
    fn the_old_words_find_their_commands() {
        for (old, name) in [
            ("new project", "longhand::NewProject"),
            ("quick start", "longhand::QuickStartProject"),
            ("read the manuscript", "workspace::OpenReading"),
            ("continue reading", "workspace::ContinueReading"),
            ("review proposals, comments and suggestions", "workspace::ShowReview"),
            ("new entity", "workspace::NewEntity"),
            ("new entity type", "workspace::NewEntityType"),
            ("edit entity type", "workspace::EditEntityType"),
            ("go to entity", "picker::Entities"),
            ("mark confirmed", "workspace::MarkConfirmed"),
            ("mark record up to date", "workspace::MarkUpToDate"),
            ("diagnostics", "workspace::ShowDiagnostics"),
            ("next diagnostic", "scene_editor::NextDiagnostic"),
            ("sheet fields", "entity_sheet::FocusFields"),
            ("record fields", "record_sheet::FocusForm"),
            ("move section", "workspace::MoveTo"),
            ("open story tools view", "workspace::OpenStoryView"),
            ("choose outline columns", "manuscript_view::ChooseColumns"),
            ("calendar problem", "calendar_editor::GoToProblem"),
        ] {
            let keywords = KEYWORDS.iter().find(|(n, _)| *n == name).map_or(&[][..], |(_, k)| *k);
            assert!(keywords.iter().any(|k| crate::fuzzy::matches(old, k)), "{old:?} doesn't find {name}");
        }
    }

    #[gpui::test]
    fn every_titled_command_exists_and_is_listed(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::init_with(crate::config::Config::default(), None, cx);
            let commands = all(cx);
            let named = (TITLES.iter().map(|(n, _)| *n))
                .chain(ALIASES.iter().map(|(n, _)| *n))
                .chain(KEYWORDS.iter().map(|(n, _)| *n))
                .chain(SUGGESTED.iter().flat_map(|(_, names)| names.iter().copied()));
            for name in named {
                assert!(commands.iter().any(|c| c.name == name), "{name} is not a listed command");
            }
            assert!(!commands.iter().any(|c| c.name.starts_with("input::")), "GPUI Kit's actions aren't listed");
        });
    }

    #[test]
    fn a_command_of_one_place_says_where_it_works() {
        assert_eq!(works_in("timeline_view::CycleOrder"), "in the timeline");
        assert_eq!(works_in("workspace::NewScene"), "in a project");
        for namespace in super::NAMESPACES.iter().filter(|ns| !matches!(**ns, "longhand" | "workspace" | "picker")) {
            assert_ne!(works_in(&format!("{namespace}::X")), "in a project", "{namespace} has no place");
        }
    }
}
