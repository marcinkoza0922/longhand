//! The binder's right-click menus. Opening a menu leaves the selection,
//! preview and navigation history alone. Only its action targets the row.

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;
use longhand_core::levels::Levels;

use super::super::{
    DeleteItem, DismissFinding, EditEntityType, EditStructure, MakeFolder, ManageSchemas,
    MergeWithNextScene, MergeWithPreviousFile, MoveNote, MoveTo, MoveToCodex, MoveToGroup, MoveToNotes, NewCalendar, NewEvent, NewFinding,
    OpenCollate, OpenCorkboard, OpenIssues, OpenItem, OpenKnowledge, OpenOutline, OpenReading, OpenThreads,
    OpenTimeline, OpenToSide, RenameItem, ReopenFinding, ResolveFinding, SetHint, SetNoteTemplate, ToggleEmptyTypes,
    ToggleExcluded, TrackCodexFact, Workspace,
};
use super::adding::{Addition, in_codex, in_entity_type, in_manuscript, in_notes};
use crate::binder::{self, BinderRef};

pub(super) struct RowMenu {
    menu: PopupMenu,
    workspace: WeakEntity<Workspace>,
    row: SharedString,
}

struct RowContext {
    consolidate: Option<longhand_core::Result<()>>,
    schema: String,
    placed: bool,
    excluded: bool,
    show_in_contents: bool,
    visible_break: bool,
    codex_type_name: Option<String>,
    is_event_type: bool,
    calendar_renamable: bool,
    calendar_deletable: bool,
}

impl RowMenu {
    pub(super) fn new(menu: PopupMenu, workspace: WeakEntity<Workspace>, row: &SharedString) -> Self {
        Self { menu, workspace, row: row.clone() }
    }

    pub(super) fn additions(self, items: &[Addition]) -> PopupMenu {
        add_items(self, items).menu
    }

    pub(super) fn build(self, _levels: &Levels, empty_types: bool, split: &'static str, cx: &App) -> PopupMenu {
        let row = self.row.clone();
        let parsed = BinderRef::parse(&row);
        let ctx = self.workspace.upgrade().map(|ws| {
            let ws = ws.read(cx);
            let schema = parsed
                .as_ref()
                .and_then(|item| ws.schema_for(item))
                .map(|(_, name)| format!("Edit {} fields…", name.to_lowercase()))
                .unwrap_or_else(|| "Edit fields…".into());
            let (placed, excluded) = match &parsed {
                Some(BinderRef::Section(id)) => (
                    true,
                    ws.project.structure.section(id).is_some_and(|s| s.excluded),
                ),
                Some(BinderRef::Scene(id)) => match ws.project.structure.section_of(id) {
                    Some(sec) => (true, sec.excluded),
                    None => (false, false),
                },
                _ => (false, false),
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
                consolidate: parsed.as_ref().and_then(|item| ws.consolidation(item)),
                schema,
                placed,
                excluded,
                visible_break: matches!(&parsed, Some(BinderRef::Scene(id))
                    if ws.project.scene(id).is_some_and(|s| s.meta().visible_break)),
                show_in_contents: match &parsed {
                    Some(BinderRef::Section(id)) => ws.project.structure.section(id),
                    Some(BinderRef::Scene(id)) => ws.project.structure.section_of(id),
                    _ => None,
                }.is_none_or(|s| s.show_in_contents),
                codex_type_name,
                is_event_type,
                calendar_renamable,
                calendar_deletable,
            }
        });
        let ctx = ctx.unwrap_or_else(|| RowContext {
            consolidate: None,
            schema: "Edit fields…".into(),
            placed: false,
            excluded: false,
            show_in_contents: true,
            visible_break: false,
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
            window.defer(cx, move |window, cx| {
                let Some(ws) = workspace.upgrade() else { return };
                let focus = ws.update(cx, |ws, cx| {
                    ws.binder.read(cx).index_of(&row)?;
                    ws.context_row = Some(row);
                    Some(ws.focus.clone())
                });
                if let Some(focus) = focus {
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
    let exclude_label = if ctx.excluded { "Include in draft" } else { "Exclude from draft" };
    let contents = if ctx.show_in_contents { "Hide from contents" } else { "Show in contents" };
    let menu = match ctx.consolidate {
        Some(Ok(())) => menu.menu("Consolidate folder…", Box::new(super::combine::ConsolidateFolder)).separator(),
        Some(Err(error)) => {
            let mut menu = menu;
            menu.menu = menu.menu.item(PopupMenuItem::new(format!("Consolidate folder…  ·  {error}")).disabled(true));
            menu.separator()
        }
        None => menu,
    };
    match item {
        Some(BinderRef::Manuscript(_)) => {
            menu.menu("Open", Box::new(OpenItem))
        }
        Some(BinderRef::Research(_)) => menu
            .menu("Open", Box::new(OpenItem))
            .separator()
            .menu("Remove from project…", Box::new(DeleteItem)),
        Some(BinderRef::Scene(_)) => {
            let menu = menu.menu("Rename…", Box::new(RenameItem)).menu("Move to…", Box::new(MoveTo));
            let menu = if ctx.placed {
                let label = if ctx.visible_break { "Use edition break" } else { "Make break visible" };
                menu.menu(exclude_label, Box::new(ToggleExcluded))
                    .menu("Collation hint…", Box::new(SetHint))
                    .menu(label, Box::new(crate::workspace::ToggleVisibleBreak))
                    .menu("Opening…", Box::new(crate::workspace::SetOpening))
                    .menu(contents, Box::new(crate::workspace::ToggleContents))
                    .menu("Convert to folder", Box::new(MakeFolder))
            } else {
                menu
            };
            let menu = menu.menu("Merge with previous file…", Box::new(MergeWithPreviousFile));
            menu.menu("Merge with next file…", Box::new(MergeWithNextScene))
                .separator()
                .menu("Delete…", Box::new(DeleteItem))
        }
        Some(BinderRef::Section(_)) => add_items(menu, &in_manuscript())
            .separator()
            .menu(exclude_label, Box::new(ToggleExcluded))
            .menu("Collation hint…", Box::new(SetHint))
            .menu("Opening…", Box::new(crate::workspace::SetOpening))
            .menu(contents, Box::new(crate::workspace::ToggleContents))
            .separator()
            .menu("Rename…", Box::new(RenameItem))
            .menu("Move to…", Box::new(MoveTo))
            .separator()
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::Entity(_)) => menu
            .menu("Rename…", Box::new(RenameItem))
            .menu("Change type…", Box::new(MoveToGroup))
            .menu(ctx.schema, Box::new(EditEntityType))
            .separator()
            .menu("Move to Notes…", Box::new(MoveToNotes))
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::EntityType(ref id)) => {
            let additions = ctx.codex_type_name.as_deref().map_or_else(in_codex, in_entity_type);
            let menu = add_items(menu, &additions);
            let menu = if ctx.is_event_type { menu.menu("Open timeline", Box::new(OpenTimeline)) } else { menu };
            let menu = menu.separator().menu(ctx.schema, Box::new(EditEntityType));
            if longhand_core::entity::builtins::is_builtin_top_level(id) {
                menu
            } else {
                menu.separator().menu("Delete…", Box::new(DeleteItem))
            }
        }
        Some(BinderRef::ResearchFolder(_)) => menu
            .menu("New page…", Box::new(super::super::notes::NewPage))
            .menu("Add web page…", Box::new(super::super::notes::AddWebPage))
            .menu("New folder…", Box::new(super::super::notes::NewNoteFolder))
            .menu("Add files…", Box::new(super::super::research::AddFiles))
            .menu("Browse folder images…", Box::new(super::super::research::BrowseImages))
            .menu("Rename…", Box::new(RenameItem))
            .menu("Move to folder…", Box::new(MoveNote))
            .separator()
            .menu("Remove from project…", Box::new(DeleteItem)),
        _ if *row == binder::RESEARCH.id() => add_items(menu, &in_notes()).menu("Browse folder images…", Box::new(super::super::research::BrowseImages)),
        Some(BinderRef::Note(_)) => add_items(menu, &in_notes()).separator()
            .menu("Rename…", Box::new(RenameItem))
            .menu("Move to folder…", Box::new(MoveNote))
            .menu("Template…", Box::new(SetNoteTemplate))
            .menu("Attach file…", Box::new(super::super::notes::AttachFile))
            .menu("Show attachments", Box::new(super::super::notes::ShowAttachments))
            .separator()
            .menu("Move to Codex…", Box::new(MoveToCodex))
            .menu("Delete…", Box::new(DeleteItem)),
        Some(BinderRef::NoteFolder(_)) => add_items(menu, &in_notes())
            .menu("Browse folder images…", Box::new(super::super::research::BrowseImages))
            .separator()
            .menu("Rename…", Box::new(RenameItem))
            .menu("Move to folder…", Box::new(MoveNote))
            .separator()
            .menu("Delete…", Box::new(DeleteItem)),
        _ if *row == binder::NOTES.id() => add_items(menu, &in_notes()).menu("Browse folder images…", Box::new(super::super::research::BrowseImages)),
        Some(BinderRef::Event(_) | BinderRef::Fact(_) | BinderRef::Thread(_)) => {
            menu.menu("Rename…", Box::new(RenameItem)).separator().menu("Delete…", Box::new(DeleteItem))
        }
        Some(BinderRef::View(binder::StoryView::Timeline)) => {
            menu.menu("Open timeline", Box::new(OpenTimeline)).separator().menu("New event…", Box::new(NewEvent))
        }
        Some(BinderRef::View(binder::StoryView::Knowledge)) => menu
            .menu("Open knowledge matrix", Box::new(OpenKnowledge))
            .separator()
            .menu("Select or create fact…", Box::new(TrackCodexFact)),
        Some(BinderRef::View(binder::StoryView::Issues)) => menu
            .menu("Open issues", Box::new(OpenIssues))
            .separator()
            .menu("Report issue…", Box::new(NewFinding)),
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
        _ if *row == binder::MANUSCRIPT.id() => add_items(menu, &in_manuscript())
            .separator()
            .menu("Collate…", Box::new(OpenCollate))
            .menu("Manuscript fields…", Box::new(EditStructure))
            .separator()
            .menu("Corkboard", Box::new(OpenCorkboard))
            .menu("Outline", Box::new(OpenOutline))
            .menu("Threads", Box::new(OpenThreads))
            .menu(binder::ManuscriptView::Reading.label(), Box::new(OpenReading)),
        _ => menu,
    }
}
