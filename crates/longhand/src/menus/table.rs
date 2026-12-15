//! The menus, as a table (`docs/design/ui/menus.md#the-menus`).
//!
//! Every item names a command, the same name the palette lists and a keymap
//! binds (`workspace::Save`), and its key comes from the active keymap. To add
//! an item, add a line: `cmd` for a command that needs a project, `app` for
//! one that also works on the welcome screen. A test checks that every name
//! is a real command.

use crate::config::Preset;

/// Where a command works, so the welcome screen shows only what it can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Only with a project open.
    Project,
    /// On the welcome screen too.
    App,
}

/// A menu in the menu bar. `&` marks its mnemonic, the letter `Alt` opens it
/// with in the Standard keymap.
pub struct Menu {
    pub name: &'static str,
    pub items: &'static [Item],
}

pub enum Item {
    /// A command, by name, with its label.
    Command {
        label: &'static str,
        command: &'static str,
        scope: Scope,
    },
    Separator,
    Submenu {
        label: &'static str,
        items: &'static [Item],
    },
    /// One of the keymap presets, checked when it is the active one.
    Preset {
        label: &'static str,
        command: &'static str,
        preset: Preset,
    },
    /// Open Recent's projects, most recent first.
    RecentProjects,
}

/// A command that needs a project.
const fn cmd(label: &'static str, command: &'static str) -> Item {
    Item::Command { label, command, scope: Scope::Project }
}

/// A command that works on the welcome screen too.
const fn app(label: &'static str, command: &'static str) -> Item {
    Item::Command { label, command, scope: Scope::App }
}

const SEP: Item = Item::Separator;

pub const MENUS: &[Menu] = &[
    Menu {
        name: "&File",
        items: &[
            app("New Project…", "longhand::NewProject"),
            app("Open Project…", "longhand::OpenProject"),
            Item::Submenu { label: "Open Recent", items: &[Item::RecentProjects] },
            app("Open Archive…", "longhand::OpenArchive"),
            cmd("Close Project", "longhand::CloseProject"),
            SEP,
            cmd("New Scene", "workspace::NewScene"),
            // With the name of the novel's lowest level.
            cmd("New Chapter", crate::commands::NEW_SECTION),
            cmd("New Section…", "workspace::NewSectionOfLevel"),
            Item::Submenu {
                label: "New in Notes",
                items: &[
                    cmd("Note…", "workspace::NewNote"),
                    cmd("Note from Template…", "workspace::NewNoteFromTemplate"),
                    cmd("Folder…", "workspace::NewNoteFolder"),
                ],
            },
            SEP,
            cmd("Save", "workspace::Save"),
            cmd("Checkpoint…", "workspace::Checkpoint"),
            SEP,
            Item::Submenu {
                label: "Import",
                items: &[
                    cmd("Manuscript…", "workspace::ImportManuscript"),
                    app("Scrivener Project…", "longhand::ImportScrivener"),
                    cmd("Theme…", "workspace::ImportTheme"),
                ],
            },
            cmd("Add Research…", "workspace::AddResearch"),
            Item::Submenu {
                label: "Export",
                items: &[cmd("Manuscript…", "workspace::Export"), cmd("Project Archive…", "workspace::ExportArchive")],
            },
            SEP,
            app("Settings…", "workspace::OpenSettings"),
            cmd("Novel Settings…", "workspace::OpenNovelSettings"),
            app("Quit", "longhand::Quit"),
        ],
    },
    Menu {
        name: "&Edit",
        items: &[
            // The text box's own commands.
            cmd("Undo", "input::Undo"),
            cmd("Redo", "input::Redo"),
            cmd("Cut", "input::Cut"),
            cmd("Copy", "input::Copy"),
            cmd("Paste", "input::Paste"),
            cmd("Select All", "input::SelectAll"),
            SEP,
            cmd("Find", "input::Search"),
            cmd("Find in Project", "workspace::FindInProject"),
            cmd("Replace in Project", "workspace::ReplaceInProject"),
            SEP,
            cmd("Rename…", "workspace::RenameItem"),
            cmd("Change ID…", "workspace::ChangeItemId"),
            cmd("Move to…", "workspace::MoveTo"),
            cmd("Note Template…", "workspace::SetNoteTemplate"),
            cmd("Move Note to Codex…", "workspace::MoveToCodex"),
            cmd("Move Entity to Notes…", "workspace::MoveToNotes"),
            cmd("Delete…", "workspace::DeleteItem"),
        ],
    },
    Menu {
        name: "F&ormat",
        items: &[
            cmd("Bold", "scene_editor::ToggleBold"),
            cmd("Italic", "scene_editor::ToggleItalic"),
            cmd("Quote", "scene_editor::ToggleQuote"),
            cmd("Scene Break", "scene_editor::InsertSceneBreak"),
            SEP,
            cmd("Comment…", "scene_editor::AddComment"),
            cmd("Suggestion…", "scene_editor::AddSuggestion"),
            cmd("Link to Entity…", "scene_editor::LinkSelectionToEntity"),
            cmd("Don't Link Here", "scene_editor::DontLinkHere"),
        ],
    },
    Menu {
        name: "&View",
        items: &[
            cmd("Binder", "workspace::ToggleBinder"),
            cmd("Inspector", "workspace::ToggleInspector"),
            cmd("Bottom Panel", "workspace::ToggleBottomPanel"),
            SEP,
            cmd("Cycle Editor View", "workspace::CycleEditorView"),
            Item::Submenu {
                label: "Zoom",
                items: &[
                    cmd("Zoom In", "workspace::ZoomIn"),
                    cmd("Zoom Out", "workspace::ZoomOut"),
                    cmd("Reset Zoom", "workspace::ResetZoom"),
                ],
            },
            cmd("Focus Mode", "workspace::ToggleFocusMode"),
            cmd("Typewriter Scrolling", "workspace::ToggleTypewriterScrolling"),
            cmd("Revision Marks", "workspace::ToggleRevisionMarks"),
            cmd("Findings in the Prose", "workspace::ToggleFindingMarks"),
            SEP,
            app("Color Theme…", "picker::Themes"),
            Item::Submenu {
                label: "Keymap",
                items: &[
                    Item::Preset {
                        label: "Standard",
                        command: "longhand::UseStandardKeymap",
                        preset: Preset::Standard,
                    },
                    Item::Preset { label: "Helix", command: "longhand::UseHelixKeymap", preset: Preset::Helix },
                    Item::Preset { label: "Vim", command: "longhand::UseVimKeymap", preset: Preset::Vim },
                ],
            },
        ],
    },
    Menu {
        name: "&Go",
        items: &[
            cmd("Command Palette", "picker::Commands"),
            cmd("Scene…", "picker::Scenes"),
            cmd("Entity…", "picker::Entities"),
            cmd("Anything…", "picker::Everything"),
            cmd("Recent…", "picker::Recent"),
            cmd("Annotations…", "picker::Annotations"),
            SEP,
            cmd("Go to Entity", "scene_editor::GoToEntity"),
            cmd("Next Review Item", "workspace::NextReviewItem"),
            cmd("Previous Review Item", "workspace::PreviousReviewItem"),
            cmd("Next Diagnostic", "scene_editor::NextDiagnostic"),
            cmd("Previous Diagnostic", "scene_editor::PreviousDiagnostic"),
            cmd("Next Finding Passage", "workspace::NextFindingPassage"),
            cmd("Previous Finding Passage", "workspace::PreviousFindingPassage"),
            SEP,
            cmd("Focus Binder", "workspace::FocusBinder"),
            cmd("Focus Editor", "workspace::FocusEditor"),
            cmd("Focus Inspector", "workspace::FocusInspector"),
            cmd("Focus Bottom Panel", "workspace::FocusBottomPanel"),
        ],
    },
    Menu {
        name: "&Story",
        items: &[
            cmd("New Entity…", "workspace::NewEntity"),
            cmd("New Entity Type…", "workspace::NewEntityType"),
            cmd("New Event…", "workspace::NewEvent"),
            cmd("New Fact…", "workspace::NewFact"),
            cmd("New Thread…", "workspace::NewThread"),
            cmd("New Calendar…", "workspace::NewCalendar"),
            SEP,
            cmd("Edit Entity Type", "workspace::EditEntityType"),
            cmd("Move Entity to Group…", "workspace::MoveToGroup"),
            cmd("Mark Confirmed", "workspace::MarkConfirmed"),
            cmd("Mark Up to Date", "workspace::MarkUpToDate"),
            SEP,
            cmd("Timeline", "workspace::OpenTimeline"),
            cmd("Knowledge", "workspace::OpenKnowledge"),
            cmd("Threads", "workspace::OpenThreads"),
            cmd("Findings", "workspace::OpenFindings"),
            cmd("Progress", "workspace::OpenProgress"),
            cmd("Open Story View…", "workspace::OpenStoryView"),
            SEP,
            cmd("New Finding from Selection…", "workspace::NewFinding"),
            cmd("Add Selection to Finding…", "workspace::AddToFinding"),
            cmd("Dismiss Finding…", "workspace::DismissFinding"),
            cmd("Resolve Finding", "workspace::ResolveFinding"),
            cmd("Reopen Finding", "workspace::ReopenFinding"),
            cmd("Delete Finding…", "workspace::DeleteFinding"),
            SEP,
            cmd("Set Session Goal…", "workspace::SetSessionGoal"),
        ],
    },
    Menu {
        name: "&Revise",
        items: &[
            cmd("Start Revision Pass…", "workspace::StartRevisionPass"),
            cmd("Stop Revision Pass", "workspace::StopRevisionPass"),
            cmd("Accept All Marks of Pass…", "workspace::AcceptAllMarksOfPass"),
            cmd("Rename Revision Pass…", "workspace::RenameRevisionPass"),
            cmd("Recolor Revision Pass…", "workspace::RecolorRevisionPass"),
            cmd("Delete Revision Pass…", "workspace::DeleteRevisionPass"),
            SEP,
            cmd("Review", "workspace::ShowReview"),
            cmd("Diagnostics", "workspace::ShowDiagnostics"),
            cmd("History", "workspace::ShowHistory"),
            SEP,
            cmd("Accept Proposal", "workspace::AcceptProposal"),
            cmd("Reject Proposal", "workspace::RejectProposal"),
            cmd("Restore Version…", "workspace::RestoreVersion"),
            cmd("Undo Agent Task…", "workspace::UndoAgentTask"),
            SEP,
            cmd("Push", "workspace::Push"),
            cmd("Large Files…", "workspace::LargeFiles"),
            // Version Control Settings… isn't here: it becomes the Version
            // control page of Novel settings (File › Novel Settings…).
        ],
    },
    Menu {
        name: "&Help",
        items: &[
            app("Manual", "workspace::Help"),
            app("Search the Manual…", "picker::Manual"),
            app("Keyboard Reference", "workspace::KeyboardReference"),
            SEP,
            app("About Longhand", "longhand::About"),
        ],
    },
];
