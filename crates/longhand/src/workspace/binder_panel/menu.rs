//! The binder's right-click menus. Their commands act on the binder's
//! selection, which a right-click moves to its row first.

use gpui_kit::component::menu::PopupMenu;
use gpui_kit::*;
use longhand_core::levels::Levels;

use super::super::{
    ChangeTemplate, ChangeItemId, DeleteItem, DismissFinding, EditEntityType, MarkConfirmed, MarkUpToDate, MergeWithNextScene, MoveItemDown, MoveItemUp,
    MoveNote, MoveTo, MoveToCodex, MoveToGroup, MoveToNotes, NewCalendar, NewEntity, NewEntityType, NewEvent, NewFact,
    NewFinding, NewThread, OpenCorkboard, OpenFindings, OpenKnowledge, OpenOutline, OpenProgress, OpenReading, OpenStoryView, OpenThreads, OpenTimeline,
    OpenToSide, RenameItem, ReopenFinding, ResolveFinding, ReviewMentions, SetNoteTemplate, SetSessionGoal, ToggleEmptyTypes,
};
use super::adding::{add_items, in_codex, in_manuscript, in_notes};
use crate::binder::{self, BinderRef};

/// The menu of the row with this id. `empty_types`: the Codex's empty types
/// are listed.
pub(super) fn row_menu(menu: PopupMenu, row: &SharedString, levels: &Levels, empty_types: bool, chapters: &std::collections::HashSet<longhand_core::Slug>) -> PopupMenu {
    let item = BinderRef::parse(row);
    let menu = match item.as_ref().is_some_and(BinderRef::opens) {
        true => menu.menu("Open to the side", Box::new(OpenToSide)).separator(),
        false => menu,
    };
    match item {
        Some(BinderRef::Scene(_)) => manuscript_menu(menu, levels)
            .menu("Change template…", Box::new(ChangeTemplate))
            .menu("Merge with next scene…", Box::new(MergeWithNextScene))
            .separator()
            .menu("Delete", Box::new(DeleteItem)),
        Some(BinderRef::Section(id)) => {
            let menu = manuscript_menu(menu, levels);
            let menu = if chapters.contains(&id) { menu.menu("Change template…", Box::new(ChangeTemplate)) } else { menu };
            menu.separator().menu("Delete…", Box::new(DeleteItem))
        }
        Some(BinderRef::Entity(_)) => menu
            .menu("New entry…", Box::new(NewEntity))
            .separator()
            .menu("Rename…", Box::new(RenameItem))
            .menu("Review mentions…", Box::new(ReviewMentions))
            .menu("Change ID…", Box::new(ChangeItemId))
            .menu("Mark reviewed", Box::new(MarkConfirmed))
            .menu("Move to group…", Box::new(MoveToGroup))
            .menu("Mark up to date", Box::new(MarkUpToDate))
            .menu("Edit type", Box::new(EditEntityType))
            .separator()
            .menu("Move to Notes…", Box::new(MoveToNotes))
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::ResearchFolder(_)) => menu.menu("Add research…", Box::new(super::super::research::AddResearch)),
        _ if *row == binder::RESEARCH.id() => menu.menu("Add research…", Box::new(super::super::research::AddResearch)),
        Some(BinderRef::Note(_)) => add_items(menu, &in_notes())
            .separator()
            .menu("Rename…", Box::new(RenameItem))
            .menu("Move to folder…", Box::new(MoveNote))
            .menu("Template…", Box::new(SetNoteTemplate))
            .separator()
            .menu("Move to Codex…", Box::new(MoveToCodex))
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::NoteFolder(_)) => add_items(menu, &in_notes())
            .separator()
            .menu("Rename…", Box::new(RenameItem))
            .menu("Move to folder…", Box::new(MoveNote))
            .separator()
            .menu("Delete…", Box::new(DeleteItem)),
        _ if *row == binder::NOTES.id() => add_items(menu, &in_notes()),
        Some(BinderRef::EntityType(_)) => menu
            .menu("New entry…", Box::new(NewEntity))
            .menu("New type…", Box::new(NewEntityType))
            .separator()
            .menu("Edit type", Box::new(EditEntityType))
            .menu("Change ID…", Box::new(ChangeItemId))
            .separator()
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::EntityGroup { .. }) => {
            menu.menu("New entry…", Box::new(NewEntity)).separator().menu("Edit type", Box::new(EditEntityType))
        }
        Some(BinderRef::Event(_)) => story_record_menu(menu, "New event…", Box::new(NewEvent)),
        Some(BinderRef::Fact(_)) => story_record_menu(menu, "New fact…", Box::new(NewFact)),
        Some(BinderRef::Thread(_)) => story_record_menu(menu, "New thread…", Box::new(NewThread)),
        Some(BinderRef::Calendar(_)) => menu
            .menu("New calendar…", Box::new(NewCalendar))
            .separator()
            .menu("Rename…", Box::new(RenameItem))
            .menu("Change ID…", Box::new(ChangeItemId))
            .separator()
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::Finding(_)) => menu
            .menu("Dismiss…", Box::new(DismissFinding))
            .menu("Resolve", Box::new(ResolveFinding))
            .menu("Reopen", Box::new(ReopenFinding))
            .separator()
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::Story) => menu
            .menu("Timeline", Box::new(OpenTimeline))
            .menu("Knowledge", Box::new(OpenKnowledge))
            .menu("Threads", Box::new(OpenThreads))
            .menu("Findings", Box::new(OpenFindings))
            .menu("Progress", Box::new(OpenProgress))
            .menu("Open Story Tools view…", Box::new(OpenStoryView))
            .separator()
            .menu("Set session goal…", Box::new(SetSessionGoal)),
        _ if *row == binder::EVENTS.id() => menu.menu("New event…", Box::new(NewEvent)),
        _ if *row == binder::FACTS.id() => menu.menu("New fact…", Box::new(NewFact)),
        _ if *row == binder::THREADS.id() => menu.menu("New thread…", Box::new(NewThread)),
        _ if *row == binder::FINDINGS.id() => menu
            .menu("Open findings", Box::new(OpenFindings))
            .separator()
            .menu("New finding from selection…", Box::new(NewFinding)),
        _ if *row == binder::CALENDARS.id() => menu.menu("New calendar…", Box::new(NewCalendar)),
        _ if *row == binder::CODEX.id() => add_items(menu, &in_codex())
            .separator()
            .menu_with_check("Show empty types", empty_types, Box::new(ToggleEmptyTypes)),
        _ if *row == binder::MANUSCRIPT.id() => add_items(menu, &in_manuscript(levels))
            .separator()
            .menu("Corkboard", Box::new(OpenCorkboard))
            .menu("Outline", Box::new(OpenOutline))
            .menu("Read", Box::new(OpenReading)),
        _ => add_items(menu, &in_manuscript(levels)),
    }
}

/// The start of the menu of a scene or a section.
fn manuscript_menu(menu: PopupMenu, levels: &Levels) -> PopupMenu {
    add_items(menu, &in_manuscript(levels))
        .separator()
        .menu("Rename…", Box::new(RenameItem))
        .menu("Change ID…", Box::new(ChangeItemId))
        .separator()
        .menu("Move up", Box::new(MoveItemUp))
        .menu("Move down", Box::new(MoveItemDown))
        .menu("Move to…", Box::new(MoveTo))
}

/// The binder's menu for an event, fact or thread.
fn story_record_menu(menu: PopupMenu, new: &'static str, action: Box<dyn Action>) -> PopupMenu {
    menu.menu(new, action)
        .separator()
        .menu("Rename…", Box::new(RenameItem))
        .menu("Change ID…", Box::new(ChangeItemId))
        .menu("Mark reviewed", Box::new(MarkConfirmed))
        .menu("Mark up to date", Box::new(MarkUpToDate))
        .separator()
        .menu("Delete…", Box::new(DeleteItem))
}
