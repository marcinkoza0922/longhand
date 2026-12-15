//! The command registry: every command the palette lists
//! (`docs/design/ui/keymaps.md`).
//!
//! Commands are GPUI actions. Every action in one of Longhand's namespaces is
//! a command, so a new feature is in the palette as soon as its action
//! exists. The palette, the keymap files and the menus all use the action's
//! name (`workspace::NewScene`). Its title is derived from the name unless
//! [`TITLES`] says otherwise.

use gpui_kit::{Action, App, SharedString};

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
    "record_sheet",
    "calendar_editor",
    "manual",
    "progress",
    "import_view",
];

/// Titles that don't follow from the command's name. A title ends in `…`
/// when the command asks for something before it acts.
const TITLES: &[(&str, &str)] = &[
    ("longhand::NewProject", "New project…"),
    ("longhand::OpenProject", "Open project…"),
    ("longhand::OpenArchive", "Open project archive…"),
    ("longhand::ImportScrivener", "Import Scrivener project…"),
    ("longhand::Quit", "Quit Longhand"),
    ("longhand::UseStandardKeymap", "Use the Standard keymap"),
    ("longhand::UseHelixKeymap", "Use the Helix keymap"),
    ("longhand::UseVimKeymap", "Use the Vim keymap"),
    ("workspace::Checkpoint", "Checkpoint…"),
    ("workspace::CycleEditorView", "Switch editor view"),
    ("workspace::RenameItem", "Rename…"),
    ("workspace::ChangeItemId", "Change ID…"),
    ("workspace::DeleteItem", "Delete…"),
    ("workspace::MoveSceneToChapter", "Move scene to chapter…"),
    ("workspace::NewEntity", "New entity…"),
    ("workspace::NewEntityType", "New entity type…"),
    ("workspace::MarkConfirmed", "Mark reviewed"),
    ("workspace::OpenTimeline", "Open the timeline"),
    ("workspace::OpenKnowledge", "Open the knowledge matrix"),
    ("workspace::OpenThreads", "Open the thread graph"),
    ("workspace::NewEvent", "New event…"),
    ("workspace::NewFact", "New fact…"),
    ("workspace::NewThread", "New thread…"),
    ("workspace::NewCalendar", "New calendar…"),
    ("workspace::MarkUpToDate", "Mark record up to date"),
    ("workspace::OpenProgress", "Open progress"),
    ("workspace::SetSessionGoal", "Set session goal…"),
    ("progress::FocusGoals", "Progress: edit goals"),
    ("workspace::ShowReview", "Review proposals and agents' notes"),
    ("workspace::ShowDiagnostics", "List spelling and grammar issues"),
    ("workspace::ShowHistory", "Show history"),
    ("workspace::RestoreVersion", "Restore selected version…"),
    ("workspace::UndoAgentTask", "Undo selected agent task…"),
    ("workspace::AcceptProposal", "Accept selected proposal"),
    ("workspace::RejectProposal", "Reject selected proposal"),
    ("scene_editor::GoToEntity", "Go to entity under cursor"),
    ("scene_editor::NextDiagnostic", "Next spelling or grammar issue"),
    ("scene_editor::PreviousDiagnostic", "Previous spelling or grammar issue"),
    ("scene_editor::FixDiagnostic", "Fix spelling or grammar issue…"),
    ("scene_editor::AddWordToDictionary", "Add word to dictionary"),
    ("scene_editor::TurnDiagnosticsIntoSuggestions", "Turn spelling and grammar issues into suggestions"),
    ("entity_sheet::FocusFields", "Go to sheet fields"),
    ("entity_sheet::FocusProse", "Go to sheet prose"),
    ("scene_editor::ToggleItalic", "Italic"),
    ("scene_editor::ToggleBold", "Bold"),
    ("scene_editor::ToggleQuote", "Block quote"),
    ("scene_editor::AddComment", "Add comment…"),
    ("scene_editor::AddSuggestion", "Suggest a replacement…"),
    ("scene_editor::ReplyToComment", "Reply to comment…"),
    ("scene_editor::ResolveComment", "Resolve comment"),
    ("scene_editor::ApplySuggestion", "Apply suggestion"),
    ("scene_editor::RejectSuggestion", "Reject suggestion"),
    ("scene_editor::NextAnnotation", "Next comment or suggestion"),
    ("scene_editor::PreviousAnnotation", "Previous comment or suggestion"),
    ("scene_editor::LinkSelectionToEntity", "Link selection to entity…"),
    ("scene_editor::DontLinkHere", "Don't link here"),
    ("scene_editor::RemoveLinkOverride", "Remove link override"),
    ("scene_editor::DeleteAnnotation", "Delete comment or suggestion"),
    ("scene_editor::NextRevisionMark", "Next revision mark"),
    ("scene_editor::PreviousRevisionMark", "Previous revision mark"),
    ("scene_editor::AcceptRevisionMark", "Accept revision mark"),
    ("scene_editor::RevertRevisionMark", "Revert revision mark"),
    ("workspace::StartRevisionPass", "Start revision pass…"),
    ("workspace::StopRevisionPass", "Stop revision pass"),
    ("workspace::AcceptAllMarksOfPass", "Accept all marks of pass…"),
    ("workspace::RenameRevisionPass", "Rename revision pass…"),
    ("workspace::RecolorRevisionPass", "Change revision pass color…"),
    ("workspace::DeleteRevisionPass", "Delete revision pass…"),
    ("workspace::ToggleRevisionMarks", "Show or hide revision marks"),
    ("record_sheet::FocusForm", "Go to record fields"),
    ("record_sheet::MoveItemUp", "Move list item up"),
    ("record_sheet::MoveItemDown", "Move list item down"),
    ("record_sheet::RemoveItem", "Remove list item"),
    ("calendar_editor::GoToProblem", "Go to the calendar's problem"),
    ("picker::Commands", "Command palette"),
    ("picker::Scenes", "Go to scene…"),
    ("picker::Entities", "Go to entity…"),
    ("picker::Everything", "Go to anything…"),
    ("picker::Recent", "Go to recent…"),
    ("picker::Annotations", "Go to annotation…"),
    ("picker::Themes", "Choose theme…"),
    ("workspace::ImportTheme", "Import theme…"),
    ("workspace::Export", "Export…"),
    ("workspace::ExportArchive", "Export project archive…"),
    ("workspace::ImportManuscript", "Import manuscript…"),
    ("import_view::Import", "Import: add the chapters to the project"),
    ("import_view::Cancel", "Import: cancel"),
    ("import_view::FocusRules", "Import: go to the rules"),
    ("timeline_view::OpenSelected", "Timeline: open the selected row"),
    ("timeline_view::CycleOrder", "Timeline: switch order (story, reading, both)"),
    ("timeline_view::CycleLanes", "Timeline: switch lanes (none, POV, thread)"),
    ("knowledge_view::StepForward", "Knowledge: step forward"),
    ("knowledge_view::StepBack", "Knowledge: step back"),
    ("knowledge_view::FirstStep", "Knowledge: go to the start"),
    ("knowledge_view::LastStep", "Knowledge: go to the end"),
    ("knowledge_view::SwitchOrder", "Knowledge: switch reading and story order"),
    ("knowledge_view::OpenFact", "Knowledge: open the selected fact"),
    ("knowledge_view::OpenCharacter", "Knowledge: open the selected character"),
    ("knowledge_view::SetUnaware", "Knowledge: set unaware here"),
    ("knowledge_view::SetSuspects", "Knowledge: set suspects here"),
    ("knowledge_view::SetKnows", "Knowledge: set knows here"),
    ("knowledge_view::SetBelievesFalse", "Knowledge: set believes otherwise here"),
    ("knowledge_view::SetForgot", "Knowledge: set forgot here"),
    ("knowledge_view::RemoveChange", "Knowledge: remove the change here"),
    ("knowledge_view::Activate", "Knowledge: set state here…"),
    ("thread_graph::OpenSelected", "Open the selected event or thread"),
    ("thread_graph::OpenThread", "Open the selected event's thread"),
    ("thread_graph::ToggleSpacing", "Thread graph: switch spacing (by order, to scale)"),
    ("thread_graph::ZoomIn", "Thread graph: zoom in"),
    ("thread_graph::ZoomOut", "Thread graph: zoom out"),
    ("thread_graph::ZoomFit", "Thread graph: fit to the view"),
    ("workspace::Help", "Help for the focused panel"),
    ("workspace::OpenManual", "Open the manual"),
    ("picker::Manual", "Search the manual…"),
    ("manual::NextChapter", "Manual: next chapter"),
    ("manual::PreviousChapter", "Manual: previous chapter"),
    ("manual::Back", "Manual: back"),
    ("manual::Forward", "Manual: forward"),
    ("manual::Find", "Manual: find in this chapter"),
    ("manual::FindNext", "Manual: next match"),
    ("manual::FindPrevious", "Manual: previous match"),
];

/// Commands that aren't listed: ones that only make sense from a key.
const HIDDEN: &[&str] = &[
    "timeline_view::SelectNext",
    "timeline_view::SelectPrevious",
    "timeline_view::SelectFirst",
    "timeline_view::SelectLast",
    "timeline_view::SelectPageDown",
    "timeline_view::SelectPageUp",
    "timeline_view::SelectStoryColumn",
    "timeline_view::SelectReadingColumn",
    "record_sheet::LeaveField",
    "knowledge_view::MoveUp",
    "knowledge_view::MoveDown",
    "knowledge_view::MoveLeft",
    "knowledge_view::MoveRight",
    "knowledge_view::FirstFact",
    "knowledge_view::LastFact",
    "knowledge_view::Cancel",
    "thread_graph::SelectLeft",
    "thread_graph::SelectRight",
    "thread_graph::SelectUp",
    "thread_graph::SelectDown",
    "thread_graph::SelectLaneStart",
    "thread_graph::SelectLaneEnd",
    "manual::ScrollDown",
    "manual::ScrollUp",
    "manual::PageDown",
    "manual::PageUp",
    "manual::Top",
    "manual::Bottom",
    "manual::CloseFind",
    "progress::LeaveField",
    "progress::ScrollUp",
    "progress::ScrollDown",
    "progress::ScrollPageUp",
    "progress::ScrollPageDown",
    "progress::ScrollToTop",
    "progress::ScrollToBottom",
    "import_view::Confirm",
    "import_view::LeaveField",
    "import_view::ScrollUp",
    "import_view::ScrollDown",
    "import_view::ScrollPageUp",
    "import_view::ScrollPageDown",
    "import_view::ScrollToTop",
    "import_view::ScrollToBottom",
];

/// Exact names for commands, as typed after `:` in the Helix and Vim
/// keymaps (`:w` saves). Saving is automatic, but the habit is strong.
const ALIASES: &[(&str, &[&str])] = &[
    ("workspace::Save", &["w", "write"]),
    ("longhand::Quit", &["q", "quit", "wq", "x", "q!"]),
    ("workspace::Checkpoint", &["commit"]),
    ("workspace::NewScene", &["new"]),
    ("workspace::RenameItem", &["rename"]),
    ("workspace::CycleEditorView", &["view"]),
    ("workspace::NewEntity", &["entity"]),
    ("scene_editor::AddComment", &["comment"]),
    ("workspace::ShowReview", &["review"]),
    ("workspace::ShowHistory", &["history", "log"]),
    ("workspace::OpenTimeline", &["timeline"]),
    ("workspace::OpenKnowledge", &["knowledge"]),
    ("workspace::OpenThreads", &["threads"]),
    ("workspace::Help", &["help", "h"]),
    ("workspace::OpenProgress", &["progress"]),
    ("workspace::StartRevisionPass", &["pass"]),
    ("picker::Themes", &["theme", "colorscheme"]),
    ("workspace::Export", &["export"]),
    ("workspace::ImportManuscript", &["import"]),
];

pub struct Command {
    pub name: &'static str,
    pub title: SharedString,
    pub action: Box<dyn Action>,
    pub aliases: &'static [&'static str],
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
            Some(Command { name, title: title(name).into(), action, aliases })
        })
        .collect();
    commands.sort_by(|a, b| a.title.cmp(&b.title));
    commands
}

fn is_command(name: &str) -> bool {
    let namespace = name.split_once("::").map_or("", |(ns, _)| ns);
    NAMESPACES.contains(&namespace) && !HIDDEN.contains(&name)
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

    use super::{TITLES, all, humanize, title};

    #[test]
    fn titles_come_from_names() {
        assert_eq!(humanize("NewScene"), "New scene");
        assert_eq!(title("workspace::ToggleBinder"), "Toggle binder");
        assert_eq!(title("workspace::RenameItem"), "Rename…");
    }

    #[gpui::test]
    fn every_titled_command_exists_and_is_listed(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::init_with(crate::config::Config::default(), None, cx);
            let commands = all(cx);
            let named = TITLES.iter().map(|(n, _)| *n).chain(super::ALIASES.iter().map(|(n, _)| *n));
            for name in named {
                assert!(commands.iter().any(|c| c.name == name), "{name} is not a listed command");
            }
            assert!(!commands.iter().any(|c| c.name.starts_with("input::")), "GPUI Kit's actions aren't listed");
        });
    }
}
