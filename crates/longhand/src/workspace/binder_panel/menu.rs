//! The binder's right-click menus. Opening a menu leaves the selection,
//! preview and navigation history alone. Only its action targets the row.

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;
use longhand_core::levels::Levels;
use longhand_core::structure::SectionRole;

use super::super::{
    ChangeRole, MakeFolder, DeleteItem, DismissFinding, EditEntityType, EditSchema, EditStructure, ManageSchemas, MergeWithNextScene,
    MoveNote, MoveTo, MoveToCodex, MoveToGroup, MoveToNotes, NewCalendar, NewEvent, NewFinding, OpenCorkboard,
    OpenFindings, OpenItem, OpenKnowledge, OpenOutline, OpenReading, OpenThreads, OpenTimeline, OpenToSide,
    RenameItem, ReopenFinding, ResolveFinding, SetNoteTemplate, ToggleEmptyTypes, TrackCodexFact, Workspace,
};
use super::adding::{Addition, in_codex, in_entity_type, in_notes, in_section};
use crate::binder::{self, BinderRef};

pub(super) struct RowMenu {
    menu: PopupMenu,
    workspace: WeakEntity<Workspace>,
    row: SharedString,
}

struct RowContext {
    schema: String,
    section_level: Option<SectionRole>,
    scene_level_name: String,
    placed: bool,
    codex_type_name: Option<String>,
    is_event_type: bool,
    calendar_renamable: bool,
    calendar_deletable: bool,
}

impl RowMenu {
    pub(super) fn new(menu: PopupMenu, workspace: WeakEntity<Workspace>, row: &SharedString) -> Self {
        Self { menu, workspace, row: row.clone() }
    }

    pub(super) fn build(self, levels: &Levels, empty_types: bool, split: &'static str, cx: &App) -> PopupMenu {
        let row = self.row.clone();
        let parsed = BinderRef::parse(&row);
        let ctx = self.workspace.upgrade().map(|ws| {
            let ws = ws.read(cx);
            let schema = parsed
                .as_ref()
                .and_then(|item| ws.schema_for(item))
                .map(|(_, name)| format!("Edit {} schema…", name.to_lowercase()))
                .unwrap_or_else(|| "Edit schema…".into());
            let section_level = match &parsed {
                Some(BinderRef::Section(id)) => Some(ws.project.parent_role(Some(id))),
                _ => None,
            };
            let scene_level_name = match &parsed {
                Some(BinderRef::Scene(id)) => ws
                    .project
                    .scene_level(id)
                    .map_or_else(|| levels.lowest().lower(), |l| l.lower()),
                _ => levels.lowest().lower(),
            };
            let (codex_type_name, is_event_type) = match &parsed {
                Some(BinderRef::EntityType(id)) => {
                    (ws.project.entity_type(id).map(|t| t.name.clone()), ws.project.is_event_type(id))
                }
                _ => (None, false),
            };
            let (calendar_renamable, calendar_deletable) = match &parsed {
                Some(item @ BinderRef::Calendar(_)) => (ws.can_be_renamed(item), ws.can_delete(item)),
                _ => (false, false),
            };
            RowContext {
                schema,
                section_level,
                scene_level_name,
                placed: matches!(&parsed, Some(BinderRef::Scene(id)) if ws.project.structure.section_of(id).is_some()),
                codex_type_name,
                is_event_type,
                calendar_renamable,
                calendar_deletable,
            }
        });
        let ctx = ctx.unwrap_or_else(|| RowContext {
            schema: "Edit schema…".into(),
            section_level: None,
            scene_level_name: levels.lowest().lower(),
            placed: false,
            codex_type_name: None,
            is_event_type: false,
            calendar_renamable: false,
            calendar_deletable: false,
        });
        row_menu(self, &row, empty_types, split, ctx).menu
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

/// The lean context menu for the row with this id.
fn row_menu(
    menu: RowMenu,
    row: &SharedString,
    empty_types: bool,
    split: &'static str,
    ctx: RowContext,
) -> RowMenu {
    let item = BinderRef::parse(row);
    let menu = match item.as_ref().is_some_and(BinderRef::opens) {
        true => menu.menu(split, Box::new(OpenToSide)).separator(),
        false => menu,
    };
    match item {
        Some(BinderRef::Editorial(_) | BinderRef::Manuscript(_) | BinderRef::Research(_)) => {
            menu.menu("Open", Box::new(OpenItem))
        }
        Some(BinderRef::Scene(_)) => {
            let menu = menu.menu("Rename…", Box::new(RenameItem)).menu("Move to…", Box::new(MoveTo));
            let menu = if ctx.placed {
                menu.menu("Change role…", Box::new(ChangeRole))
                    .menu("Convert to folder", Box::new(MakeFolder))
            } else {
                menu
            };
            menu.menu(format!("Merge with next {}…", ctx.scene_level_name), Box::new(MergeWithNextScene))
                .menu(ctx.schema, Box::new(EditSchema))
                .separator()
                .menu("Delete…", Box::new(DeleteItem))
        }
        Some(BinderRef::Section(_)) => {
            let additions = ctx.section_level.map(in_section).unwrap_or_default();
            let menu = if additions.is_empty() { menu } else { add_items(menu, &additions).separator() };
            menu.menu("Rename…", Box::new(RenameItem))
                .menu("Move to…", Box::new(MoveTo))
                .menu("Change role…", Box::new(ChangeRole))
                .menu(ctx.schema, Box::new(EditSchema))
                .separator()
                .menu("Delete…", Box::new(DeleteItem))
        }
        Some(BinderRef::Entity(_)) => menu
            .menu("Rename…", Box::new(RenameItem))
            .menu("Change type…", Box::new(MoveToGroup))
            .menu(ctx.schema, Box::new(EditEntityType))
            .separator()
            .menu("Move to Notes…", Box::new(MoveToNotes))
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::EntityType(_)) => {
            let additions = ctx.codex_type_name.as_deref().map_or_else(in_codex, in_entity_type);
            let menu = add_items(menu, &additions);
            let menu = if ctx.is_event_type { menu.menu("Open timeline", Box::new(OpenTimeline)) } else { menu };
            menu.separator().menu(ctx.schema, Box::new(EditEntityType)).separator().menu("Delete…", Box::new(DeleteItem))
        }
        Some(BinderRef::ResearchFolder(_)) => menu.menu("Add research…", Box::new(super::super::research::AddResearch)),
        _ if *row == binder::RESEARCH.id() => menu.menu("Add research…", Box::new(super::super::research::AddResearch)),
        Some(BinderRef::Note(_)) => menu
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
        Some(BinderRef::Event(_) | BinderRef::Fact(_) | BinderRef::Thread(_)) => {
            menu.menu("Rename…", Box::new(RenameItem)).separator().menu("Delete…", Box::new(DeleteItem))
        }
        Some(BinderRef::View(binder::StoryView::Timeline)) => {
            menu.menu("Open timeline", Box::new(OpenTimeline)).separator().menu("New event…", Box::new(NewEvent))
        }
        Some(BinderRef::View(binder::StoryView::Knowledge)) => menu
            .menu("Open knowledge matrix", Box::new(OpenKnowledge))
            .separator()
            .menu("Select fact…", Box::new(TrackCodexFact)),
        Some(BinderRef::View(binder::StoryView::Findings)) => menu
            .menu("Open findings", Box::new(OpenFindings))
            .separator()
            .menu("New finding from selection…", Box::new(NewFinding)),
        Some(BinderRef::Calendar(_)) => match (ctx.calendar_renamable, ctx.calendar_deletable) {
            (true, true) => {
                menu.menu("Rename…", Box::new(RenameItem)).separator().menu("Delete…", Box::new(DeleteItem))
            }
            (false, true) => menu.menu("Delete…", Box::new(DeleteItem)),
            (true, false) => menu.menu("Rename…", Box::new(RenameItem)),
            (false, false) => menu.menu("Open", Box::new(OpenItem)),
        },
        Some(BinderRef::Finding(_)) => menu
            .menu("Dismiss…", Box::new(DismissFinding))
            .menu("Resolve", Box::new(ResolveFinding))
            .menu("Reopen", Box::new(ReopenFinding))
            .separator()
            .menu("Delete…", Box::new(DeleteItem)),
        _ if *row == binder::CALENDARS.id() => menu.menu("New calendar…", Box::new(NewCalendar)),
        _ if *row == binder::CODEX.id() => {
            let mut menu = add_items(menu, &in_codex()).menu("Manage schemas…", Box::new(ManageSchemas)).separator();
            menu.menu = menu.menu.menu_with_check("Show empty types", empty_types, Box::new(ToggleEmptyTypes));
            menu
        }
        _ if *row == binder::MANUSCRIPT.id() => add_items(menu, &in_section(SectionRole::Manuscript))
            .menu("Manuscript fields…", Box::new(EditStructure))
            .separator()
            .menu("Corkboard", Box::new(OpenCorkboard))
            .menu("Outline", Box::new(OpenOutline))
            .menu("Threads", Box::new(OpenThreads))
            .menu(binder::ManuscriptView::Reading.label(), Box::new(OpenReading)),
        _ => menu,
    }
}
