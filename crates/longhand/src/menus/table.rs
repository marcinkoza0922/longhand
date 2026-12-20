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
                    // Version Control Settings… isn't here: it opens the
                    // Version control page of Project Settings….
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
            cmd("Add Research…", "workspace::AddResearch"),
            Item::Submenu {
                label: "Export",
                items: &[cmd("Manuscript…", "workspace::Export"), cmd("Project Archive…", "workspace::ExportArchive")],
            },
            SEP,
            app("Settings…", "workspace::OpenSettings"),
            cmd("Project Settings…", "workspace::OpenNovelSettings"),
            cmd("Edit Structure…", "workspace::EditStructure"),
            cmd("Manage Schemas…", "workspace::ManageSchemas"),
            app("Quit", "longhand::Quit"),
        ],
    },
    Menu {
        name: "&Edit",
        items: &[
            // The text box's own commands.
            cmd("Undo", "input::Undo"),
            cmd("Redo", "input::Redo"),
            cmd("Undo Binder Change", "workspace::UndoBinder"),
            cmd("Cut", "input::Cut"),
            cmd("Copy", "input::Copy"),
            cmd("Paste", "input::Paste"),
            cmd("Select All", "input::SelectAll"),
            cmd("Quick Note…", "workspace::QuickNote"),
            Item::Submenu {
                label: "Next Time",
                items: &[
                    cmd("Leave a Reminder…", "workspace::NextTime"),
                    cmd("Jump to Reminder", "workspace::JumpToReminder"),
                    cmd("Dismiss Reminder", "workspace::DismissReminder"),
                ],
            },
            cmd("Send Selection to Notes", "workspace::SendSelectionToNotes"),
            SEP,
            cmd("Find", "input::Search"),
            cmd("Find in Project", "workspace::FindInProject"),
            cmd("Replace in Project", "workspace::ReplaceInProject"),
            SEP,
            cmd("Rename…", "workspace::RenameItem"),
            cmd("Change ID…", "workspace::ChangeItemId"),
            cmd("Change Template…", "workspace::ChangeTemplate"),
            cmd("Edit Schema…", "workspace::EditSchema"),
            cmd("Move to…", "workspace::MoveTo"),
            cmd("Split Scene Here", "workspace::SplitScene"),
            cmd("Merge with Next Scene…", "workspace::MergeWithNextScene"),
            cmd("Note Template…", "workspace::SetNoteTemplate"),
            cmd("Move Note to Codex…", "workspace::MoveToCodex"),
            cmd("Move Entry to Notes…", "workspace::MoveToNotes"),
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
            cmd("Small caps", "scene_editor::ToggleSmallCaps"),
            cmd("Character formatting…", "scene_editor::DraftFormat"),
            cmd("Style…", "scene_editor::ChooseStyle"),
            cmd("Create style from selection…", "scene_editor::CreateStyle"),
            Item::Submenu { label: "Characters", items: &[
            cmd("Font family…", "scene_editor::FontFamily"),
            cmd("Font size…", "scene_editor::FontSize"),
            cmd("Text color…", "scene_editor::TextColor"),
            cmd("Highlight color…", "scene_editor::HighlightColor"),
            ] },
            Item::Submenu { label: "Paragraph", items: &[
            cmd("Align left", "scene_editor::AlignLeft"),
            cmd("Center", "scene_editor::AlignCenter"),
            cmd("Align right", "scene_editor::AlignRight"),
            cmd("Justify", "scene_editor::Justify"),
            cmd("Paragraph indents…", "scene_editor::ParagraphIndents"),
            cmd("Line spacing…", "scene_editor::LineSpacing"),
            cmd("Paragraph spacing…", "scene_editor::ParagraphSpacing"),
            cmd("Body", "scene_editor::BodyStyle"),
            ] },
            cmd("Clear formatting", "scene_editor::ClearFormatting"),
            cmd("Use theme colors on screen", "scene_editor::ThemeColors"),
            cmd("Paste as plain text", "scene_editor::PastePlain"),
            cmd("Quote", "scene_editor::ToggleQuote"),
            cmd("Scene Break", "scene_editor::InsertSceneBreak"),
            SEP,
            cmd("Comment…", "scene_editor::AddComment"),
            cmd("Suggestion…", "scene_editor::AddSuggestion"),
            cmd("Link to Entry…", "scene_editor::LinkSelectionToEntity"),
            cmd("Don't Link Here", "scene_editor::DontLinkHere"),
        ],
    },
    Menu {
        name: "&View",
        items: &[
            cmd("Binder", "workspace::ToggleBinder"),
            cmd("Inspector", "workspace::ToggleInspector"),
            cmd("Bottom Panel", "workspace::ToggleBottomPanel"),
            Item::Submenu {
                label: "Layout",
                items: &[
                    cmd("Writing", "workspace::WritingLayout"),
                    cmd("Reviewing", "workspace::ReviewingLayout"),
                    SEP,
                    cmd("Switch Layout", "workspace::SwitchLayout"),
                    cmd("Line Length and Spacing…", "workspace::LayoutSpacing"),
                ],
            },
            SEP,
            cmd("Split Pane…", "workspace::SplitPane"),
            cmd("Open Selection in Other Pane", "workspace::OpenToSide"),
            cmd("Close Pane", "workspace::ClosePane"),
            SEP,
            cmd("Corkboard", "workspace::OpenCorkboard"),
            cmd("Outline", "workspace::OpenOutline"),
            cmd("Threads", "workspace::OpenThreads"),
            Item::Submenu {
                label: "Planning",
                items: &[
                    cmd("Filter Scenes…", "manuscript_view::FilterScenes"),
                    cmd("Clear Scene Filters", "manuscript_view::ClearFilters"),
                    cmd("Thread Legend", "manuscript_view::ToggleThreadLegend"),
                    cmd("Compact Cards", "manuscript_view::ToggleCompactCards"),
                    cmd("Larger Cards", "manuscript_view::CardSizeUp"),
                    cmd("Smaller Cards", "manuscript_view::CardSizeDown"),
                    cmd("Cycle Card Color Stripe", "manuscript_view::CycleColorBy"),
                    cmd("Rows / Columns Layout", "manuscript_view::ToggleColumnsMode"),
                    cmd("Card Details…", "manuscript_view::ChooseCardDetails"),
                    cmd("Outline Columns…", "manuscript_view::ChooseColumns"),
                    cmd("Column Settings…", "manuscript_view::ColumnOptions"),
                ],
            },
            cmd("Read the Manuscript", "workspace::OpenReading"),
            cmd("Reader Mode", "workspace::ReaderMode"),
            cmd("Continue Reading", "workspace::ContinueReading"),
            cmd("Edit Previous Scene in Read", "workspace::EditPreviousScene"),
            cmd("Edit Next Scene in Read", "workspace::EditNextScene"),
            SEP,
            cmd("Progress", "workspace::OpenProgress"),
            cmd("Set Session Goal…", "workspace::SetSessionGoal"),
            Item::Submenu {
                label: "Progress Options",
                items: &[
                    cmd("Switch Word and Revision Progress", "workspace::ToggleRevisionProgress"),
                    cmd("Set Daily Revision Goal…", "workspace::SetRevisionGoal"),
                    cmd("Choose Revision Scope…", "workspace::ChooseRevisionScope"),
                    cmd("Toggle Writing Streak", "workspace::ToggleProgressStreak"),
                    cmd("Toggle Projected Finish Date", "workspace::ToggleFinishProjection"),
                ],
            },
            SEP,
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
            Item::Submenu {
                label: "Marks",
                items: &[
                    cmd("Clean Page", "workspace::ToggleCleanPage"),
                    SEP,
                    cmd("Entry Links", "workspace::ToggleLinkMarks"),
                    cmd("Comments", "workspace::ToggleCommentMarks"),
                    cmd("Suggestions", "workspace::ToggleSuggestionMarks"),
                    cmd("Findings", "workspace::ToggleFindingMarks"),
                    cmd("Revision Marks", "workspace::ToggleRevisionMarks"),
                    cmd("Spelling and Grammar", "workspace::ToggleDiagnosticMarks"),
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
            cmd("Command Palette", "picker::Commands"),
            cmd("Scene…", "picker::Scenes"),
            cmd("Entry…", "picker::Entities"),
            cmd("Anything…", "picker::Everything"),
            cmd("Recent…", "picker::Recent"),
            cmd("Annotations…", "picker::Annotations"),
            SEP,
            cmd("Go to Entry", "scene_editor::GoToEntity"),
            cmd("Next Review Item", "workspace::NextReviewItem"),
            cmd("Previous Review Item", "workspace::PreviousReviewItem"),
            cmd("Next Spelling or Grammar Issue", "scene_editor::NextDiagnostic"),
            cmd("Previous Spelling or Grammar Issue", "scene_editor::PreviousDiagnostic"),
            cmd("Next Finding Passage", "workspace::NextFindingPassage"),
            cmd("Previous Finding Passage", "workspace::PreviousFindingPassage"),
            SEP,
            cmd("Focus Binder", "workspace::FocusBinder"),
            cmd("Focus Editor", "workspace::FocusEditor"),
            cmd("Focus Other Pane", "workspace::FocusOtherPane"),
            cmd("Focus Inspector", "workspace::FocusInspector"),
            cmd("Focus Bottom Panel", "workspace::FocusBottomPanel"),
        ],
    },
    Menu {
        name: "&Project",
        items: &[
            cmd("New Scene", "workspace::NewScene"),
            cmd("New Chapter", crate::commands::NEW_SECTION),
            cmd("New Section…", "workspace::NewSectionOfLevel"),
            cmd("New Thread…", "workspace::NewThread"),
            SEP,
            cmd("Corkboard", "workspace::OpenCorkboard"),
            cmd("Outline", "workspace::OpenOutline"),
            cmd("Threads", "workspace::OpenThreads"),
            cmd("Read the Manuscript", "workspace::OpenReading"),
            SEP,
            cmd("Explore Manuscript Datasets…", "workspace::OpenDatasets"),
            cmd("New View…", "workspace::NewView"),
            cmd("Custom Views…", "workspace::CustomViews"),
            SEP,
            cmd("Edit Structure…", "workspace::EditStructure"),
            cmd("Project Settings…", "workspace::OpenNovelSettings"),
        ],
    },
    Menu {
        name: "&Codex",
        items: &[
            cmd("New Entry…", "workspace::NewEntity"),
            cmd("New Type…", "workspace::NewEntityType"),
            cmd("New Event…", "workspace::NewEvent"),
            cmd("New Fact…", "workspace::NewFact"),
            cmd("New Calendar…", "workspace::NewCalendar"),
            SEP,
            cmd("Manage Schemas…", "workspace::ManageSchemas"),
            cmd("Edit / View Entry", "entity_sheet::ToggleEditMode"),
            cmd("Edit Type", "workspace::EditEntityType"),
            cmd("Change Entry Type…", "workspace::MoveToGroup"),
            cmd("Review Mentions…", "workspace::ReviewMentions"),
            cmd("Mark Reviewed", "workspace::MarkConfirmed"),
            cmd("Mark Up to Date", "workspace::MarkUpToDate"),
            SEP,
            cmd("Timeline", "workspace::OpenTimeline"),
            cmd("Knowledge Matrix", "workspace::OpenKnowledge"),
        ],
    },
    Menu {
        name: "&Revise",
        items: &[
            cmd("Move Selection to Cuts", "workspace::MoveToCuts"),
            cmd("Save Scene Version…", "workspace::SaveSceneVersion"),
            cmd("Scene Cuts…", "workspace::ShowCuts"),
            SEP,
            cmd("Start Revision Pass…", "workspace::StartRevisionPass"),
            cmd("Stop Revision Pass", "workspace::StopRevisionPass"),
            cmd("Finish Scene Review", "workspace::FinishSceneReview"),
            cmd("Reopen Scene Review", "workspace::ReopenSceneReview"),
            cmd("Next Scene to Review", "workspace::NextSceneReview"),
            Item::Submenu {
                label: "Manage Passes",
                items: &[
                    cmd("Accept All Marks in a Pass…", "workspace::AcceptAllMarksOfPass"),
                    cmd("Rename Pass…", "workspace::RenameRevisionPass"),
                    cmd("Recolor Pass…", "workspace::RecolorRevisionPass"),
                    cmd("Delete Pass…", "workspace::DeleteRevisionPass"),
                ],
            },
            SEP,
            cmd("Review", "workspace::ShowReview"),
            cmd("Spelling and Grammar", "workspace::ShowDiagnostics"),
            cmd("Findings", "workspace::OpenFindings"),
            Item::Submenu {
                label: "Findings",
                items: &[
                    cmd("New Finding from Selection…", "workspace::NewFinding"),
                    cmd("Add Selection to Finding…", "workspace::AddToFinding"),
                    SEP,
                    cmd("Dismiss Finding…", "workspace::DismissFinding"),
                    cmd("Resolve Finding", "workspace::ResolveFinding"),
                    cmd("Reopen Finding", "workspace::ReopenFinding"),
                    cmd("Delete Finding…", "workspace::DeleteFinding"),
                ],
            },
            Item::Submenu {
                label: "Editorial",
                items: &[
                    cmd("Style Sheet", "workspace::OpenStyleSheet"),
                    cmd("Standing Instructions", "workspace::OpenStandingInstructions"),
                    cmd("Agent Instructions", "workspace::OpenAgentInstructions"),
                    cmd("Checks and Review Brief", "workspace::OpenEditorialChecks"),
                    cmd("Rules and Prose Statistics", "workspace::OpenRules"),
                    cmd("Findings", "workspace::OpenFindings"),
                ],
            },
            Item::Submenu {
                label: "Proposals",
                items: &[
                    cmd("Accept Proposal", "workspace::AcceptProposal"),
                    cmd("Reject Proposal", "workspace::RejectProposal"),
                    cmd("Undo Agent Task…", "workspace::UndoAgentTask"),
                ],
            },
        ],
    },
    Menu {
        name: "&Help",
        items: &[
            app("Manual", "workspace::Help"),
            app("Search the Manual…", "picker::Manual"),
            app("Keyboard Reference", "workspace::KeyboardReference"),
            SEP,
            app("Open the Sample Novel", "longhand::OpenSampleNovel"),
            SEP,
            app("About Longhand", "longhand::About"),
        ],
    },
];
