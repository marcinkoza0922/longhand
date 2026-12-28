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

impl Workspace {
    /// The palette. With nothing typed: the commands used last, a few that
    /// fit where the keyboard was, then all of them. Commands that can't
    /// run there are dimmed and come last.
    pub(super) fn on_commands(&mut self, _: &picker::Commands, window: &mut Window, cx: &mut Context<Self>) {
        // Key hints as they apply where the writer was, not in the palette.
        let focus = window.focused(cx).unwrap_or_else(|| self.focus.clone());
        // What Review has selected may be older than the project.
        self.sync_bottom_panel(cx);
        let selection = self.prose_selection(window, cx);
        let web = self.prose_editor(cx).and_then(|e| e.read(cx).web_target(None, cx));
        let source = self.bookmark_origin(cx);
        let excerpt = self.excerpt_target(cx);
        let mut listed: Vec<(Command, Option<&'static str>)> = (commands::all(cx).into_iter())
            .map(|mut command| {
                if command.name == "workspace::NewScene" && self.creates_scene_immediately(cx) {
                    command.title = "New scene".into();
                }
                let lacks = selection.lacks(command.name).or_else(|| self.command_lacks(&command, &focus, window, cx));
                (command, lacks)
            })
            .filter(|(command, lacks)| {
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
                    let message = if *lacks == longhand_core::note::web::COPY_OBSERVATIONS {
                        lacks.to_string()
                    } else {
                        format!("“{}” works {lacks}.", command.title.trim_end_matches('…'))
                    };
                    this.update(cx, |ws, cx| ws.report(message.into(), cx)).ok(); // gone with its window
                    return;
                }
                this.update(cx, |ws, cx| ws.remember_command(command.name, cx)).ok(); // gone with its window
                if command.name == "workspace::AddExcerpt" {
                    if let Some(origin) = &source {
                        origin.capture(window, cx);
                    }
                    return;
                }
                if command.name == "workspace::DeleteExcerpt" {
                    if let Some(id) = excerpt {
                        this.update(cx, |ws, cx| ws.request_excerpt_delete(id, window, cx)).ok(); // Window closed.
                    }
                    return;
                }
                if command.name == "workspace::ShowExcerpts" {
                    if let Some(origin) = &source {
                        origin.show_excerpts(window, cx);
                    }
                    return;
                }
                if command.name == "workspace::EditBookmarkSource" {
                    if let Some(origin) = &source {
                        origin.edit(window, cx);
                    }
                    return;
                }
                if matches!(command.name, "workspace::OpenBookmarkSource" | "workspace::CopyBookmarkSource") {
                    if let Some(origin) = &source {
                        origin.run_source(command.name == "workspace::OpenBookmarkSource", window, cx);
                    }
                    return;
                }
                if matches!(command.name, "scene_editor::CopyWebAddress" | "scene_editor::OpenInBrowser" | "scene_editor::EditWebAddress") {
                    if let Some(target) = &web && let Some(editor) = this.upgrade().and_then(|ws| ws.read(cx).prose_editor(cx)) {
                        editor.update(cx, |e, cx| {
                            if command.name == "scene_editor::OpenInBrowser" {
                                e.review_web(target, window, cx);
                            } else if command.name == "scene_editor::EditWebAddress" {
                                e.edit_web(target, window, cx);
                            } else {
                                e.copy_web(target, cx);
                            }
                        });
                    }
                    return;
                }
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

    /// The parts of the palette with nothing typed. Recent and Suggested
    /// have only what can run here.
    fn palette_sections(&self, listed: &[(Command, Option<&'static str>)], stack: &[KeyContext]) -> Vec<Section> {
        let runs = |name: &str| listed.iter().position(|(command, lacks)| command.name == name && lacks.is_none());
        let recent: Vec<usize> = self.recent_commands.iter().filter_map(|name| runs(name)).take(RECENT).collect();
        let suggested = commands::suggested(stack).iter().filter_map(|name| runs(name));
        let suggested: Vec<usize> = suggested.filter(|ix| !recent.contains(ix)).collect();
        let mut all: Vec<(bool, &SharedString, usize)> =
            (listed.iter().enumerate()).map(|(ix, (command, lacks))| (lacks.is_some(), &command.title, ix)).collect();
        all.sort();
        let all = all.into_iter().map(|(_, _, ix)| ix).collect();
        [("Recent", recent), ("Suggested", suggested), ("All commands", all)]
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
            "workspace::ShowExcerpts" => (self.has_excerpts(cx), "on a bookmark with saved excerpts"),
            "workspace::DeleteExcerpt" => (self.excerpt_target(cx).is_some(), "with an excerpt open in the inspector"),
            "workspace::AddExcerpt" | "workspace::EditBookmarkSource" | "workspace::OpenBookmarkSource" | "workspace::CopyBookmarkSource" => (self.has_source(cx), "on an editable bookmark in Notes or Research"),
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
                matches!(self.pane.target(), Some(BinderRef::Manuscript(_))) && !self.project.unplaced_scenes().is_empty(),
                "at the manuscript root with unplaced documents",
            ),
            // With no scene open it asks which.
            "workspace::NewFinding" => {
                (self.annotated_editor(cx).is_none() || self.has_passage(cx), "on some text in a scene")
            }
            "workspace::AddToFinding" => {
                let open = self.project.findings().into_iter().any(|f| f.finding().status.is_open());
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
            "workspace::NextTime" | "workspace::SaveSceneVersion" => (self.annotated_editor(cx).is_some(), "in a scene"),
            "workspace::JumpToReminder" | "workspace::DismissReminder" => {
                (self.reminder(cx).is_some(), "in a scene with a reminder")
            }
            "workspace::ShowCuts" => (
                self.annotated_editor(cx).is_some_and(|e| e.read(cx).annotations().iter().any(|(a, _)| a.is_cut())),
                "in a scene with cuts or alternate versions",
            ),
            "workspace::ContinueReading" | "workspace::EditNextScene" | "workspace::EditPreviousScene" => {
                (self.pane.reading.is_some(), "while editing a scene from Continuous draft")
            }
            "workspace::ScrollToTop" | "workspace::ScrollPageUp" | "workspace::ScrollPageDown" | "workspace::ScrollToBottom" => {
                (self.can_scroll(cx), "in a document or Continuous draft")
            }
            "workspace::NextScene" | "workspace::PreviousScene" => {
                (self.open_scene_id().is_some() || self.pane.reading.is_some(), "in a scene")
            }
            "workspace::UndoBinder" => (!self.binder_undo.is_empty(), "after moving or deleting a binder item"),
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
                    .unwrap_or_else(|| matches!(target(), Some(BinderRef::Scene(_) | BinderRef::Section(_))));
                (moves, "on a scene or a section of the manuscript")
            }
            "workspace::MoveTo" => {
                let item = target();
                let moves = matches!(
                    item,
                    Some(BinderRef::Scene(_) | BinderRef::Section(_) | BinderRef::Note(_) | BinderRef::NoteFolder(_))
                );
                (moves, "on a scene, a section or a note")
            }
            "workspace::SplitScene" => (self.split_place(cx).is_some(), SPLIT_NEEDS),
            "workspace::MergeWithNextScene" => (self.merge_pair(false, cx).is_some(), MERGE_NEEDS),
            "workspace::MergeWithPreviousFile" => (self.merge_pair(true, cx).is_some(), MERGE_NEEDS),
            "workspace::ConsolidateFolder" => {
                if let Some(item @ (BinderRef::NoteFolder(_) | BinderRef::ResearchFolder(_))) = target() {
                    let result = self.consolidation(&item, cx);
                    let reason = if matches!(result, Some(Err(_))) {
                        longhand_core::note::web::COPY_OBSERVATIONS
                    } else {
                        "on a folder containing only notes"
                    };
                    (matches!(result, Some(Ok(()))), reason)
                } else {
                    (self.folder_combination(cx), "on a manuscript folder with compatible files")
                }
            }
            "workspace::MoveNote" => {
                let has = self.selected_in_notes(cx).is_some() || self.target_note(cx).is_some();
                (has, "on a note or a folder of Notes")
            }
            "workspace::SetNoteTemplate" | "workspace::MoveToCodex" => {
                match self.target_note(cx) {
                    Some(path) if self.blocks_flatten(&path, cx) => (false, longhand_core::note::web::COPY_OBSERVATIONS),
                    path => (path.is_some(), "on a note"),
                }
            }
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
                        && editor.read(cx).suggestion_or_mark(cx).is_some()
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
            | "workspace::DeleteFinding" => (self.finding_target(window, cx).is_some(), "on an issue"),
            "workspace::NextFindingPassage" | "workspace::PreviousFindingPassage" => {
                (!self.project.open_passages().is_empty(), "once an open issue is about some text")
            }
            "workspace::FinishSceneReview" => (self.review_scene(cx).is_some(), "in a scene"),
            "workspace::ReopenSceneReview" => (
                self.review_scene(cx).is_some_and(|scene| self.project.scene_review(&scene).is_some()),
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

    /// Whether a finding has a passage (a selection or word at the cursor).
    fn has_passage(&self, cx: &App) -> bool {
        self.annotated_editor(cx).is_some_and(|editor| editor.read(cx).annotation_range(cx).is_some())
    }

    /// Whether Go to annotation… has any to list.
    fn has_annotations(&self, cx: &App) -> bool {
        self.annotation_list(cx).is_some_and(|list| {
            let marks = self.marks.revisions() && !list.revisions.is_empty();
            marks || !list.open.is_empty() || !list.closed.is_empty()
        })
    }

    pub(super) fn can_delete(&self, item: &BinderRef) -> bool {
        if let BinderRef::Calendar(id) = item {
            return self.project.calendar_text(id).is_some();
        }
        matches!(item, BinderRef::Finding(_) | BinderRef::Research(_) | BinderRef::ResearchFolder(_))
            || self.can_be_renamed(item)
    }

    /// Whether an item of the binder is the writer's, with a name to change
    /// and a file or a place to delete, rather than one of its fixed rows.
    pub(super) fn can_be_renamed(&self, item: &BinderRef) -> bool {
        match item {
            BinderRef::Scene(_)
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
            | BinderRef::Finding(_)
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
