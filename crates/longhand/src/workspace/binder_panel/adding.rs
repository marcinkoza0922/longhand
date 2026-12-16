//! What can be added to each of the binder's sections and rows, for the
//! right-click menus, the **+** at the right of a row that can hold
//! something, and the **+** in the header, which offers everything.
//!
//! The "New…" commands act on the binder's selection, so a row's **+**
//! selects its row first. It runs the command where there is only one, and
//! opens a short menu where there is a choice.

use std::collections::HashMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::tree::TreeState;
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::levels::Levels;

use super::super::notes::{NewNote, NewNoteFolder, NewNoteFromTemplate};
use super::super::sections::NewSectionOf;
use super::super::{
    NewCalendar, NewEntity, NewEntityType, NewEvent, NewFact, NewScene, NewSection, NewThread, Workspace,
};
use crate::binder::{self, BinderRef};

/// A row's hover group: its **+** shows with the pointer anywhere on it.
pub(super) const ROW: &str = "binder-row";

/// Something to add: its label in a menu, and the command that makes it.
type Addition = (SharedString, Box<dyn Action>);

/// A group of the binder, and what its **+** offers.
type GroupAdditions = (BinderRef, fn() -> Vec<Addition>);

fn addition(label: &'static str, action: impl Action) -> Addition {
    (label.into(), Box::new(action))
}

/// A section of a level.
fn new_section(levels: &Levels, level: &Slug, name: &str) -> Addition {
    // The lowest has a command of its own, whose key the menu shows.
    let action: Box<dyn Action> =
        if levels.is_lowest(level) { Box::new(NewSection) } else { Box::new(NewSectionOf { level: level.clone() }) };
    (format!("New {name}").into(), action)
}

/// A section of each level, from the top one down, and a scene.
pub(super) fn in_manuscript(levels: &Levels) -> Vec<Addition> {
    let sections = levels.iter().map(|level| new_section(levels, &level.id, &level.lower()));
    sections.chain([addition("New scene", NewScene)]).collect()
}

/// What goes straight into a section of `level`.
fn in_section(levels: &Levels, level: &Slug) -> Vec<Addition> {
    if levels.is_lowest(level) {
        return vec![addition("New scene", NewScene)];
    }
    let inside = levels.iter().filter(|inner| levels.allows(Some(level), &inner.id));
    inside.map(|inner| new_section(levels, &inner.id, &inner.lower())).collect()
}

pub(super) fn in_codex() -> Vec<Addition> {
    vec![
        addition("New entity…", NewEntity),
        addition("New entity type…", NewEntityType),
        addition("New calendar…", NewCalendar),
    ]
}

fn in_story() -> Vec<Addition> {
    vec![addition("New event…", NewEvent), addition("New fact…", NewFact), addition("New thread…", NewThread)]
}

pub(super) fn in_notes() -> Vec<Addition> {
    vec![
        addition("New note…", NewNote),
        addition("New note from template…", NewNoteFromTemplate),
        addition("New folder…", NewNoteFolder),
    ]
}

/// What a row's **+** offers: nothing for a row that holds nothing.
fn in_row(row: &SharedString, levels: &Levels, sections: &HashMap<SharedString, Slug>) -> Vec<Addition> {
    if let Some(level) = sections.get(row) {
        return in_section(levels, level);
    }
    let groups: [GroupAdditions; 7] = [
        (binder::CODEX, in_codex),
        (binder::CALENDARS, || vec![addition("New calendar…", NewCalendar)]),
        (BinderRef::Story, in_story),
        (binder::EVENTS, || vec![addition("New event…", NewEvent)]),
        (binder::FACTS, || vec![addition("New fact…", NewFact)]),
        (binder::THREADS, || vec![addition("New thread…", NewThread)]),
        (binder::NOTES, in_notes),
    ];
    if *row == binder::MANUSCRIPT.id() {
        return in_manuscript(levels);
    }
    if let Some((_, additions)) = groups.into_iter().find(|(group, _)| group.id() == *row) {
        return additions();
    }
    match BinderRef::parse(row) {
        Some(BinderRef::EntityType(_) | BinderRef::EntityGroup { .. }) => vec![addition("New entity…", NewEntity)],
        Some(BinderRef::NoteFolder(_)) => in_notes(),
        _ => Vec::new(),
    }
}

/// Put `additions` in a menu.
pub(super) fn add_items(menu: PopupMenu, additions: &[Addition]) -> PopupMenu {
    additions.iter().fold(menu, |menu, (label, action)| menu.menu(label.clone(), action.boxed_clone()))
}

/// What the rows' **+** need to know of the project, taken once for all rows.
pub(super) struct Adding {
    binder: Entity<TreeState>,
    /// Where the commands run.
    focus: FocusHandle,
    levels: Levels,
    /// Each section's level, by its row's id.
    sections: HashMap<SharedString, Slug>,
}

impl Adding {
    /// The **+** of row `ix`, if it can hold something. It shows with the
    /// pointer on the row, and on the selected row.
    pub(super) fn button(&self, ix: usize, row: &SharedString, selected: bool) -> Option<AnyElement> {
        let additions = in_row(row, &self.levels, &self.sections);
        let (label, action) = additions.first()?;
        let only = (additions.len() == 1).then(|| (label.clone(), action.boxed_clone()));
        let name = format!("binder-add-{row}");
        let button = Button::new(SharedString::from(name.clone())).ghost().xsmall().icon(IconName::Plus);
        let focus = self.focus.clone();
        // Its tooltip is below, where a screen reader doesn't find it.
        let button = button.accessibility_label(if only.is_some() { label.clone() } else { "New…".into() });
        let button = if additions.len() == 1 {
            let action = action.boxed_clone();
            button.on_click(move |_, window, cx| focus.dispatch_action(action.as_ref(), window, cx)).into_any_element()
        } else {
            let menu = move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                add_items(menu.action_context(focus.clone()), &additions)
            };
            button.dropdown_menu(menu).into_any_element()
        };
        let binder = self.binder.clone();
        let add = div()
            .id(SharedString::from(name.clone()))
            // Looked up when it shows: the rows are drawn on every key typed.
            .tooltip(move |window, cx| {
                let text = only.as_ref().map(|(label, action)| crate::keys::tooltip(label, action.as_ref(), cx));
                Tooltip::new(text.unwrap_or_else(|| "New…".into())).build(window, cx)
            })
            .debug_selector(move || name)
            .when(!selected, |this| this.invisible().group_hover(ROW, |style| style.visible()))
            // The command acts on the selection, so the row is selected; on
            // the way down, since a button with a menu keeps the press.
            .capture_any_mouse_down(move |event, _, cx| {
                if event.button == MouseButton::Left {
                    binder.update(cx, |tree, cx| tree.set_selected_index(Some(ix), cx));
                }
            })
            // The row itself isn't clicked, which would fold it, or dragged.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(button);
        Some(add.into_any_element())
    }
}

impl Workspace {
    pub(super) fn adding(&self) -> Adding {
        let sections = self.project.structure.sections.iter();
        Adding {
            binder: self.binder.clone(),
            focus: self.focus.clone(),
            levels: self.project.levels().clone(),
            sections: sections.map(|s| (BinderRef::Section(s.id.clone()).id(), s.level.clone())).collect(),
        }
    }

    /// The header's **+**, always there: everything that can be added, by
    /// the selection as the menu bar's commands do.
    pub(super) fn render_add_to_binder(&self) -> impl IntoElement {
        let (focus, levels) = (self.focus.clone(), self.project.levels().clone());
        div().debug_selector(|| "binder-add".into()).flex_none().child(
            Button::new("binder-add").ghost().xsmall().icon(IconName::Plus).tooltip("New…").dropdown_menu(
                move |menu, _, _| {
                    let menu = add_items(menu.action_context(focus.clone()), &in_manuscript(&levels));
                    [in_codex(), in_story(), in_notes()]
                        .iter()
                        .fold(menu, |menu, additions| add_items(menu.separator(), additions))
                },
            ),
        )
    }
}
