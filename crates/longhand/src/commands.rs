//! The command registry: every command the palette lists
//! (`docs/design/ui/keymaps.md`).
//!
//! Commands are GPUI actions. Every action in one of Longhand's namespaces is
//! a command, so a new feature is in the palette as soon as its action
//! exists. The palette, the keymap files and the menus all use the action's
//! name (`workspace::NewScene`). Its title is derived from the name unless
//! [`TITLES`] says otherwise.

use gpui_kit::{Action, App, Global, SharedString};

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
    ("longhand::OpenRecent", "Open recent project…"),
    ("longhand::About", "About Longhand"),
    ("longhand::FocusMenuBar", "Go to the menu bar"),
    ("workspace::Checkpoint", "Checkpoint…"),
    ("workspace::CycleEditorView", "Switch editor view"),
    ("workspace::RenameItem", "Rename…"),
    ("workspace::ChangeItemId", "Change ID…"),
    ("workspace::DeleteItem", "Delete…"),
    // With the name of the novel's lowest level ([`LowestLevel`]).
    ("workspace::NewSection", "New chapter"),
    ("workspace::NewSectionOfLevel", "New section…"),
    ("workspace::MoveTo", "Move scene, section or note to…"),
    ("workspace::NewNote", "New note…"),
    ("workspace::NewNoteFolder", "New folder in Notes…"),
    ("workspace::NewNoteFromTemplate", "New note from template…"),
    ("workspace::SetNoteTemplate", "Choose note template…"),
    ("workspace::MoveNote", "Move note to folder…"),
    ("workspace::MoveToCodex", "Move note to Codex…"),
    ("workspace::MoveToNotes", "Move entry to Notes…"),
    ("workspace::NewEntity", "New entry…"),
    ("workspace::NewEntityType", "New type…"),
    ("workspace::EditEntityType", "Edit type"),
    ("workspace::ToggleEmptyTypes", "Show or hide empty types"),
    ("workspace::MoveToGroup", "Move entry to group…"),
    ("workspace::MarkConfirmed", "Mark reviewed"),
    ("workspace::OpenTimeline", "Open the timeline"),
    ("workspace::OpenKnowledge", "Open the knowledge matrix"),
    ("workspace::OpenThreads", "Open the thread graph"),
    ("workspace::OpenFindings", "Open findings"),
    ("workspace::OpenStoryView", "Open Story view…"),
    ("workspace::NewFinding", "New finding from selection…"),
    ("workspace::AddToFinding", "Add selection to finding…"),
    ("workspace::DismissFinding", "Dismiss finding…"),
    ("workspace::DeleteFinding", "Delete finding…"),
    ("workspace::ToggleFindingMarks", "Show or hide findings in the prose"),
    ("workspace::NewEvent", "New event…"),
    ("workspace::NewFact", "New fact…"),
    ("workspace::NewThread", "New thread…"),
    ("workspace::NewCalendar", "New calendar…"),
    ("workspace::MarkUpToDate", "Mark up to date"),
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
    ("scene_editor::GoToEntity", "Go to entry under cursor"),
    ("scene_editor::NextDiagnostic", "Next spelling or grammar issue"),
    ("scene_editor::PreviousDiagnostic", "Previous spelling or grammar issue"),
    ("scene_editor::FixDiagnostic", "Fix spelling or grammar issue…"),
    ("scene_editor::AddWordToDictionary", "Add word to dictionary"),
    ("scene_editor::TurnDiagnosticsIntoSuggestions", "Turn spelling and grammar issues into suggestions"),
    ("entity_sheet::FocusFields", "Go to the fields"),
    ("entity_sheet::FocusProse", "Go to the prose"),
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
    ("scene_editor::LinkSelectionToEntity", "Link selection to entry…"),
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
    ("record_sheet::FocusForm", "Go to the fields of an event, fact or thread"),
    ("record_sheet::MoveItemUp", "Move list item up"),
    ("record_sheet::MoveItemDown", "Move list item down"),
    ("record_sheet::RemoveItem", "Remove list item"),
    ("calendar_editor::GoToProblem", "Go to the calendar's problem"),
    ("picker::Commands", "Command palette"),
    ("picker::Scenes", "Go to scene…"),
    ("picker::Entities", "Go to entry…"),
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
    ("findings_view::OpenSelected", "Findings: go to the selected finding's first passage"),
    ("findings_view::CycleStatus", "Findings: switch status (open, dismissed, resolved, all)"),
    ("findings_view::FilterKind", "Findings: show one kind…"),
    ("findings_view::ToggleInScene", "Findings: only those in the open scene, or all"),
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
    ("workspace::KeyboardReference", "Open the keyboard reference"),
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
    "findings_view::SelectNext",
    "findings_view::SelectPrevious",
    "findings_view::SelectFirst",
    "findings_view::SelectLast",
    "findings_view::SelectPageDown",
    "findings_view::SelectPageUp",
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
    ("workspace::NewEntity", &["entry", "entity"]),
    ("workspace::NewNote", &["note"]),
    ("scene_editor::AddComment", &["comment"]),
    ("workspace::ShowReview", &["review"]),
    ("workspace::ShowHistory", &["history", "log"]),
    ("workspace::OpenTimeline", &["timeline"]),
    ("workspace::OpenKnowledge", &["knowledge"]),
    ("workspace::OpenThreads", &["threads"]),
    ("workspace::OpenFindings", &["findings"]),
    ("workspace::Help", &["help", "h"]),
    ("workspace::OpenProgress", &["progress"]),
    ("workspace::StartRevisionPass", &["pass"]),
    ("picker::Themes", &["theme", "colorscheme"]),
    ("workspace::Export", &["export"]),
    ("workspace::ImportManuscript", &["import"]),
];

/// Other words a command is known by, for the palette to find it under
/// (`docs/design/ui/help.md`): synonyms, and other apps' names for it.
/// Fuzzy-matched after the titles.
const KEYWORDS: &[(&str, &[&str])] = &[
    ("workspace::Checkpoint", &["commit", "snapshot", "save version", "backup"]),
    ("workspace::ShowHistory", &["versions", "undo", "revert", "restore", "backup", "git log"]),
    ("workspace::RestoreVersion", &["revert", "undo", "roll back", "backup"]),
    ("workspace::UndoAgentTask", &["revert", "roll back"]),
    ("workspace::Push", &["sync", "upload", "backup", "remote", "github"]),
    ("workspace::VersionControlSettings", &["git", "remote", "sync", "backup"]),
    (
        "workspace::OpenNovelSettings",
        &["project settings", "book settings", "language", "dictionary", "goals", "title", "longhand.toml"],
    ),
    ("workspace::RenameItem", &["change name", "retitle"]),
    ("workspace::DeleteItem", &["remove", "trash"]),
    ("workspace::ToggleBinder", &["sidebar", "outline", "navigator", "tree"]),
    ("workspace::ToggleInspector", &["sidebar", "notes", "metadata", "properties"]),
    ("workspace::ToggleFocusMode", &["distraction free", "zen", "fullscreen", "dim"]),
    ("workspace::ToggleTypewriterScrolling", &["center cursor", "keep line centered"]),
    ("workspace::ZoomIn", &["larger text", "bigger", "magnify", "font size", "text size"]),
    ("workspace::ZoomOut", &["smaller text", "font size", "text size"]),
    ("workspace::ResetZoom", &["actual size", "100%", "normal size", "font size", "text size"]),
    ("workspace::CycleEditorView", &["source", "preview", "rendered", "markdown", "wysiwyg"]),
    ("workspace::OpenProgress", &["word count", "statistics", "stats", "goal", "target", "streak"]),
    ("workspace::SetSessionGoal", &["word count goal", "target", "daily goal", "writing sprint"]),
    ("workspace::Export", &["compile", "pdf", "epub", "docx", "word", "print", "submission"]),
    ("workspace::ExportArchive", &["zip", "backup", "share project"]),
    ("workspace::ImportManuscript", &["docx", "word document", "open document", "text file"]),
    ("workspace::ShowDiagnostics", &["diagnostics", "spell check", "spellcheck", "grammar check", "proofread", "problems"]),
    ("workspace::ShowReview", &["agent", "ai", "proposals", "track changes"]),
    ("workspace::StartRevisionPass", &["track changes", "revision mode", "new draft", "edit pass"]),
    ("workspace::ToggleRevisionMarks", &["track changes", "show changes", "hide changes"]),
    ("workspace::AddResearch", &["image", "picture", "attachment", "reference", "pdf"]),
    ("workspace::NewEntity", &["new entity", "sheet", "character", "place", "location", "story bible", "codex", "wiki"]),
    ("workspace::NewEntityType", &["new entity type", "kind of entry", "codex", "fields"]),
    ("workspace::EditEntityType", &["edit entity type", "fields", "groups", "codex"]),
    ("workspace::ToggleEmptyTypes", &["codex", "hidden types", "items", "factions", "concepts"]),
    ("workspace::MarkConfirmed", &["mark confirmed", "approve", "provenance"]),
    ("workspace::MarkUpToDate", &["mark record up to date", "stale", "restamp"]),
    ("workspace::NewSectionOfLevel", &["part", "act", "book", "chapter", "folder"]),
    ("workspace::MoveTo", &["move scene to chapter", "move chapter to part", "reorder", "rearrange"]),
    ("workspace::NewNote", &["idea", "jot", "scratch", "memo", "document"]),
    ("workspace::NewNoteFolder", &["directory"]),
    ("workspace::NewNoteFromTemplate", &["character note", "draft character", "fields"]),
    ("workspace::SetNoteTemplate", &["add fields", "remove fields", "note type"]),
    ("workspace::MoveNote", &["organize", "file away"]),
    ("workspace::MoveToCodex", &["promote", "make entity", "canon", "character"]),
    ("workspace::MoveToNotes", &["move entity to notes", "demote", "not canon"]),
    ("workspace::MoveToGroup", &["move entity to group", "main character", "minor character", "folder", "category"]),
    ("workspace::OpenTimeline", &["chronology", "calendar", "events", "dates"]),
    ("workspace::OpenKnowledge", &["who knows what", "secrets", "reveals"]),
    ("workspace::OpenFindings", &["plot holes", "contradictions", "inconsistencies", "problems", "continuity", "issues"]),
    ("workspace::NewFinding", &["plot hole", "contradiction", "inconsistency", "problem", "issue"]),
    ("workspace::ResolveFinding", &["fixed", "done"]),
    ("workspace::DismissFinding", &["ignore", "not a problem"]),
    ("workspace::OpenThreads", &["plot lines", "subplots", "storylines", "arcs"]),
    ("workspace::Help", &["documentation", "manual", "docs"]),
    ("workspace::OpenManual", &["documentation", "help", "docs", "guide"]),
    ("picker::Manual", &["documentation", "help", "docs", "how do i"]),
    ("picker::Themes", &["colors", "colour scheme", "color scheme", "dark mode", "light mode", "appearance"]),
    ("picker::Everything", &["search", "find", "jump", "open"]),
    ("picker::Entities", &["go to entity", "sheet", "codex", "character", "location"]),
    ("picker::Scenes", &["find scene", "jump to scene", "open scene"]),
    ("scene_editor::AddComment", &["note", "annotate", "remark"]),
    ("scene_editor::AddSuggestion", &["track changes", "propose edit", "replace"]),
    ("scene_editor::GoToEntity", &["go to entity", "open sheet", "definition"]),
    ("scene_editor::NextDiagnostic", &["next diagnostic", "spell check"]),
    ("scene_editor::PreviousDiagnostic", &["previous diagnostic", "spell check"]),
    ("scene_editor::FixDiagnostic", &["spelling", "correct", "spell check", "quick fix"]),
    ("scene_editor::AddWordToDictionary", &["learn spelling", "ignore word", "spelling"]),
    ("scene_editor::LinkSelectionToEntity", &["link to entity", "mention", "character", "tag"]),
    ("scene_editor::DontLinkHere", &["unlink", "not a name", "ignore"]),
    ("scene_editor::InsertSceneBreak", &["section break", "separator", "asterism", "dinkus"]),
    ("scene_editor::ToggleQuote", &["blockquote", "epigraph", "indent"]),
    ("scene_editor::ToggleItalic", &["emphasis", "underline"]),
    ("scene_editor::ToggleBold", &["strong"]),
    ("scene_editor::ShowContextMenu", &["right click", "menu key"]),
    ("entity_sheet::FocusFields", &["go to sheet fields", "form"]),
    ("entity_sheet::FocusProse", &["go to sheet prose", "text"]),
    ("record_sheet::FocusForm", &["go to record fields", "sheet", "form"]),
    ("longhand::UseVimKeymap", &["modal editing", "vi"]),
    ("longhand::UseHelixKeymap", &["modal editing", "kakoune"]),
    ("longhand::ReloadKeymaps", &["key bindings", "shortcuts", "config"]),
    ("workspace::OpenSettings", &["preferences", "options", "configure", "config", "setup"]),
    ("workspace::FindInProject", &["search", "grep", "look for", "everywhere", "all scenes"]),
    ("workspace::ReplaceInProject", &["rename", "find and replace", "search and replace", "substitute"]),
    ("longhand::ImportScrivener", &["scrivx", "migrate"]),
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

    /// The words that the app's own replaced (`docs/design/ui/README.md`,
    /// "One word per thing") still find the commands.
    #[test]
    fn the_old_words_find_their_commands() {
        for (old, name) in [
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
        ] {
            let keywords = super::KEYWORDS.iter().find(|(n, _)| *n == name).map_or(&[][..], |(_, k)| *k);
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
                .chain(super::ALIASES.iter().map(|(n, _)| *n))
                .chain(super::KEYWORDS.iter().map(|(n, _)| *n));
            for name in named {
                assert!(commands.iter().any(|c| c.name == name), "{name} is not a listed command");
            }
            assert!(!commands.iter().any(|c| c.name.starts_with("input::")), "GPUI Kit's actions aren't listed");
        });
    }
}
