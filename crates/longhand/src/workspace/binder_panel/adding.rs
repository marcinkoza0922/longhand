//! What can be added to each of the binder's sections and rows, for the
//! right-click menus and the **+** on a row that can hold something.
//!
//! Every manuscript folder offers **New document…** and **New folder…**.
//! The "New…" commands act on the binder's selection, so a row's **+**
//! selects its row first. It runs the command where there is only one, and
//! opens a short menu where there is a choice.

use std::collections::{HashMap, HashSet};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::tree::TreeState;
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::notes::{NewNoteFolder, NewNoteFromTemplate, NewPage};
use super::super::{NewCalendar, NewDocument, NewEntity, NewManuscriptFolder, Workspace};
use crate::binder::{self, BinderRef};

/// A row's hover group: its **+** shows with the pointer anywhere on it.
pub(super) const ROW: &str = "binder-row";

/// Something to add: its label in a menu, and the command that makes it.
pub(super) type Addition = (SharedString, Box<dyn Action>);

/// A group of the binder, and what its **+** offers.
type GroupAdditions = (BinderRef, fn() -> Vec<Addition>);

fn addition(label: &'static str, action: impl Action) -> Addition {
    (label.into(), Box::new(action))
}

/// Every manuscript folder and root offers plain documents and folders.
pub(super) fn in_manuscript() -> Vec<Addition> {
    vec![addition("New document…", NewDocument), addition("New folder…", NewManuscriptFolder)]
}

pub(super) fn in_codex() -> Vec<Addition> {
    vec![addition("New entry…", NewEntity)]
}

/// Creating an entry of a specific Codex type or subtype.
pub(super) fn in_entity_type(name: &str) -> Vec<Addition> {
    vec![(format!("New {}…", name.to_lowercase()).into(), Box::new(NewEntity))]
}

pub(super) fn in_notes() -> Vec<Addition> {
    vec![
        addition("New page…", NewPage),
        addition("Add web page…", super::super::notes::AddWebPage),
        addition("Add files…", super::super::research::AddFiles),
        addition("New note from template…", NewNoteFromTemplate),
        addition("New folder…", NewNoteFolder),
    ]
}

/// What a row's **+** offers: nothing for a row that holds nothing.
fn in_row(
    row: &SharedString,
    folders: &HashSet<SharedString>,
    entity_types: &HashMap<SharedString, String>,
) -> Vec<Addition> {
    if folders.contains(row) || *row == binder::MANUSCRIPT.id() {
        return in_manuscript();
    }
    if let Some(name) = entity_types.get(row) {
        return in_entity_type(name);
    }
    if *row == binder::RESEARCH.id() || matches!(BinderRef::parse(row), Some(BinderRef::ResearchFolder(_))) {
        return in_notes();
    }
    let groups: [GroupAdditions; 3] = [
        (binder::CODEX, in_codex),
        (binder::CALENDARS, || vec![addition("New calendar…", NewCalendar)]),
        (binder::NOTES, in_notes),
    ];
    if let Some((_, additions)) = groups.into_iter().find(|(group, _)| group.id() == *row) {
        return additions();
    }
    match BinderRef::parse(row) {
        Some(BinderRef::EntityType(_)) => vec![addition("New entry…", NewEntity)],
        Some(BinderRef::NoteFolder(_)) => in_notes(),
        _ => Vec::new(),
    }
}

/// What the rows' **+** need to know of the project, taken once for all rows.
pub(super) struct Adding {
    binder: Entity<TreeState>,
    /// Where the commands run.
    focus: FocusHandle,
    /// Manuscript folder row IDs.
    folders: HashSet<SharedString>,
    /// Each Codex type/subtype's singular name, by its row's id.
    entity_types: HashMap<SharedString, String>,
}

impl Adding {
    /// The **+** of row `ix`, if it can hold something. It shows with the
    /// pointer on the row, and on the selected row.
    pub(super) fn button(
        &self,
        ix: usize,
        row: &SharedString,
        selected: bool,
        workspace: WeakEntity<Workspace>,
    ) -> Option<AnyElement> {
        let additions = in_row(row, &self.folders, &self.entity_types);
        let (label, action) = additions.first()?;
        let only = (additions.len() == 1).then(|| (label.clone(), action.boxed_clone()));
        let name = format!("binder-add-{row}");
        let button = Button::new(SharedString::from(name.clone())).ghost().xsmall().icon(IconName::Plus);
        let focus = self.focus.clone();
        let button = button.accessibility_label(if only.is_some() { label.clone() } else { "New…".into() });
        let button = if additions.len() == 1 {
            let action = action.boxed_clone();
            button.on_click(move |_, window, cx| focus.dispatch_action(action.as_ref(), window, cx)).into_any_element()
        } else {
            let target = row.clone();
            let menu = move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                super::RowMenu::new(menu.action_context(focus.clone()), workspace.clone(), &target)
                    .additions(&additions)
            };
            button.dropdown_menu(menu).into_any_element()
        };
        let binder = self.binder.clone();
        let add = div()
            .id(SharedString::from(name.clone()))
            .tooltip(move |window, cx| {
                let text = only.as_ref().map(|(label, action)| crate::keys::tooltip(label, action.as_ref(), cx));
                Tooltip::new(text.unwrap_or_else(|| "New…".into())).build(window, cx)
            })
            .debug_selector(move || name)
            .when(!selected, |this| this.invisible().group_hover(ROW, |style| style.visible()))
            .capture_any_mouse_down(move |event, _, cx| {
                if event.button == MouseButton::Left {
                    binder.update(cx, |tree, cx| tree.set_selected_index(Some(ix), cx));
                }
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(button);
        Some(add.into_any_element())
    }
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = workspace, no_register, no_json)]
struct AddInManuscript { folder: bool }

impl Workspace {
    pub(in crate::workspace) fn root_creation(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|ws, action: &AddInManuscript, window, cx| {
            use crate::workspace::items::NewItem;
            let item = if action.folder {
                NewItem::Folder(longhand_core::structure::SectionRole::Plain)
            } else {
                NewItem::Document
            };
            let near = ws.target_section(cx);
            ws.prompt_item(item, near.as_ref(), None, window, cx);
        }))
    }

    /// The permanent **+** beside Filter starts in the current manuscript folder.
    pub(super) fn add_top_level_button(&self) -> impl IntoElement {
        let focus = self.focus.clone();
        let label = "Add a document or folder";
        div().debug_selector(|| "binder-add-top-level".into()).flex_none().child(
            Button::new("binder-add-top-level")
                .icon(IconName::Plus)
                .small()
                .ghost()
                .accessibility_label(label)
                .tooltip(label)
                .dropdown_menu(move |menu: PopupMenu, _, _| {
                    menu.action_context(focus.clone())
                        .menu("New document…", Box::new(AddInManuscript { folder: false }))
                        .menu("New folder…", Box::new(AddInManuscript { folder: true }))
                }),
        )
    }

    pub(super) fn adding(&self) -> Adding {
        let levels = self.project.levels();
        let folders = self
            .project
            .structure
            .sections
            .iter()
            .filter(|s| !s.is_file(levels))
            .map(|s| BinderRef::Section(s.id.clone()).id())
            .collect();
        let entity_types = self
            .project
            .entity_types()
            .map(|(id, ty)| (BinderRef::EntityType(id.clone()).id(), ty.name.clone()))
            .collect();
        Adding { binder: self.binder.clone(), focus: self.focus.clone(), folders, entity_types }
    }
}
