//! Shared commands for the lane menu, right-clicking a node, and the keyboard.

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::{RecordRef, records::ThreadKind};

use super::layout::Selection;
use super::{LaneActions, MoveLaneDown, MoveLaneUp, OnlyThread, PinThread, ThreadGraph, ThreadMode, ToggleMode};
use crate::binder::BinderRef;
use crate::manuscript::dropdown::{Host, Kind, Row};
use crate::manuscript::{ClearFilters, FilterScenes};
use crate::story::{DocumentPicker, StoryEvent};

#[derive(Clone)]
pub(super) enum Command {
    Edit(Slug),
    Delete(Slug),
    Reviewed(Slug),
    Outline(Slug),
    Pin(Slug),
    Only(Slug),
    Move(Slug, bool),
    All,
    Reset,
    Collapse(ThreadKind),
    Side(BinderRef),
    Remove(Slug, Slug),
    Add(Slug),
    Width(f32),
}

impl ThreadGraph {
    pub(super) fn selected_lane(&self) -> Option<usize> {
        match self.selected? {
            Selection::Lane(ix) => Some(ix),
            Selection::Node(n) => Some(self.model.graph.nodes.get(n)?.lane),
        }
    }

    pub(super) fn lane_id(&self, ix: usize) -> Option<Slug> {
        self.model.graph.lanes.get(ix)?.thread.clone()
    }

    pub(super) fn pinned(&self, ix: usize) -> bool {
        self.lane_id(ix).is_some_and(|id| self.prefs.pins.contains(&id))
    }

    pub(super) fn dimmed(&self, ix: usize) -> bool {
        self.prefs.only.is_none() && !self.prefs.pins.is_empty() && !self.pinned(ix) && self.selected_lane() != Some(ix)
    }

    fn choices(&self, selection: Option<Selection>) -> Vec<Row<Command>> {
        let mut rows = Vec::new();
        let lane = selection.and_then(|sel| match sel {
            Selection::Node(n) => self.model.graph.nodes.get(n).map(|node| node.lane),
            Selection::Lane(l) => Some(l),
        });
        let thread = lane.and_then(|l| self.lane_id(l));
        if let Some(sel @ Selection::Node(_)) = selection
            && let Some(item) = self.item(sel)
        {
            rows.push(Row::new("Open to the side", Command::Side(item.clone())));
            if let BinderRef::Document(id) = item {
                rows.push(Row::new("Change threads…", Command::Add(id.clone())));
                if let Some(t) = &thread
                    && let Some(row) = self.model.book.scenes.iter().find(|r| r.id() == &id)
                {
                    let direct = row.meta.threads.contains(t);
                    let name = if direct { "Remove from thread" } else { "Inherited from a section or event" };
                    let mut remove = Row::new(name, Command::Remove(id, t.clone()));
                    remove.disabled = !direct;
                    rows.push(remove);
                }
            }
        }
        if let Some(id) = thread {
            let mut edit = Row::new("Edit thread", Command::Edit(id.clone()));
            edit.separator = !rows.is_empty();
            rows.push(edit);
            rows.push(Row::new("Open in Outline", Command::Outline(id.clone())));
            let pinned = self.prefs.pins.contains(&id);
            rows.push(Row::new(if pinned { "Unpin thread" } else { "Pin thread" }, Command::Pin(id.clone())));
            if self.prefs.only.is_none() {
                rows.push(Row::new("Show only this thread", Command::Only(id.clone())));
            }
            for (down, label) in [(false, "Move lane up"), (true, "Move lane down")] {
                let mut row = Row::new(label, Command::Move(id.clone(), down));
                row.disabled = self.neighbour(&id, down).is_none();
                rows.push(row);
            }
            if lane.and_then(|l| self.model.lanes.get(l)).is_some_and(|info| info.stale) {
                rows.push(Row::new("Mark up to date", Command::Reviewed(id.clone())));
            }
            rows.push(Row::new("Delete thread…", Command::Delete(id)));
        }
        if self.prefs.only.is_some() || !self.prefs.collapsed.is_empty() {
            rows.push(Row::new("Show all threads", Command::All));
        }
        rows
    }

    pub(super) fn context(menu: PopupMenu, view: WeakEntity<Self>, selection: Selection, cx: &App) -> PopupMenu {
        let Some(graph) = view.upgrade() else { return menu };
        let mut menu = menu.action_context(graph.read(cx).focus.clone());
        for row in graph.read(cx).choices(Some(selection)) {
            if row.separator || matches!(row.action, Command::Delete(_)) {
                menu = menu.separator();
            }
            let owner = view.clone();
            let mut item = PopupMenuItem::new(row.name).disabled(row.disabled);
            if matches!(row.action, Command::Delete(_)) {
                item = item.danger();
            }
            menu = menu.item(item.on_click(move |_, window, cx| {
                // The view may have closed while the menu was open.
                owner.update(cx, |this, cx| this.run(row.action.clone(), window, cx)).ok();
            }));
        }
        menu
    }

    pub(super) fn lane_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.dropdown.as_ref().filter(|m| m.kind == Kind::Lanes)?;
        let mut rows = self.choices(self.selected);
        if self.prefs.only.is_none() {
            for (kind, label) in
                [(ThreadKind::Main, "Main plots"), (ThreadKind::Subplot, "Subplots"), (ThreadKind::Arc, "Arcs")]
            {
                if self.model.threads.values().any(|t| t.kind == kind) {
                    let mut row =
                        Row::new(label, Command::Collapse(kind)).checked(!self.prefs.collapsed.contains(&kind));
                    row.detail = "Show".into();
                    rows.push(row);
                }
            }
        }
        rows.push(Row::new("Widen lane titles", Command::Width(32.)));
        rows.push(Row::new("Narrow lane titles", Command::Width(-32.)));
        rows.push(Row::new("Reset lane layout", Command::Reset));
        let title = self.selected_lane().and_then(|l| self.model.lanes.get(l)).map(|info| info.title.to_string());
        Some(menu.render(
            title,
            rows,
            |this, command, window, cx| {
                this.dismiss(window, cx);
                this.run(command, window, cx);
            },
            cx,
        ))
    }

    fn neighbour(&self, id: &Slug, down: bool) -> Option<Slug> {
        let ix = self.model.graph.lane_of(Some(id))?;
        let next = if down { ix + 1 } else { ix.checked_sub(1)? };
        self.lane_id(next).filter(|_| self.pinned(ix) == self.pinned(next))
    }

    pub(super) fn move_to(&mut self, from: &Slug, to: &Slug, cx: &mut Context<Self>) {
        for id in &self.model.order {
            if !self.prefs.order.contains(id) {
                self.prefs.order.push(id.clone());
            }
        }
        self.prefs.reorder(from, to);
        cx.emit(StoryEvent::StateChanged);
    }

    pub(super) fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        match command {
            Command::Edit(id) => return cx.emit(StoryEvent::Open(BinderRef::Thread(id))),
            Command::Delete(id) => return cx.emit(StoryEvent::DeleteItem(BinderRef::Thread(id))),
            Command::Reviewed(id) => return cx.emit(StoryEvent::MarkUpToDate(RecordRef::Thread(id))),
            Command::Outline(id) => return cx.emit(StoryEvent::OutlineThread(id)),
            Command::Pin(id) => toggle(&mut self.prefs.pins, id),
            Command::Only(id) => {
                if self.prefs.only.is_some() {
                    self.prefs.show_all()
                } else {
                    self.prefs.only = Some(id)
                }
            }
            Command::Move(id, down) => {
                if let Some(to) = self.neighbour(&id, down) {
                    self.move_to(&id, &to, cx);
                }
                return;
            }
            Command::All => self.prefs.show_all(),
            Command::Reset => {
                self.prefs.show_all();
                self.prefs.order.clear();
                self.prefs.pins.clear();
                self.prefs.gutter = super::GUTTER_W;
            }
            Command::Collapse(kind) => toggle(&mut self.prefs.collapsed, kind),
            Command::Side(item) => return cx.emit(StoryEvent::OpenToSide(item)),
            Command::Remove(scene, id) => return self.membership(&scene, &id, false, cx),
            Command::Add(scene) => {
                self.reveal_document(&scene, cx);
                return cx.emit(StoryEvent::PickForDocument(DocumentPicker::Threads));
            }
            Command::Width(delta) => self.prefs.gutter = (self.prefs.gutter + delta).clamp(136., 420.),
        }
        cx.emit(StoryEvent::StateChanged);
    }

    pub(super) fn membership(&self, scene: &Slug, id: &Slug, add: bool, cx: &mut Context<Self>) {
        let Some(row) = self.model.book.scenes.iter().find(|s| s.id() == scene) else { return };
        let mut meta = row.meta.clone();
        if add {
            if row.threads.iter().any(|t| &t.id == id) {
                return;
            }
            meta.threads.push(id.clone());
        } else {
            if !meta.threads.contains(id) {
                return;
            }
            meta.threads.retain(|t| t != id);
        }
        cx.emit(StoryEvent::DocumentMeta(Box::new(meta)));
    }

    pub(super) fn keys(&self, el: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let lane_command =
            |this: &mut Self, command: fn(Slug) -> Command, window: &mut Window, cx: &mut Context<Self>| {
                if let Some(id) = this.selected_lane().and_then(|l| this.lane_id(l)) {
                    this.run(command(id), window, cx);
                }
            };
        el.on_action(cx.listener(|this, _: &ToggleMode, _, cx| {
            this.set_mode(
                match this.mode {
                    ThreadMode::Manuscript => ThreadMode::Events,
                    ThreadMode::Events => ThreadMode::Manuscript,
                },
                cx,
            )
        }))
        .on_action(cx.listener(|this, _: &FilterScenes, w, cx| {
            if this.mode == ThreadMode::Manuscript {
                this.first_filter.focus(w, cx)
            }
        }))
        .on_action(cx.listener(|this, _: &ClearFilters, _, cx| {
            if this.mode == ThreadMode::Manuscript {
                cx.emit(StoryEvent::FilterDocuments(Default::default()))
            }
        }))
        .on_action(cx.listener(|this, _: &LaneActions, w, cx| this.show(Kind::Lanes, w, cx)))
        .on_action(cx.listener(move |this, _: &PinThread, w, cx| lane_command(this, Command::Pin, w, cx)))
        .on_action(cx.listener(move |this, _: &OnlyThread, w, cx| lane_command(this, Command::Only, w, cx)))
        .on_action(
            cx.listener(move |this, _: &MoveLaneUp, w, cx| lane_command(this, |id| Command::Move(id, false), w, cx)),
        )
        .on_action(
            cx.listener(move |this, _: &MoveLaneDown, w, cx| lane_command(this, |id| Command::Move(id, true), w, cx)),
        )
    }
}

fn toggle<T: PartialEq>(list: &mut Vec<T>, value: T) {
    if list.contains(&value) { list.retain(|v| v != &value) } else { list.push(value) }
}
