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
            app("Open Project Archive…", "longhand::OpenArchive"),
            SEP,
            cmd("New Document…", "workspace::NewDocument"),
            cmd("New Folder…", "workspace::NewManuscriptFolder"),
            cmd("New Manuscript…", "workspace::NewManuscript"),
            SEP,
            cmd("Save", "workspace::Save"),
            Item::Submenu {
                label: "Version Control",
                items: &[
                    cmd("Checkpoint…", "workspace::Checkpoint"),
                    cmd("History", "workspace::ShowHistory"),
                    cmd("Save Snapshot…", "workspace::SaveSnapshot"),
                    cmd("Snapshots and Backups…", "workspace::ShowSnapshots"),
                    cmd("Restore Version…", "workspace::RestoreVersion"),
                    SEP,
                    cmd("Check for Changes", "workspace::CheckForChanges"),
                    cmd("Push", "workspace::Push"),
                    cmd("Large Files…", "workspace::LargeFiles"),
                ],
            },
            SEP,
            Item::Submenu {
                label: "Import",
                items: &[
                    app("Manuscript…", "workspace::ImportManuscript"),
                    cmd("Compare Returned Draft…", "workspace::CompareReturnedDraft"),
                    app("Scrivener Project…", "longhand::ImportScrivener"),
                    cmd("Theme…", "workspace::ImportTheme"),
                ],
            },
            cmd("New Note…", "workspace::NewNote"),
            cmd("New Page…", "workspace::NewPage"),
            cmd("Add Web Page…", "workspace::AddWebPage"),
            cmd("New Notes or Research Folder…", "workspace::NewNoteFolder"),
            cmd("Add Files…", "workspace::AddFiles"),
            cmd("Browse Folder Images…", "workspace::BrowseImages"),
            cmd("Add Research…", "workspace::AddResearch"),
            cmd("New research page…", "workspace::NewResearchPage"),
            cmd("Collate…", "workspace::OpenCollate"),
            Item::Submenu {
                label: "Export",
                items: &[
                    cmd("Manuscript…", "workspace::Export"),
                    cmd("Project Archive…", "workspace::ExportArchive"),
                ],
            },
            SEP,
            app("Settings…", "workspace::OpenSettings"),
            cmd("Manuscript Settings…", "workspace::OpenNovelSettings"),
            app("Quit", "longhand::Quit"),
        ],
    },
    Menu {
        name: "&Edit",
        items: &[
            cmd("Undo", "input::Undo"),
            cmd("Redo", "input::Redo"),
            cmd("Cut", "input::Cut"),
            cmd("Copy", "input::Copy"),
            cmd("Paste", "input::Paste"),
            cmd("Paste as Plain Text", "scene_editor::PastePlain"),
            cmd("Select All", "input::SelectAll"),
            SEP,
            cmd("Find", "workspace::Find"),
            cmd("Find in Project", "workspace::FindInProject"),
            cmd("Replace in Project", "workspace::ReplaceInProject"),
            SEP,
            cmd("Quick Note…", "workspace::QuickNote"),
            cmd("Relate…", "workspace::Relate"),
            cmd("Relate to other pane", "workspace::RelateBeside"),
            cmd("Related items…", "workspace::RelatedItems"),
            Item::Submenu {
                label: "Recording",
                items: &[
                    cmd("Play or Pause Recording", "workspace::PlayRecording"),
                    cmd("Skip Recording Back 5 s", "workspace::RecordingBack"),
                    cmd("Skip Recording Forward 5 s", "workspace::RecordingForward"),
                    cmd("Add Observation…", "workspace::RecordingObservation"),
                    cmd("Start Range", "workspace::RecordingStart"),
                    cmd("End Range…", "workspace::RecordingEnd"),
                    cmd("Replay Range", "workspace::RecordingReplay"),
                    cmd("Loop Range", "workspace::RecordingLoop"),
                ],
            },
            Item::Submenu {
                label: "Reminder",
                items: &[
                    cmd("Leave a Reminder…", "workspace::NextTime"),
                    cmd("Jump to Reminder", "workspace::JumpToReminder"),
                    cmd("Dismiss Reminder", "workspace::DismissReminder"),
                ],
            },
            cmd("Send Selection to Notes", "workspace::SendSelectionToNotes"),
            SEP,
            cmd("Split File", "workspace::SplitScene"),
            cmd("Merge with Previous File…", "workspace::MergeWithPreviousFile"),
            cmd("Merge with Next File…", "workspace::MergeWithNextScene"),
            cmd("Move Selection to Cuts", "workspace::MoveToCuts"),
            cmd("Scene Cuts…", "workspace::ShowCuts"),
            SEP,
            cmd("Rename…", "workspace::RenameItem"),
            cmd("Move to…", "workspace::MoveTo"),
            cmd("Delete…", "workspace::DeleteItem"),
        ],
    },
    Menu {
        name: "F&ormat",
        items: &[
            cmd("Bold", "scene_editor::ToggleBold"),
            cmd("Italic", "scene_editor::ToggleItalic"),
            cmd("Underline", "scene_editor::ToggleUnderline"),
            cmd("Strikethrough", "scene_editor::ToggleStrike"),
            cmd("Small Caps", "scene_editor::ToggleSmallCaps"),
            cmd("Style…", "scene_editor::ChooseStyle"),
            Item::Submenu {
                label: "Characters",
                items: &[
                    cmd("Character Formatting…", "scene_editor::DraftFormat"),
                    cmd("Font Family…", "scene_editor::FontFamily"),
                    cmd("Font Size…", "scene_editor::FontSize"),
                    cmd("Text Color…", "scene_editor::TextColor"),
                    cmd("Text Background…", "scene_editor::HighlightColor"),
                ],
            },
            Item::Submenu {
                label: "Paragraph",
                items: &[
                    cmd("Align Left", "scene_editor::AlignLeft"),
                    cmd("Center", "scene_editor::AlignCenter"),
                    cmd("Align Right", "scene_editor::AlignRight"),
                    cmd("Justify", "scene_editor::Justify"),
                    cmd("Paragraph Indents…", "scene_editor::ParagraphIndents"),
                    cmd("Line Spacing…", "scene_editor::LineSpacing"),
                    cmd("Paragraph Spacing…", "scene_editor::ParagraphSpacing"),
                    cmd("Body", "scene_editor::BodyStyle"),
                ],
            },
            cmd("Clear Formatting", "scene_editor::ClearFormatting"),
            cmd("Use Theme Colors on Screen", "scene_editor::ThemeColors"),
            SEP,
            cmd("Quote", "scene_editor::ToggleQuote"),
            cmd("Image…", "scene_editor::InsertImage"),
            cmd("Scene Break", "scene_editor::InsertSceneBreak"),
        ],
    },
    Menu {
        name: "&View",
        items: &[
            cmd("Binder", "workspace::ToggleBinder"),
            cmd("Inspector", "workspace::ToggleInspector"),
            cmd("Bottom Panel", "workspace::ToggleBottomPanel"),
            cmd("Navigation Controls", "workspace::ToggleNavigationControls"),
            Item::Submenu {
                label: "Toolbars",
                items: &[
                    cmd("Formatting Toolbar", "workspace::ToggleFormattingToolbar"),
                    cmd("Editorial Toolbar", "workspace::ToggleEditorialToolbar"),
                ],
            },
            SEP,
            cmd("Split Pane…", "workspace::SplitPane"),
            cmd("Open Item in Other Pane", "workspace::OpenToSide"),
            cmd("Close Pane", "workspace::ClosePane"),
            SEP,
            cmd("Corkboard", "workspace::OpenCorkboard"),
            cmd("Outline", "workspace::OpenOutline"),
            cmd("Threads", "workspace::OpenThreads"),
            cmd("Continuous Draft", "workspace::OpenReading"),
            SEP,
            cmd("Timeline", "workspace::OpenTimeline"),
            cmd("Knowledge Matrix", "workspace::OpenKnowledge"),
            cmd("Progress", "workspace::OpenProgress"),
            cmd("History", "workspace::ShowHistory"),
            SEP,
            cmd("Focus Mode", "workspace::ToggleFocusMode"),
            cmd("Reading Mode", "workspace::ReadingMode"),
            cmd("Typewriter Scrolling", "workspace::ToggleTypewriterScrolling"),
            Item::Submenu {
                label: "Marks",
                items: &[
                    cmd("Hide All Marks", "workspace::ToggleCleanPage"),
                    SEP,
                    cmd("Entry Links", "workspace::ToggleLinkMarks"),
                    cmd("Comments", "workspace::ToggleCommentMarks"),
                    cmd("Highlights", "workspace::ToggleHighlightMarks"),
                    cmd("Suggestions", "workspace::ToggleSuggestionMarks"),
                    cmd("Issues", "workspace::ToggleFindingMarks"),
                    cmd("Previous Edits", "workspace::ToggleRevisionMarks"),
                    cmd("Spelling and Grammar", "workspace::ToggleDiagnosticMarks"),
                ],
            },
            Item::Submenu {
                label: "Zoom",
                items: &[
                    cmd("Zoom In", "workspace::ZoomIn"),
                    cmd("Zoom Out", "workspace::ZoomOut"),
                    cmd("Reset Zoom", "workspace::ResetZoom"),
                ],
            },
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
            cmd("Back", "workspace::Back"),
            cmd("Forward", "workspace::Forward"),
            cmd("Previous Scene", "workspace::PreviousScene"),
            cmd("Next Scene", "workspace::NextScene"),
            SEP,
            cmd("Go to Top", "workspace::ScrollToTop"),
            cmd("Page Up", "workspace::ScrollPageUp"),
            cmd("Page Down", "workspace::ScrollPageDown"),
            cmd("Go to Bottom", "workspace::ScrollToBottom"),
            SEP,
            cmd("Open Command Palette", "picker::Commands"),
            cmd("Scene…", "picker::Scenes"),
            cmd("Codex Entry…", "picker::Entities"),
            cmd("Anything…", "picker::Everything"),
            cmd("Recent…", "picker::Recent"),
            cmd("Annotations…", "picker::Annotations"),
            SEP,
            cmd("Go to Codex Entry", "scene_editor::GoToEntity"),
            cmd("Next Review Item", "workspace::NextReviewItem"),
            cmd("Previous Review Item", "workspace::PreviousReviewItem"),
            SEP,
            cmd("Focus Binder", "workspace::FocusBinder"),
            cmd("Focus Editor", "workspace::FocusEditor"),
            cmd("Focus Other Pane", "workspace::FocusOtherPane"),
            cmd("Focus Inspector", "workspace::FocusInspector"),
            cmd("Focus Bottom Panel", "workspace::FocusBottomPanel"),
        ],
    },
    Menu {
        name: "&Story",
        items: &[
            cmd("New Codex Entry…", "workspace::NewEntity"),
            cmd("Link to Entry…", "scene_editor::LinkSelectionToEntity"),
            cmd("Unlink Entry", "scene_editor::DontLinkHere"),
            cmd("Mark Up to Date", "workspace::MarkUpToDate"),
            SEP,
            cmd("Highlight", "scene_editor::ToggleHighlight"),
            cmd("Highlight Color…", "scene_editor::ChooseHighlightColor"),
            cmd("Add Comment…", "scene_editor::AddComment"),
            cmd("Suggesting", "workspace::Suggesting"),
            cmd("Suggest Change…", "scene_editor::AddSuggestion"),
            SEP,
            cmd("Issues", "workspace::OpenIssues"),
            cmd("Report Issue…", "workspace::NewFinding"),
            cmd("Add to Issue…", "workspace::AddToFinding"),
            Item::Submenu {
                label: "Scene Review",
                items: &[
                    cmd("Mark Scene Reviewed", "workspace::FinishSceneReview"),
                    cmd("Reopen Scene Review", "workspace::ReopenSceneReview"),
                    cmd("Next Scene to Review", "workspace::NextSceneReview"),
                ],
            },
            SEP,
            Item::Submenu {
                label: "Manuscript",
                items: &[
                    cmd("Exclude / Include in Draft", "workspace::ToggleExcluded"),
                    cmd("Collation Hint…", "workspace::SetHint"),
                    cmd("Convert to Folder", "workspace::MakeFolder"),
                    cmd("Combine Folder into One File…", "workspace::ConsolidateFolder"),
                    SEP,
                    cmd("Explore Manuscript Datasets…", "workspace::OpenDatasets"),
                ],
            },
            Item::Submenu {
                label: "Agent",
                items: &[
                    cmd("Approve Agent Item", "workspace::MarkConfirmed"),
                    cmd("Undo Agent Task…", "workspace::UndoAgentTask"),
                    cmd("Open Agent", "workspace::OpenAgent"),
                    cmd("Choose Agent…", "workspace::ChooseAgent"),
                    SEP,
                    cmd("Agent Instructions…", "workspace::OpenAgentInstructions"),
                ],
            },
        ],
    },
    Menu {
        name: "&Help",
        items: &[
            app("Manual", "workspace::Help"),
            app("Search Manual", "picker::Manual"),
            app("Keyboard Reference", "workspace::KeyboardReference"),
            SEP,
            app("Open the Sample Novel", "longhand::OpenSampleNovel"),
            SEP,
            app("About Longhand…", "longhand::About"),
        ],
    },
];
