//! What can be added to each of the binder's sections and rows, for the
//! right-click menus and the **+** on a row that can hold something.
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
    NewCalendar, NewEntity, NewEvent, NewFact, NewScene, NewSection, NewThread, Workspace,
};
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

/// A section or leaf text file of `level`.
fn new_section(levels: &Levels, level: &Slug, name: &str) -> Addition {
    let action: Box<dyn Action> = if levels.chapter_level().id == *level && !levels.is_leaf(level) {
        Box::new(NewSection)
    } else if levels.is_leaf(level) && levels.lowest().id == *level && levels.get(level).is_some_and(|l| !l.in_book) {
        Box::new(NewScene)
    } else {
        Box::new(NewSectionOf { level: level.clone() })
    };
    (format!("New {name}").into(), action)
}

/// Only the direct top-level items under Project.
pub(super) fn in_manuscript(levels: &Levels) -> Vec<Addition> {
    levels
        .children(None)
        .into_iter()
        .map(|level| new_section(levels, &level.id, &level.lower()))
        .collect()
}

/// Only the direct child levels of `level`.
pub(super) fn in_section(levels: &Levels, level: &Slug) -> Vec<Addition> {
    levels
        .children(Some(level))
        .into_iter()
        .map(|inner| new_section(levels, &inner.id, &inner.lower()))
        .collect()
}

pub(super) fn in_codex() -> Vec<Addition> {
    vec![addition("New entry…", NewEntity)]
}

/// Creating an entry of a specific Codex type or subtype.
pub(super) fn in_entity_type(name: &str) -> Vec<Addition> {
    vec![(format!("New {}…", name.to_lowercase()).into(), Box::new(NewEntity))]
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
fn in_row(
    row: &SharedString,
    levels: &Levels,
    sections: &HashMap<SharedString, Slug>,
    entity_types: &HashMap<SharedString, String>,
) -> Vec<Addition> {
    if let Some(level) = sections.get(row) {
        return in_section(levels, level);
    }
    if let Some(name) = entity_types.get(row) {
        return in_entity_type(name);
    }
    if *row == binder::RESEARCH.id() || matches!(BinderRef::parse(row), Some(BinderRef::ResearchFolder(_))) {
        return vec![addition("Add research…", super::super::research::AddResearch)];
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
        Some(BinderRef::EntityType(_)) => vec![addition("New entry…", NewEntity)],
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
    /// Each Codex type/subtype's singular name, by its row's id.
    entity_types: HashMap<SharedString, String>,
}

impl Adding {
    /// The **+** of row `ix`, if it can hold something. It shows with the
    /// pointer on the row, and on the selected row.
    pub(super) fn button(&self, ix: usize, row: &SharedString, selected: bool) -> Option<AnyElement> {
        let additions = in_row(row, &self.levels, &self.sections, &self.entity_types);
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
        let entity_types = self.project.entity_types().map(|(id, ty)| {
            (BinderRef::EntityType(id.clone()).id(), ty.name.clone())
        });
        Adding {
            binder: self.binder.clone(),
            focus: self.focus.clone(),
            levels: self.project.levels().clone(),
            sections: sections.map(|s| (BinderRef::Section(s.id.clone()).id(), s.level.clone())).collect(),
            entity_types: entity_types.collect(),
        }
    }
}
