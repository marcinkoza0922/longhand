//! The binder: following its selection and filter, moving through it, and
//! drawing it with its context menus.

use std::collections::HashMap;

use gpui_base::actions::{SelectFirst, SelectLast};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::tree::{TreeEntry, TreeState, tree};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::levels::Levels;
use longhand_core::num::LossyFrom;

use super::notes::{divider, new_note_items};
use super::sections::NewSectionOf;
use super::status_bar::WordCounts;
use super::{
    BINDER_CONTEXT, ChangeItemId, ClearBinderFilter, DeleteItem, DismissFinding, EditEntityType, FilterBinder,
    FocusEditor, MarkConfirmed, MarkUpToDate, MoveItemDown, MoveItemUp, MoveNote, MoveTo, MoveToCodex, MoveToGroup,
    MoveToNotes, NewCalendar, NewEntity, NewEntityType, NewEvent, NewFact, NewFinding, NewScene, NewSection, NewThread, OpenFindings, OpenItem,
    OpenKnowledge, OpenNovelSettings, OpenProgress, OpenStoryView, OpenThreads, OpenTimeline, RenameItem,
    ReopenFinding, ResolveFinding, SetNoteTemplate, SetSessionGoal, ToggleBinder, Workspace, format_count,
};
use crate::assets::type_icon;
use crate::binder::{self, BinderRef, Section};

impl Workspace {
    pub(super) fn on_binder_changed(&mut self, tree: Entity<TreeState>, window: &mut Window, cx: &mut Context<Self>) {
        let selected = tree.read(cx).selected_item().and_then(|item| BinderRef::parse(&item.id));
        // Scenes, entities and notes open as the selection moves; entity types
        // open with Enter, since they are folders to move through.
        match selected {
            Some(BinderRef::Scene(id)) => self.open_scene(id, false, window, cx),
            Some(BinderRef::Entity(id)) => self.open_entity(id, false, window, cx),
            Some(BinderRef::Note(path)) => self.open_note(path, false, window, cx),
            _ => {}
        }
    }

    pub(super) fn refresh_binder(&mut self, cx: &mut Context<Self>) {
        crate::commands::LowestLevel::set(&self.project.levels().lowest().name, cx);
        let selected = self.target(cx);
        let filter = self.binder_filter.read(cx).value();
        self.keep_expanded_notes(&filter, cx);
        let items = binder::items(&self.project, &filter, &self.expanded_notes.rows);
        self.binder.update(cx, |tree, cx| tree.set_items(items, cx));
        if let Some(item) = selected {
            self.select_in_binder(&item, cx);
        }
        // Documents added, removed or moved: Find in Project's results.
        self.search_changed(cx);
        cx.notify();
    }

    pub(super) fn on_binder_filter_event(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.refresh_binder(cx);
                self.select_first_binder_match(cx);
            }
            // Enter takes the writer to the results.
            InputEvent::PressEnter { .. } => self.binder.update(cx, |tree, cx| tree.focus(window, cx)),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    /// Select the first scene, entity or note in the binder, if the filter left any.
    fn select_first_binder_match(&mut self, cx: &mut Context<Self>) {
        self.binder.update(cx, |tree, cx| {
            let skip = |e: &TreeEntry| e.is_folder() || e.is_disabled();
            let first = (0..).map_while(|ix| tree.entry(ix).map(|e| (ix, skip(e)))).find(|(_, skip)| !skip);
            if let Some((ix, _)) = first {
                tree.set_selected_index(Some(ix), cx);
                tree.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        });
    }

    pub(super) fn on_filter_binder(&mut self, _: &FilterBinder, window: &mut Window, cx: &mut Context<Self>) {
        self.show_binder = true;
        self.binder_filter.update(cx, |input, cx| {
            let len = input.text().len();
            input.set_selected_range(0..len, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn on_clear_binder_filter(&mut self, _: &ClearBinderFilter, window: &mut Window, cx: &mut Context<Self>) {
        self.binder_filter.update(cx, |input, cx| input.set_value("", window, cx));
        self.refresh_binder(cx);
        self.binder.update(cx, |tree, cx| tree.focus(window, cx));
    }

    pub(super) fn on_open_item(&mut self, _: &OpenItem, window: &mut Window, cx: &mut Context<Self>) {
        // The Story row's groups open their views.
        let row = self.binder.read(cx).selected_item().and_then(|item| BinderRef::of_row(&item.id));
        if let Some((row, view)) = row.filter(|row| matches!(row, BinderRef::Group(_))).and_then(|r| Some((r.clone(), r.story_view()?))) {
            return self.open_story_row(row, view, window, cx);
        }
        // Other groups and sections have nothing to open; everything else opens in the editor area.
        if let Some(item) = self.target(cx).filter(|item| !matches!(item, BinderRef::Group(_) | BinderRef::EntityGroup { .. } | BinderRef::Section(_) | BinderRef::NoteFolder(_))) {
            self.open_item(item, true, window, cx);
            self.on_focus_editor(&FocusEditor, window, cx);
        }
    }

    fn on_binder_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.binder.update(cx, |tree, cx| {
            tree.set_selected_index(Some(0), cx);
            tree.scroll_to_item(0, ScrollStrategy::Top);
        });
    }

    fn on_binder_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.binder.update(cx, |tree, cx| {
            let last = (0..).take_while(|ix| tree.entry(*ix).is_some()).last();
            if let Some(ix) = last {
                tree.set_selected_index(Some(ix), cx);
                tree.scroll_to_item(ix, ScrollStrategy::Bottom);
            }
        });
    }

    pub(super) fn select_in_binder(&self, item: &BinderRef, cx: &mut Context<Self>) {
        // The Story document's views are one row.
        let id = if matches!(item, BinderRef::View(_)) { BinderRef::Story.id() } else { item.id() };
        self.binder.update(cx, |tree, cx| {
            // Expands collapsed groups on the way, for items picked by name.
            tree.reveal_item(&id, ScrollStrategy::Nearest, cx);
            let ix = tree.index_of(&id);
            if ix != tree.selected_index() {
                tree.set_selected_index(ix, cx);
            }
            if let Some(ix) = ix {
                tree.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        });
    }

    /// What structure actions apply to: the binder's selection, which
    /// follows the open scene.
    pub(super) fn target(&self, cx: &App) -> Option<BinderRef> {
        let selected = self.binder.read(cx).selected_item().and_then(|item| BinderRef::parse(&item.id));
        selected.or_else(|| self.open.as_ref().map(|open| open.target.clone()))
    }

    /// The novel's title, and the gear that opens Novel settings (as a
    /// click on the title does).
    fn render_binder_title(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tooltip = crate::keys::tooltip("Novel settings", &OpenNovelSettings, cx);
        h_flex()
            .pl_3()
            .pr_1()
            .py_1()
            .gap_1()
            .child(
                div()
                    .id("binder-title")
                    .debug_selector(|| "binder-title".into())
                    .min_w_0()
                    .py_1()
                    .truncate()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .cursor_pointer()
                    .hover(|this| this.text_color(cx.theme().foreground))
                    .child(self.project.title().to_uppercase())
                    .tooltip(crate::keys::tip(tooltip.clone()))
                    .on_click(cx.listener(|this, _, window, cx| this.open_novel_settings(None, None, window, cx))),
            )
            // Right after the title, which gives way to it when it's long.
            .child(
                div().debug_selector(|| "binder-novel-settings".into()).flex_none().child(
                    Button::new("binder-novel-settings")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Settings)
                        .tooltip(tooltip)
                        .on_click(cx.listener(|this, _, window, cx| this.open_novel_settings(None, None, window, cx))),
                ),
            )
            .child(div().flex_1())
            .child(
                div().debug_selector(|| "binder-hide".into()).flex_none().child(
                    Button::new("binder-hide")
                        .ghost()
                        .xsmall()
                        .icon(IconName::PanelLeftClose)
                        .tooltip(crate::keys::tooltip("Hide binder", &ToggleBinder, cx))
                        .on_click(cx.listener(|this, _, window, cx| this.set_binder_shown(false, window, cx))),
                ),
            )
    }

    pub(super) fn render_binder(&self, counts: &WordCounts, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let counts = counts.by_item.clone();
        let stale = self.stale_ids.clone();
        let (muted, warning, border) = (theme.muted_foreground, theme.warning, theme.sidebar_border);
        let menu_target = self.focus.clone();
        let binder = self.binder.clone();
        let levels = self.project.levels().clone();
        let mistakes = self.misplaced_sections();
        let notes = self.finding_notes();
        let icons = self.binder_icons();
        let [manuscript, codex] = crate::theme::section_colors(cx);
        let this = cx.entity().downgrade();
        v_flex()
            .size_full()
            .key_context(BINDER_CONTEXT)
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .child(self.render_binder_title(cx))
            .on_action(cx.listener(Self::on_binder_first))
            .on_action(cx.listener(Self::on_binder_last))
            .child(div().px_2().pb_2().child(Input::new(&self.binder_filter).small()))
            .child(
                tree(&self.binder, move |ix, entry, selected, _, _| {
                    let item = entry.item();
                    // The line that sets Notes apart from the rest: what is
                    // under it belongs nowhere else.
                    if item.id == binder::NOTES_DIVIDER {
                        return divider(ix, border);
                    }
                    let chevron = if entry.is_folder() {
                        let icon = if entry.is_expanded() { IconName::ChevronDown } else { IconName::ChevronRight };
                        Icon::new(icon).xsmall().into_any_element()
                    } else {
                        div().w_3().into_any_element()
                    };
                    let words = counts.get(&item.id).map(|w| format_count(*w));
                    // A stale record: a dot, and the word, so color isn't the
                    // only sign; a collapsed group, how many it holds.
                    let stale = match stale.get(&item.id) {
                        Some(_) if !entry.is_folder() => Some("stale".to_owned()),
                        Some(n) if !entry.is_expanded() => Some(format!("{n} stale")),
                        _ => None,
                    }
                    .map(|label| {
                        h_flex().flex_none().pr_2().gap_1().text_xs().text_color(warning).child("●").child(label)
                    });
                    // A section the novel's levels don't allow where it is.
                    let misplaced = mistakes.get(&item.id).cloned().map(|message| {
                        h_flex()
                            .id(("binder-misplaced", ix))
                            .flex_none()
                            .pr_2()
                            .gap_1()
                            .text_xs()
                            .text_color(warning)
                            .child("●")
                            .child("misplaced")
                            .tooltip(crate::keys::tip(message))
                    });
                    let note = notes.get(&item.id).cloned();
                    // The Story row and those in it open their view with a
                    // click on the name; one on the chevron, or on any other
                    // group, shows or hides what is in it (the tree's own
                    // click).
                    let name = div().id(("binder-name", ix)).flex_1().min_w_0().text_sm().truncate().child(item.label.clone());
                    let name = match BinderRef::of_row(&item.id).filter(BinderRef::in_story) {
                        Some(row) => {
                            let this = this.clone();
                            name.debug_selector(|| format!("binder-{}", item.id)).on_click(move |event, window, cx| {
                                cx.stop_propagation();
                                let twice = event.click_count() > 1;
                                // Gone with its window.
                                this.update(cx, |this, cx| this.click_story_row(row.clone(), twice, window, cx)).ok();
                            })
                        }
                        None => name,
                    };
                    let color = Section::of_row(&item.id).map(|section| match section {
                        Section::Manuscript => manuscript,
                        Section::Codex => codex,
                    });
                    let icon = icons.get(&item.id).map(|path| Icon::empty().path(path.clone()).small());
                    ListItem::new(ix).selected(selected).py_0p5().child(
                        h_flex()
                            .w_full()
                            .gap_1()
                            .pl(px(f32::lossy_from(entry.depth()) * 14.))
                            .child(chevron)
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1p5()
                                    .when_some(color, |this, color| this.text_color(color))
                                    .children(icon)
                                    .child(name),
                            )
                            .children(stale)
                            .children(misplaced)
                            .children(note.map(|note| div().flex_none().pr_2().text_xs().text_color(muted).child(note)))
                            .children(words.map(|w| div().flex_none().pr_2().text_xs().text_color(muted).child(w))),
                    )
                })
                .context_menu(move |ix, entry, menu, window, cx| {
                    // Right-clicking a row selects it, so the actions apply to it.
                    binder.update(cx, |tree, cx| tree.set_selected_index(Some(ix), cx));
                    let menu = menu.action_context(menu_target.clone());
                    let _ = window;
                    match BinderRef::parse(&entry.item().id) {
                        Some(BinderRef::Scene(_)) | Some(BinderRef::Section(_)) => new_items(menu, &levels)
                            .separator()
                            .menu("Rename…", Box::new(RenameItem))
                            .menu("Change ID…", Box::new(ChangeItemId))
                            .separator()
                            .menu("Move up", Box::new(MoveItemUp))
                            .menu("Move down", Box::new(MoveItemDown))
                            .menu("Move to…", Box::new(MoveTo))
                            .separator()
                            .menu("Delete…", Box::new(DeleteItem)),
                        Some(BinderRef::Entity(_)) => menu
                            .menu("New entity…", Box::new(NewEntity))
                            .separator()
                            .menu("Rename…", Box::new(RenameItem))
                            .menu("Change ID…", Box::new(ChangeItemId))
                            .menu("Mark reviewed", Box::new(MarkConfirmed))
                            .menu("Move to group…", Box::new(MoveToGroup))
                            .menu("Mark up to date", Box::new(MarkUpToDate))
                            .menu("Edit type", Box::new(EditEntityType))
                            .separator()
                            .menu("Move to Notes…", Box::new(MoveToNotes))
                            .menu("Delete…", Box::new(DeleteItem)),
                        Some(BinderRef::Note(_)) => new_note_items(menu)
                            .separator()
                            .menu("Rename…", Box::new(RenameItem))
                            .menu("Move to folder…", Box::new(MoveNote))
                            .menu("Template…", Box::new(SetNoteTemplate))
                            .separator()
                            .menu("Move to Codex…", Box::new(MoveToCodex))
                            .menu("Delete…", Box::new(DeleteItem)),
                        Some(BinderRef::NoteFolder(_)) => new_note_items(menu)
                            .separator()
                            .menu("Rename…", Box::new(RenameItem))
                            .menu("Move to folder…", Box::new(MoveNote))
                            .separator()
                            .menu("Delete…", Box::new(DeleteItem)),
                        _ if entry.item().id == binder::NOTES.id() => new_note_items(menu),
                        Some(BinderRef::EntityType(_)) => menu
                            .menu("New entity…", Box::new(NewEntity))
                            .menu("New entity type…", Box::new(NewEntityType))
                            .separator()
                            .menu("Edit type", Box::new(EditEntityType))
                            .menu("Change ID…", Box::new(ChangeItemId))
                            .separator()
                            .menu("Delete…", Box::new(DeleteItem)),
                        Some(BinderRef::EntityGroup { .. }) => menu
                            .menu("New entity…", Box::new(NewEntity))
                            .separator()
                            .menu("Edit type", Box::new(EditEntityType)),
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
                            .menu("Open Story view…", Box::new(OpenStoryView))
                            .separator()
                            .menu("Set session goal…", Box::new(SetSessionGoal)),
                        _ if entry.item().id == binder::EVENTS.id() => menu.menu("New event…", Box::new(NewEvent)),
                        _ if entry.item().id == binder::FACTS.id() => menu.menu("New fact…", Box::new(NewFact)),
                        _ if entry.item().id == binder::THREADS.id() => menu.menu("New thread…", Box::new(NewThread)),
                        _ if entry.item().id == binder::FINDINGS.id() => menu
                            .menu("Open findings", Box::new(OpenFindings))
                            .separator()
                            .menu("New finding from selection…", Box::new(NewFinding)),
                        _ if entry.item().id == binder::CALENDARS.id() => {
                            menu.menu("New calendar…", Box::new(NewCalendar))
                        }
                        _ if entry.item().id == binder::CODEX.id() => menu
                            .menu("New entity…", Box::new(NewEntity))
                            .menu("New entity type…", Box::new(NewEntityType))
                            .menu("New calendar…", Box::new(NewCalendar)),
                        _ => new_items(menu, &levels),
                    }
                })
                .flex_1(),
            )
    }
}

impl Workspace {
    /// The icons of the sections' rows and the entity types', by row id.
    fn binder_icons(&self) -> HashMap<SharedString, SharedString> {
        let types = (self.project.entity_types())
            .map(|(id, ty)| (BinderRef::EntityType(id.clone()).id(), type_icon(ty.icon.as_deref())));
        let sections = [
            (binder::MANUSCRIPT, LucideIcon::BookOpen),
            (binder::CODEX, LucideIcon::Library),
            (binder::CALENDARS, LucideIcon::CalendarDays),
            (BinderRef::Story, LucideIcon::Route),
            (binder::NOTES, LucideIcon::Notebook),
        ];
        // So that an empty one doesn't look like a note.
        let folders = (self.project.note_folders().into_iter())
            .map(|folder| (BinderRef::NoteFolder(folder.clone()).id(), LucideIcon::Folder.path()));
        types.chain(folders).chain(sections.map(|(row, icon)| (row.id(), icon.path()))).collect()
    }

    /// Why each section that the novel's levels don't allow where it is isn't
    /// allowed there, by row id.
    pub(super) fn misplaced_sections(&self) -> HashMap<SharedString, SharedString> {
        let mistakes = self.project.structure.mistakes(self.project.levels()).into_iter();
        mistakes.map(|m| (BinderRef::Section(m.section).id(), m.message.into())).collect()
    }

    /// What the binder says beside the Findings group (how many are open)
    /// and beside the closed findings, by row id.
    fn finding_notes(&self) -> HashMap<SharedString, SharedString> {
        let closed = (self.project.findings().into_iter())
            .map(|placed| placed.finding())
            .filter(|finding| !finding.status.is_open())
            .map(|f| (BinderRef::Finding(f.id.clone()).id(), f.status.label().to_lowercase().into()));
        let open = self.project.open_findings();
        let group = (open > 0).then(|| (binder::FINDINGS.id(), format!("{open} open").into()));
        closed.chain(group).collect()
    }
}

/// The binder's items that make a section of each level, from the top one
/// down, and a scene.
fn new_items(menu: component::menu::PopupMenu, levels: &Levels) -> component::menu::PopupMenu {
    let menu = levels.iter().fold(menu, |menu, level| {
        let label = format!("New {}", level.lower());
        // The lowest has a command of its own, whose key the menu shows.
        let action: Box<dyn Action> = match levels.is_lowest(&level.id) {
            true => Box::new(NewSection),
            false => Box::new(NewSectionOf { level: level.id.clone() }),
        };
        menu.menu(label, action)
    });
    menu.menu("New scene", Box::new(NewScene))
}

/// The binder's menu for an event, fact or thread.
fn story_record_menu(
    menu: component::menu::PopupMenu,
    new: &'static str,
    action: Box<dyn Action>,
) -> component::menu::PopupMenu {
    menu.menu(new, action)
        .separator()
        .menu("Rename…", Box::new(RenameItem))
        .menu("Change ID…", Box::new(ChangeItemId))
        .menu("Mark reviewed", Box::new(MarkConfirmed))
        .menu("Mark up to date", Box::new(MarkUpToDate))
        .separator()
        .menu("Delete…", Box::new(DeleteItem))
}
