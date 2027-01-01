//! The command palette in a project (`docs/design/ui/keymaps.md`): what it
//! lists with nothing typed, and which commands can run where the writer is.

use std::cmp::Reverse;

use gpui_kit::*;
use longhand_core::entity::Provenance;

use super::split_merge::{MERGE_NEEDS, SPLIT_NEEDS};
use super::Workspace;
use crate::binder::BinderRef;

use crate::commands::{self, Command};
use crate::picker::{self, Picker, PickerItem, Section};

/// How many recently used commands the palette starts with.
const RECENT: usize = 5;

/// Open a dedicated picker or the project's search panel from any view.
const FIND_AND_GO_TO: &[&str] = &["picker::Scenes", "picker::Entities", "workspace::FindInProject", "picker::Manual"];

impl Workspace {
    /// The palette. With nothing typed: the commands used last, a few that
    /// for navigation, a few that fit where the keyboard was, then all of them. Commands that can't
    /// run there are dimmed and come last.
    pub(super) fn on_commands(&mut self, _: &picker::Commands, window: &mut Window, cx: &mut Context<Self>) {
        // Key hints as they apply where the writer was, not in the palette.
        let focus = window.focused(cx).unwrap_or_else(|| self.focus.clone());
        // What Review has selected may be older than the project.
        self.sync_bottom_panel(cx);
        let selection = self.prose_selection(window, cx);
        let recording = self.recording_target("workspace::PlayRecording",cx);
        let mut listed: Vec<(Command, Option<&'static str>)> = (commands::all(cx).into_iter())
            .map(|mut command| {
                if command.name == "workspace::NewScene" && self.creates_scene_immediately(cx) && self.draft_target(cx).is_none() {
                    command.title = "New scene".into();
                }
                if command.name == "workspace::NewDraftPeer" && let Some(id) = self.draft_target(cx) {
                    command.title = super::drafting::label(self.project.drafting_hint(&id)).into();
                }
                if command.name == "workspace::RelatedItems" && !self.has_related() {
                    return (command, Some("with linked notes or research"));
                }
                if let Some((path,_,reason))=self.recording_target(command.name,cx) {
                    if !path.is_empty(){ command.title=format!("{} · {path}",command.title).into(); }
                    return (command,reason);
                }
                let lacks = selection.lacks(command.name).or_else(|| self.command_lacks(&command, &focus, window, cx));
                (command, lacks)
            })
            .filter(|(command, lacks)| {
                if matches!(command.name, "workspace::DraftScene" | "workspace::DraftChapter" | "workspace::DraftAct"
                    | "workspace::DraftPart" | "workspace::DraftSection" | "workspace::SplitIntoScenes" | "workspace::SplitIntoSections"
                    | "workspace::DraftBook" | "workspace::DraftVolume")
                {
                    return lacks.is_none();
                }
                !matches!(command.name, "manuscript_view::ShowInFolder" | "manuscript_view::ToggleUnplaced")
                    || lacks.is_none()
            })
            .collect();
        // Recently used first, most recent first, which settles ties between
        // equally good matches; the rest keep title order.
        let last_used = |name: &str| self.recent_commands.iter().rev().position(|r| r == name);
        listed.sort_by_key(|(command, _)| Reverse(last_used(command.name)));

        let sections = self.palette_sections(&listed, &window.context_stack());
        let items = listed.iter().map(|(command, lacks)| {
            let binding = window.highest_precedence_binding_for_action_in(command.action.as_ref(), &focus);
            let item = PickerItem::new(command.title.clone())
                .keys(binding.as_ref().map(picker::format_binding))
                .aliases(command.aliases)
                .keywords(command.keywords.iter().copied());
            // In an open book, distinguish creating another from editing this one.
            let item = match command.name {
                "longhand::NewProject" => item.detail("Set up a new project"),
                "longhand::QuickStartProject" => item.detail("Create a blank novel"),
                "workspace::OpenCorkboard" | "workspace::OpenOutline" => {
                    let scope = match self.pane.target() {
                        Some(BinderRef::Section(id)) => self.project.structure.section(id),
                        Some(BinderRef::Document(id)) => self.project.document_parent(id),
                        _ => None,
                    };
                    item.detail(scope.map_or_else(|| "Whole manuscript".to_owned(), |s| s.title.clone()))
                }
                _ => item,
            };
            if let Some(lacks) = lacks { item.dimmed(Some((*lacks).into())) } else { item }
        });
        let items = items.collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Run a command…",
            items,
            move |ix, window, cx| {
                let Some((command, lacks)) = listed.get(ix) else { return };
                if let Some(lacks) = lacks {
                    let message = if command.name == "workspace::CompareReturnedDraft" {
                        (*lacks).to_owned()
                    } else {
                        format!("“{}” works {lacks}.", command.title.trim_end_matches('…'))
                    };
                    this.update(cx, |ws, cx| ws.report(message.into(), cx)).ok(); // gone with its window
                    return;
                }
                if this.read_with(cx, |ws,cx|ws.recording_target(command.name,cx).is_some_and(|(_,id,_)|recording.as_ref().is_none_or(|(_,original,_)|id!=*original))).unwrap_or(true){return}
                this.update(cx, |ws, cx| ws.remember_command(command.name, cx)).ok(); // gone with its window
                window.dispatch_action(command.action.boxed_clone(), cx);
            },
            window,
            cx,
        )
        .update(cx, |picker, _| {
            picker.set_help("keyboard.md#the-command-palette");
            picker.set_sections(sections);
        });
    }

    /// Before typing, only All commands includes unavailable actions.
    fn palette_sections(&self, listed: &[(Command, Option<&'static str>)], stack: &[KeyContext]) -> Vec<Section> {
        let runs = |name: &str| listed.iter().position(|(command, lacks)| command.name == name && lacks.is_none());
        let recent: Vec<usize> = self.recent_commands.iter().filter_map(|name| runs(name)).take(RECENT).collect();
        let shortcuts = |names: &[&str]| {
            names.iter().filter_map(|name| runs(name)).filter(|ix| !recent.contains(ix)).collect()
        };
        let find = shortcuts(FIND_AND_GO_TO);
        let suggested = shortcuts(commands::suggested(stack));
        let mut all: Vec<(bool, &SharedString, usize)> =
            (listed.iter().enumerate()).map(|(ix, (command, lacks))| (lacks.is_some(), &command.title, ix)).collect();
        all.sort();
        let all = all.into_iter().map(|(_, _, ix)| ix).collect();
        [("Recent", recent), ("Find and go to", find), ("Suggested", suggested), ("All commands", all)]
            .map(|(heading, items)| Section { heading: heading.into(), items })
            .into()
    }

    /// Why a command can't run with the keyboard at `focus`, as an ending
    /// to "It works …" ("in the timeline", "on an entry"); `None` if it can.
    fn command_lacks(&self, command: &Command, focus: &FocusHandle, window: &Window, cx: &App) -> Option<&'static str> {
        if !window.is_action_available_in(command.action.as_ref(), focus, cx) {
            return Some(commands::works_in(command.name));
        }
        self.lacks(command.name, window, cx).or_else(|| self.prose_editor(cx)?.read(cx).lacks(command.name, cx))
    }

    /// What a command handled here has to have and hasn't. These commands'
    /// handlers say so too, when a key or a menu runs them.
    fn lacks(&self, name: &str, window: &Window, cx: &App) -> Option<&'static str> {
        let target = || self.target(cx);
        let (has, needs) = match name {
            "workspace::CompareReturnedDraft" => {
                return longhand_core::vcs::snapshot::list(self.root())
                    .map_or(Some("History unavailable"), |drafts| super::returned::prerequisite(&drafts));
            }
            "manuscript_view::ShowInFolder" => {
                use crate::manuscript::ManuscriptDoc;
                let available = match self.manuscript() {
                    Some(ManuscriptDoc::Corkboard(board)) => board.read(cx).can_show_selected(),
                    Some(ManuscriptDoc::Outline(outline)) => outline.read(cx).can_show_selected(),
                    Some(ManuscriptDoc::Threads(_) | ManuscriptDoc::Reading(_)) | None => false,
                };
                (available, "on a placed card or outline row")
            }
            "manuscript_view::ToggleUnplaced" => (
                matches!(self.pane.target(), Some(BinderRef::Manuscript(_))) && !self.project.unplaced_documents().is_empty(),
                "at the manuscript root with unplaced documents",
            ),
            // With no document open it asks which.
            "workspace::NewFinding" => {
                (self.annotated_editor(cx).is_none() || self.has_passage(cx), "on some text in a scene")
            }
            "workspace::AddToFinding" => {
                let open = self.project.issues().into_iter().any(|f| f.issue().status.is_open());
                (open && (self.has_passage(cx) || self.prose_selection(window,cx).entry), "on some text in a scene, once an issue is open")
            }
            "workspace::Suggesting" => (
                self.suggesting_source(cx).is_some_and(|(_, e)| e.read(cx).can_suggest()),
                "in a scene or editable entry Notes",
            ),
            "scene_editor::ReplyToComment" => {
                let editor = self.annotated_editor(cx);
                (editor.is_some_and(|e| e.read(cx).comment_for_reply(cx).is_some()), "on a comment in a scene")
            }
            "picker::Annotations" => (self.has_annotations(cx), "in a scene with comments or suggestions"),
            "workspace::EditSceneSynopsis" | "workspace::EditSceneStatus" => (self.open_document_id().is_some(), "in a scene"),
            "workspace::ShowDraftMarks" => (self.annotated_editor(cx).is_some(), "in a scene"),
            "scene_editor::ResolveComment" if self.issues().is_some() => (
                self.issues().is_some_and(|view| view.read(cx).resolvable_comment().is_some()),
                "on an open comment in Issues",
            ),
            "workspace::NextTime" | "workspace::SaveSceneVersion" => (self.annotated_editor(cx).is_some(), "in a scene"),
            "workspace::JumpToReminder" | "workspace::DismissReminder" => {
                (self.reminder(cx).is_some(), "in a scene with a reminder")
            }
            "workspace::ShowCuts" => (
                self.annotated_editor(cx).is_some_and(|e| e.read(cx).annotations().iter().any(|(a, _)| a.is_cut())),
                "in a scene with cuts or alternate versions",
            ),
            "workspace::ContinueReading" | "workspace::EditNextScene" | "workspace::EditPreviousScene" => {
                (self.pane.reading.is_some(), "while editing a scene from Draft")
            }
            "workspace::ScrollToTop" | "workspace::ScrollPageUp" | "workspace::ScrollPageDown" | "workspace::ScrollToBottom" => {
                (self.can_scroll(cx), "in a document or Draft")
            }
            "workspace::NextScene" | "workspace::PreviousScene" => {
                (self.open_document_id().is_some() || self.pane.reading.is_some(), "in a scene")
            }
            "workspace::UndoBinder" => (!self.binder_undo.is_empty(), "after a binder change, split or merge"),
            "workspace::RenameItem" => (target().is_some_and(|item| self.can_be_renamed(&item)), "on a named binder item"),
            "workspace::DeleteItem" => (target().is_some_and(|item| self.can_delete(&item)), "on a deletable binder item"),
            "workspace::ChangeTemplate" => (self.template_target(cx).is_some(), "on a chapter or scene"),
            "workspace::ChangeItemId" => {
                let has_id = |item: &BinderRef| {
                    self.can_be_renamed(item)
                        && !matches!(item, BinderRef::Note(_) | BinderRef::NoteFolder(_) | BinderRef::EntityType(_))
                };
                (target().is_some_and(|item| has_id(&item)), "on an item with an ID")
            }
            "workspace::MoveItemUp" | "workspace::MoveItemDown" => {
                let moves = self.can_step_planning(name == "workspace::MoveItemUp", window, cx)
                    .unwrap_or_else(|| matches!(target(), Some(BinderRef::Document(_) | BinderRef::Section(_))));
                (moves, "on a scene or a section of the manuscript")
            }
            "workspace::MoveTo" => {
                let item = target();
                let moves = matches!(
                    item,
                    Some(BinderRef::Document(_) | BinderRef::Section(_) | BinderRef::Note(_) | BinderRef::NoteFolder(_))
                );
                (moves, "on a scene, a section or a note")
            }
            "workspace::SplitScene" => {
                let menu = self.split_menu(cx);
                (menu.enabled && menu.peer, "in a document that can have a sibling, with text before and after the cursor")
            }
            "workspace::SplitInto" => {
                (self.split_place(cx).is_some(), SPLIT_NEEDS)
            }
            "workspace::DraftChoices" => (self.annotated_editor(cx).is_some_and(|e| e.read(cx).can_draft()), "in manuscript prose"),
            "workspace::NewDraftPeer" => (
                self.draft_target(cx).is_some() && self.annotated_editor(cx).is_none_or(|e| e.read(cx).can_draft()),
                "in manuscript prose",
            ),
            "workspace::DraftScene" | "workspace::DraftChapter"
            | "workspace::DraftBook" | "workspace::DraftVolume"
            | "workspace::SplitIntoScenes" | "workspace::SplitIntoSections"
            | "workspace::DraftAct" | "workspace::DraftPart" | "workspace::DraftSection" | "workspace::RevealAfterTurn" => {
                let available = self.annotated_document(cx).is_some_and(|(id, editor)| {
                    let choices = self.draft_choices(&id, cx);
                    editor.read(cx).can_draft() && choices.new.iter().chain(&choices.split.choices())
                        .any(|(_, action)| action.name() == name)
                });
                (available, "where this action fits the current document and its collation hints")
            }
            "workspace::MergeWithNextScene" => (self.merge_pair(false, cx).is_some(), MERGE_NEEDS),
            "workspace::MergeWithPreviousFile" => (self.merge_pair(true, cx).is_some(), MERGE_NEEDS),
            "workspace::ConsolidateFolder" => (self.folder_combination(cx), "on a manuscript folder with compatible files"),
            "workspace::MoveNote" => {
                let has = self.selected_in_notes(cx).is_some() || self.target_note(cx).is_some();
                (has, "on a note or a folder of Notes")
            }
            "workspace::SetNoteTemplate" | "workspace::MoveToCodex" => (self.target_note(cx).is_some(), "on a note"),
            "workspace::MoveToGroup" | "workspace::MoveToNotes" => (self.target_entity(cx).is_some(), "on an entry"),
            "workspace::EditEntityType" => (self.target_type(cx).is_some(), "on a type or an entry"),
            "workspace::MarkConfirmed" => (self.target_is_agents(cx), "on something an agent made"),
            "workspace::MarkUpToDate" => {
                let record = self.up_to_date_target(cx);
                let stale = record.is_some_and(|record| self.project.staleness(&record).is_some());
                (stale, "on an entry, event, fact or thread that is out of date")
            }
            "workspace::AcceptSuggestion" | "workspace::RejectSuggestion" => {
                let preview = self.review_selection(window, cx).is_some_and(|r| {
                    r.summary.kind == longhand_core::review::Kind::Suggestion
                        && r.summary.outcome == longhand_core::review::Outcome::Open
                        && (name == "workspace::RejectSuggestion" || r.summary.can_accept())
                });
                let prose = self.prose_editor(cx).is_some_and(|editor| {
                    editor.read(cx).is_focused(window, cx)
                        && editor.read(cx).suggestion_for_command(cx).is_some()
                });
                (preview || prose, "with a suggestion preview open or on a suggestion in the text")
            }
            "workspace::Checkpoint" | "workspace::SaveSnapshot" | "workspace::Push" | "workspace::CheckForChanges" => {
                (self.vcs.is_some(), "in a project under version control")
            }
            "workspace::RestoreVersion" => {
                let selected = self.history_view.read(cx).selected_history();
                (selected.is_some_and(|(_, doc)| doc.is_some()), "on a version of this document selected in History")
            }
            "workspace::UndoAgentTask" => {
                let selected = self.history_view.read(cx).selected_history();
                (selected.is_some_and(|(c, _)| c.agent.is_some()), "on an agent's version selected in History")
            }
            "workspace::DismissFinding"
            | "workspace::ResolveFinding"
            | "workspace::ReopenFinding"
            | "workspace::DeleteFinding" => (self.issue_target(window, cx).is_some(), "on an issue"),
            "workspace::NextFindingPassage" | "workspace::PreviousFindingPassage" => {
                (!self.project.open_passages().is_empty(), "once an open issue is about some text")
            }
            "workspace::FinishSceneReview" => (self.review_document(cx).is_some(), "in a scene"),
            "workspace::ReopenSceneReview" => (
                self.review_document(cx).is_some_and(|scene| self.project.document_review(&scene).is_some()),
                "in a reviewed scene",
            ),
            "workspace::NextSearchResult" | "workspace::PreviousSearchResult" => {
                (self.has_search_results(cx), "after a search in Find in project")
            }
            "workspace::FocusEditor" => (self.pane.open.is_some(), "with something open"),
            "workspace::SplitPane" => (self.pane.open.is_some(), "with a document open"),
            "workspace::ClosePane" | "workspace::FocusOtherPane" => {
                (self.beside.is_some(), "with two panes side by side")
            }
            "workspace::Back" => (self.can_travel(true, cx), "once you have been somewhere else"),
            "workspace::Forward" => (self.can_travel(false, cx), "after going back"),
            "workspace::OpenToSide" => {
                (self.target(cx).is_some_and(|item| item.opens()), "on something that opens, in the binder")
            }
            _ => return None,
        };
        (!has).then_some(needs)
    }

    /// Whether a selection or word at the cursor can supply an issue passage.
    fn has_passage(&self, cx: &App) -> bool {
        self.annotated_editor(cx).is_some_and(|editor| editor.read(cx).annotation_range(cx).is_some())
    }

    /// Whether Go to annotation… has any to list.
    fn has_annotations(&self, cx: &App) -> bool {
        self.annotation_list(cx).is_some_and(|list| !list.open.is_empty() || !list.closed.is_empty())
    }

    pub(super) fn can_delete(&self, item: &BinderRef) -> bool {
        if let BinderRef::Calendar(id) = item {
            return self.project.calendar_text(id).is_some();
        }
        matches!(item, BinderRef::Issue(_) | BinderRef::Research(_) | BinderRef::ResearchFolder(_))
            || self.can_be_renamed(item)
    }

    /// Whether an item of the binder is the writer's, with a name to change
    /// and a file or a place to delete, rather than one of its fixed rows.
    pub(super) fn can_be_renamed(&self, item: &BinderRef) -> bool {
        match item {
            BinderRef::Document(_)
            | BinderRef::Section(_)
            | BinderRef::Entity(_)
            | BinderRef::Event(_)
            | BinderRef::Fact(_)
            | BinderRef::Thread(_)
            | BinderRef::Note(_)
            | BinderRef::NoteFolder(_) => true,
            BinderRef::EntityType(id) => !longhand_core::entity::builtins::is_builtin_top_level(id),
            BinderRef::Calendar(id) => {
                self.project.calendar_text(id).is_some()
                    && !self.project.calendars().get(id).is_some_and(longhand_core::story::Calendar::is_real_world)
            }
            BinderRef::Group(_)
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Issue(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import => false,
        }
    }

    /// Whether Approve agent item has something an agent made to mark.
    fn target_is_agents(&self, cx: &App) -> bool {
        use longhand_core::story::{Event, Fact, StoryRecord as _, Thread};
        let provenance = match self.target(cx) {
            Some(BinderRef::Event(id)) => self.project.record::<Event>(&id).map(|r| r.provenance()),
            Some(BinderRef::Fact(id)) => self.project.record::<Fact>(&id).map(|r| r.provenance()),
            Some(BinderRef::Thread(id)) => self.project.record::<Thread>(&id).map(|r| r.provenance()),
            _ => self.target_entity(cx).and_then(|id| self.project.entity(&id)).map(|e| e.meta().provenance),
        };
        provenance == Some(Provenance::Agent)
    }
}
