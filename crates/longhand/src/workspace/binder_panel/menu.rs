//! The binder's right-click menus. Opening a menu leaves the selection,
//! preview and navigation history alone. Only its action targets the row.

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;
use longhand_core::levels::Levels;

use super::super::{
    ChangeTemplate, ChangeItemId, DeleteItem, DismissFinding, EditEntityType, MarkConfirmed, MarkUpToDate, MergeWithNextScene, MoveItemDown, MoveItemUp,
    MoveNote, MoveTo, MoveToCodex, MoveToGroup, MoveToNotes, NewCalendar, NewEntity, NewEntityType, NewEvent, NewFact,
    NewFinding, NewThread, OpenCorkboard, OpenFindings, OpenKnowledge, OpenOutline, OpenProgress, OpenReading, OpenStoryView, OpenThreads, OpenTimeline,
    OpenItem, OpenToSide, RenameItem, ReopenFinding, ResolveFinding, ReviewMentions, SetNoteTemplate, SetSessionGoal, ToggleEmptyTypes, Workspace,
};
use super::super::{EditSchema, EditStructure, ManageSchemas};
use super::adding::{Addition, in_codex, in_manuscript, in_notes};
use crate::binder::{self, BinderRef};

pub(super) struct RowMenu {
    menu: PopupMenu,
    workspace: WeakEntity<Workspace>,
    row: SharedString,
}

impl RowMenu {
    pub(super) fn new(menu: PopupMenu, workspace: WeakEntity<Workspace>, row: &SharedString) -> Self {
        Self { menu, workspace, row: row.clone() }
    }

    pub(super) fn build(
        self,
        levels: &Levels,
        empty_types: bool,
        chapters: &std::collections::HashSet<longhand_core::Slug>,
        split: &'static str,
        cx: &App,
    ) -> PopupMenu {
        let row = self.row.clone();
        let schema = self
            .workspace
            .upgrade()
            .and_then(|ws| ws.read(cx).schema_for(&BinderRef::parse(&row)?))
            .map(|(_, name)| format!("Edit {} schema…", name.to_lowercase()))
            .unwrap_or_else(|| "Edit schema…".into());
        row_menu(self, &row, levels, empty_types, chapters, split, schema).menu
    }

    fn menu(mut self, label: impl Into<SharedString>, action: Box<dyn Action>) -> Self {
        let workspace = self.workspace.clone();
        let row = self.row.clone();
        let item = PopupMenuItem::new(label).action(action.boxed_clone()).on_click(move |_, window, cx| {
            let (workspace, row, action) = (workspace.clone(), row.clone(), action.boxed_clone());
            // Let the menu restore focus before opening a picker or another pane.
            window.defer(cx, move |window, cx| {
                let Some(ws) = workspace.upgrade() else { return };
                let focus = ws.update(cx, |ws, cx| {
                    // A project refresh could have removed the row while the menu was open.
                    ws.binder.read(cx).index_of(&row)?;
                    ws.context_row = Some(row);
                    Some(ws.focus.clone())
                });
                if let Some(focus) = focus {
                    // Dispatch on the handle synchronously so the override is scoped to this action.
                    focus.dispatch_action(action.as_ref(), window, cx);
                    ws.update(cx, |ws, _| ws.context_row = None);
                }
            });
        });
        self.menu = self.menu.item(item);
        self
    }

    fn separator(mut self) -> Self {
        self.menu = self.menu.separator();
        self
    }
}

fn add_items(menu: RowMenu, items: &[Addition]) -> RowMenu {
    items.iter().fold(menu, |menu, (label, action)| menu.menu(label.clone(), action.boxed_clone()))
}

/// The menu of the row with this id. `empty_types`: the Codex's empty types
/// are listed.
fn row_menu(
    menu: RowMenu,
    row: &SharedString,
    levels: &Levels,
    empty_types: bool,
    chapters: &std::collections::HashSet<longhand_core::Slug>,
    split: &'static str,
    schema: String,
) -> RowMenu {
    let item = BinderRef::parse(row);
    let menu = match item.as_ref().is_some_and(BinderRef::opens) {
        true => menu.menu(split, Box::new(OpenToSide)).separator(),
        false => menu,
    };
    match item {
        Some(BinderRef::Editorial(_) | BinderRef::Manuscript(_) | BinderRef::Research(_)) =>
            menu.menu("Open", Box::new(OpenItem)),
        Some(BinderRef::Scene(_)) => manuscript_menu(menu, levels)
            .menu(schema, Box::new(EditSchema))
            .menu("Change template…", Box::new(ChangeTemplate))
            .menu("Merge with next scene…", Box::new(MergeWithNextScene))
            .separator()
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::Section(id)) => {
            let menu = manuscript_menu(menu, levels).menu(schema, Box::new(EditSchema));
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
            .menu(schema, Box::new(EditEntityType))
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
            .menu(schema, Box::new(EditEntityType))
            .menu("Change ID…", Box::new(ChangeItemId))
            .separator()
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::EntityGroup { .. }) => {
            menu.menu("New entry…", Box::new(NewEntity)).separator().menu(schema, Box::new(EditEntityType))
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
        _ if *row == binder::CODEX.id() => {
            let mut menu = add_items(menu, &in_codex()).menu("Manage schemas…", Box::new(ManageSchemas)).separator();
            menu.menu = menu.menu.menu_with_check("Show empty types", empty_types, Box::new(ToggleEmptyTypes));
            menu
        }
        _ if *row == binder::MANUSCRIPT.id() => add_items(menu, &in_manuscript(levels))
            .menu("Edit structure…", Box::new(EditStructure))
            .separator()
            .menu("Corkboard", Box::new(OpenCorkboard))
            .menu("Outline", Box::new(OpenOutline))
            .menu("Read", Box::new(OpenReading)),
        _ if *row == binder::UNPLACED.id() => add_items(menu, &in_manuscript(levels)),
        _ => menu,
    }
}

/// The start of the menu of a scene or a section.
fn manuscript_menu(menu: RowMenu, levels: &Levels) -> RowMenu {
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
fn story_record_menu(menu: RowMenu, new: &'static str, action: Box<dyn Action>) -> RowMenu {
    menu.menu(new, action)
        .separator()
        .menu("Rename…", Box::new(RenameItem))
        .menu("Change ID…", Box::new(ChangeItemId))
        .menu("Mark reviewed", Box::new(MarkConfirmed))
        .menu("Mark up to date", Box::new(MarkUpToDate))
        .separator()
        .menu("Delete…", Box::new(DeleteItem))
}
