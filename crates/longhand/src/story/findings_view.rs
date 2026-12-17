//! The Findings view (`docs/design/ui/views/findings.md`): the problems
//! agents and the writer found in the story, open ones first, then the
//! dismissed and the resolved under headings that collapse. The selected
//! one shows in the inspector, with its passages and what to do about it.
//!
//! [`model`] makes the rows and filters them; this module holds the view's
//! state and selection, [`toolbar`] draws the filters and [`render`] the
//! list. Dismissing, resolving and deleting are the workspace's commands
//! (`workspace/findings.rs`), which act on the selected finding.

mod model;
mod render;
#[cfg(test)]
mod tests;
mod toolbar;

use std::collections::BTreeSet;

use gpui_kit::*;
use longhand_core::finding::{FindingKind, FindingStatus};
use longhand_core::{Project, Slug};

use self::model::{Filter, Item, Row, StatusFilter};
use super::StoryEvent;
use crate::view_switcher::StorySwitcher;
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

pub const CONTEXT: &str = "FindingsView";

/// How many rows Page Up and Page Down move by.
const PAGE: isize = 8;

actions!(
    findings_view,
    [
        SelectNext,
        SelectPrevious,
        SelectFirst,
        SelectLast,
        SelectPageDown,
        SelectPageUp,
        /// Open the selected finding's first passage, or show or hide what is under the selected heading.
        OpenSelected,
        /// Switch between open, dismissed, resolved and all findings.
        CycleStatus,
        /// Show findings of one kind.
        FilterKind,
        FilterCheck,
        /// Show only findings with a passage in the scene open last, or all again.
        ToggleInScene,
    ]
);

/// What is selected, to find it again in a new list.
#[derive(Debug, Clone, PartialEq)]
enum Selected {
    Finding(Slug),
    Heading(FindingStatus),
}

pub struct FindingsView {
    focus: FocusHandle,
    switcher: Option<Entity<StorySwitcher>>,
    rows: Vec<Row>,
    filter: Filter,
    /// The headings whose findings show.
    expanded: BTreeSet<FindingStatus>,
    items: Vec<Item>,
    selected: Option<Selected>,
    /// The scene "In the open scene" means: the one open last, and its title.
    scene: Option<(Slug, String)>,
    scroll: ScrollHandle,
}

impl EventEmitter<StoryEvent> for FindingsView {}

impl FindingsView {
    pub fn new(project: &Project, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            focus: cx.focus_handle(),
            switcher: None,
            rows: model::rows(project),
            filter: Filter::default(),
            expanded: StatusFilter::default().expanded(),
            items: Vec::new(),
            selected: None,
            scene: None,
            scroll: ScrollHandle::new(),
        };
        this.items = model::items(&this.rows, &this.filter, &this.expanded);
        this.selected = this.items.first().and_then(|item| this.key_of(item));
        this
    }

    /// The dropdown between the story views, drawn first in the header.
    pub fn set_switcher(&mut self, switcher: Entity<StorySwitcher>) {
        self.switcher = Some(switcher);
    }

    /// The project changed: show its findings as they are now, keeping the
    /// selection, or its place in the list if the finding isn't shown any
    /// more (it was dismissed, say).
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        let place = self.selected_index();
        self.rows = model::rows(project);
        if let Some((id, title)) = &mut self.scene
            && let Some(scene) = project.scene(id)
        {
            title.clone_from(&scene.meta().title);
        }
        self.relist(place, cx);
    }

    /// The scene the writer was in last, for the filter "In the open scene".
    pub fn set_open_scene(&mut self, scene: Option<(Slug, String)>, cx: &mut Context<Self>) {
        if self.scene == scene {
            return;
        }
        if self.filter.scene.is_some() {
            self.filter.scene = scene.as_ref().map(|(id, _)| id.clone());
        }
        self.scene = scene;
        self.relist(self.selected_index(), cx);
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    /// The selected finding, for the inspector.
    pub fn selected(&self) -> Option<BinderRef> {
        match self.selected.as_ref()? {
            Selected::Finding(id) => Some(BinderRef::Finding(id.clone())),
            Selected::Heading(_) => None,
        }
    }

    /// Select a finding, changing the filters and headings if they hide it.
    pub fn reveal(&mut self, id: &Slug, cx: &mut Context<Self>) {
        let Some(status) = self.rows.iter().find(|r| &r.id == id).map(|r| r.status) else { return };
        if !self.lists(id) && !status.is_open() {
            self.expanded.insert(status);
            self.items = model::items(&self.rows, &self.filter, &self.expanded);
        }
        if !self.lists(id) {
            self.filter = Filter::default();
            self.expanded = self.filter.status.expanded();
            self.expanded.insert(status);
            self.items = model::items(&self.rows, &self.filter, &self.expanded);
        }
        self.select(Some(Selected::Finding(id.clone())), cx);
    }

    fn lists(&self, id: &Slug) -> bool {
        self.index_of(&Selected::Finding(id.clone())).is_some()
    }

    // ---- What it remembers --------------------------------------------------

    /// The filters and the selection, kept in UI state.
    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        state.insert("status".into(), self.filter.status.key().into());
        if let Some(kind) = self.filter.kind {
            state.insert("kind".into(), kind.key().into());
        }
        if let Some(check) = &self.filter.check {
            state.insert("check".into(), check.to_string().into());
        }
        if self.filter.scene.is_some() {
            state.insert("in_scene".into(), true.into());
        }
        if let Some(Selected::Finding(id)) = &self.selected {
            state.insert("selected".into(), id.to_string().into());
        }
        state
    }

    /// Restore what [`Self::view_state`] saved (after
    /// [`Self::set_open_scene`]); unknown or stale values are ignored.
    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        let text = |key: &str| state.get(key).and_then(|v| v.as_str());
        self.filter.status = text("status").and_then(StatusFilter::from_key).unwrap_or_default();
        self.filter.kind = text("kind").and_then(FindingKind::from_key);
        self.filter.check = text("check").and_then(|s| Slug::new(s).ok());
        let in_scene = state.get("in_scene").and_then(toml::Value::as_bool).unwrap_or(false);
        self.filter.scene = self.scene.as_ref().filter(|_| in_scene).map(|(id, _)| id.clone());
        self.expanded = self.filter.status.expanded();
        self.items = model::items(&self.rows, &self.filter, &self.expanded);
        let saved = text("selected").and_then(|s| Slug::new(s).ok()).map(Selected::Finding);
        self.selected = saved
            .filter(|key| self.index_of(key).is_some())
            .or_else(|| self.items.first().and_then(|item| self.key_of(item)));
        self.scroll_to_selection();
        cx.notify();
    }

    // ---- Filters ------------------------------------------------------------

    fn set_status(&mut self, status: StatusFilter, cx: &mut Context<Self>) {
        self.filter.status = status;
        self.expanded = status.expanded();
        self.filtered(cx);
    }

    fn set_kind(&mut self, kind: Option<FindingKind>, cx: &mut Context<Self>) {
        self.filter.kind = kind;
        self.filtered(cx);
    }

    fn toggle_in_scene(&mut self, cx: &mut Context<Self>) {
        self.filter.scene = match self.filter.scene {
            Some(_) => None,
            None => self.scene.as_ref().map(|(id, _)| id.clone()),
        };
        self.filtered(cx);
    }

    fn filtered(&mut self, cx: &mut Context<Self>) {
        self.relist(self.selected_index(), cx);
        cx.emit(StoryEvent::StateChanged);
    }

    fn pick_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choices: std::collections::BTreeMap<_, _> = self.rows.iter().filter_map(|row| row.check.clone()).collect();
        let mut items = vec![PickerItem::new("All checks")];
        items.extend(choices.iter().map(|(id, name)| PickerItem::new(name.clone()).detail(id.to_string())));
        let this = cx.entity().downgrade();
        Picker::open("Show findings for a check…", items, move |ix, _, cx| {
            let selected = ix.checked_sub(1).and_then(|i| choices.keys().nth(i).cloned());
            // The window may have closed.
            this.update(cx, |this, cx| {
                this.filter.check = selected;
                this.filtered(cx);
            }).ok();
        }, window, cx);
    }

    fn pick_kind(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choices: Vec<Option<FindingKind>> = [None].into_iter().chain(FindingKind::ALL.map(Some)).collect();
        let count = |kind: Option<FindingKind>| {
            self.rows.iter().filter(|r| r.status.is_open() && kind.is_none_or(|k| r.kind == k)).count()
        };
        let items = (choices.iter())
            .map(|kind| {
                let detail = match (kind, count(*kind)) {
                    (None, n) => format!("{n} open"),
                    (Some(kind), n) => format!("{n} open · {}", kind.meaning()),
                };
                PickerItem::new(kind.map_or("All kinds", FindingKind::label)).detail(detail)
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Show findings of one kind…",
            items,
            move |ix, _, cx| {
                let Some(kind) = choices.get(ix).copied() else { return };
                this.update(cx, |this, cx| this.set_kind(kind, cx)).ok();
            },
            window,
            cx,
        );
    }

    // ---- The list and the selection -------------------------------------------

    /// Make the list again after the rows, the filters or the headings
    /// changed. A selection that isn't in it any more moves to what took
    /// its `place` in the list before.
    fn relist(&mut self, place: Option<usize>, cx: &mut Context<Self>) {
        self.items = model::items(&self.rows, &self.filter, &self.expanded);
        let kept = self.selected.clone().filter(|key| self.index_of(key).is_some());
        let selected = kept.or_else(|| {
            let ix = place.unwrap_or(0).min(self.items.len().checked_sub(1)?);
            self.key_of(self.items.get(ix)?)
        });
        self.select(selected, cx);
        cx.notify();
    }

    fn key_of(&self, item: &Item) -> Option<Selected> {
        match item {
            Item::Heading { status, .. } => Some(Selected::Heading(*status)),
            Item::Finding(ix) => Some(Selected::Finding(self.rows.get(*ix)?.id.clone())),
        }
    }

    fn index_of(&self, key: &Selected) -> Option<usize> {
        self.items.iter().position(|item| self.key_of(item).as_ref() == Some(key))
    }

    fn selected_index(&self) -> Option<usize> {
        self.index_of(self.selected.as_ref()?)
    }

    fn select(&mut self, selected: Option<Selected>, cx: &mut Context<Self>) {
        if self.selected != selected {
            self.selected = selected;
            cx.emit(StoryEvent::Selected(self.selected()));
        }
        self.scroll_to_selection();
        cx.notify();
    }

    fn select_index(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(key) = self.items.get(ix).and_then(|item| self.key_of(item)) {
            self.select(Some(key), cx);
        }
    }

    fn scroll_to_selection(&self) {
        if let Some(ix) = self.selected_index() {
            self.scroll.scroll_to_item(ix);
        }
    }

    /// Move the selection `by` lines, clamped at the ends.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(last) = self.items.len().checked_sub(1) else { return };
        let ix = match self.selected_index() {
            Some(ix) => ix.saturating_add_signed(by).min(last),
            None if by < 0 => last,
            None => 0,
        };
        self.select_index(ix, cx);
    }

    /// Enter: a finding's first passage, or a heading's findings.
    fn open_selected(&mut self, cx: &mut Context<Self>) {
        match self.selected.clone() {
            Some(Selected::Finding(id)) => cx.emit(StoryEvent::OpenPassage(id)),
            Some(Selected::Heading(status)) => {
                if !self.expanded.remove(&status) {
                    self.expanded.insert(status);
                }
                self.relist(self.selected_index(), cx);
            }
            None => {}
        }
    }

    // ---- Actions --------------------------------------------------------------

    fn on_select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.step(1, cx);
    }

    fn on_select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.step(-1, cx);
    }

    fn on_select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.select_index(0, cx);
    }

    fn on_select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.select_index(self.items.len().saturating_sub(1), cx);
    }

    fn on_page_down(&mut self, _: &SelectPageDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step(PAGE, cx);
    }

    fn on_page_up(&mut self, _: &SelectPageUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step(-PAGE, cx);
    }

    fn on_open_selected(&mut self, _: &OpenSelected, _: &mut Window, cx: &mut Context<Self>) {
        self.open_selected(cx);
    }

    fn on_cycle_status(&mut self, _: &CycleStatus, _: &mut Window, cx: &mut Context<Self>) {
        self.set_status(self.filter.status.next(), cx);
    }

    fn on_filter_kind(&mut self, _: &FilterKind, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_kind(window, cx);
    }

    fn on_toggle_in_scene(&mut self, _: &ToggleInScene, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_in_scene(cx);
    }
}

impl Focusable for FindingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
