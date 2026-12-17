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
use longhand_core::num::LossyFrom;

use super::notes::divider;
use super::status_bar::WordCounts;
use super::{
    BINDER_CONTEXT, ClearBinderFilter, FilterBinder, FocusEditor, OpenItem, OpenNovelSettings, ToggleBinder,
    ToggleEmptyTypes, Workspace, format_count,
};
use crate::assets::type_icon;
use crate::binder::{self, BinderRef, Section};

mod adding;
mod dragging;
mod landing;
mod menu;
mod results;

pub(super) use dragging::Dragging;
pub(super) use landing::Landing;
use menu::RowMenu;

impl Workspace {
    pub(super) fn on_binder_changed(&mut self, tree: Entity<TreeState>, window: &mut Window, cx: &mut Context<Self>) {
        // Filtering highlights a possible destination. Opening intermediate
        // matches would displace the page that Ctrl+Enter should keep.
        if self.binder_filter.focus_handle(cx).is_focused(window) {
            return;
        }
        let selected = tree.read(cx).selected_item().and_then(|item| BinderRef::parse(&item.id));
        // In sight already: in the other pane, or on the corkboard.
        if selected.as_ref().is_some_and(|item| self.is_beside(item) || self.is_manuscript_selection(item)) {
            return;
        }
        // Scenes, entities, notes and research open as the selection moves; entity types
        // open with Enter, since they are folders to move through.
        match selected {
            Some(BinderRef::Scene(id)) => self.open_scene(id, false, window, cx),
            Some(BinderRef::Entity(id)) => self.open_entity(id, false, window, cx),
            Some(BinderRef::Research(path)) => self.open_research(path, false, window, cx),
            Some(BinderRef::Note(path)) => self.open_note(path, false, window, cx),
            _ => {}
        }
    }

    pub(super) fn refresh_binder(&mut self, cx: &mut Context<Self>) {
        crate::commands::LowestLevel::set(&self.project.levels().lowest().name, cx);
        self.prune_kept();
        self.beside_dirty = true;
        let selected = self.binder.read(cx).selected_item().map(|item| item.id.clone());
        let filter = self.binder_filter.read(cx).value();
        self.keep_expanded_notes(&filter, cx);
        let items = binder::items(&self.project, &filter, &self.expanded_notes.rows, self.show_empty_types);
        self.binder.update(cx, |tree, cx| tree.set_items(items, cx));
        if let Some(id) = selected {
            self.select_row(&id, cx);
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
                self.binder_reveal = None;
                self.refresh_binder(cx);
                self.select_first_binder_match(cx);
            }
            // Enter takes the writer to the results.
            InputEvent::PressEnter { .. } => {
                if self.binder.read(cx).entry(0).is_some() {
                    self.binder.update(cx, |tree, cx| tree.focus(window, cx));
                }
            }
            InputEvent::Focus => self.binder_active = true,
            InputEvent::Blur => {}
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
        self.binder_active = true;
        self.binder_filter.update(cx, |input, cx| {
            let len = input.text().len();
            input.set_selected_range(0..len, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn on_clear_binder_filter(&mut self, _: &ClearBinderFilter, window: &mut Window, cx: &mut Context<Self>) {
        let reveal = self.binder_reveal.take();
        let typing = self.binder_filter.focus_handle(cx).is_focused(window);
        self.binder_filter.update(cx, |input, cx| input.set_value("", window, cx));
        self.refresh_binder(cx);
        if let Some(item) = reveal {
            self.select_in_binder(&item, cx);
        } else if typing || self.binder.read(cx).selected_item().is_none() {
            self.select_open_in_binder(cx);
        }
        self.binder.update(cx, |tree, cx| tree.focus(window, cx));
    }

    pub(super) fn on_toggle_empty_types(&mut self, _: &ToggleEmptyTypes, _: &mut Window, cx: &mut Context<Self>) {
        self.show_empty_types = !self.show_empty_types;
        self.refresh_binder(cx);
        self.persist_ui_state(cx);
    }

    pub(super) fn on_open_item(&mut self, _: &OpenItem, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.command_row(cx).and_then(|id| BinderRef::of_row(&id));
        if let Some(BinderRef::EntityType(id)) = &row {
            return self.open_entity_type(id.clone(), false, window, cx);
        }
        if row == Some(binder::MANUSCRIPT) {
            return self.click_manuscript_row(window, cx);
        }
        // The Story row's groups open their views.
        if let Some((row, view)) = row.filter(|row| matches!(row, BinderRef::Group(_))).and_then(|r| Some((r.clone(), r.story_view()?))) {
            return self.open_story_row(row, view, window, cx);
        }
        // Other groups have nothing to open; everything else opens in the editor area.
        if let Some(item) = self.command_row(cx).and_then(|id| BinderRef::parse(&id)).filter(BinderRef::opens) {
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
        // A document's views are one row.
        let id = if matches!(item, BinderRef::View(_)) {
            BinderRef::Story.id()
        } else if matches!(item, BinderRef::Manuscript(_)) && self.binder.read(cx).index_of(&item.id()).is_none() {
            binder::MANUSCRIPT.id()
        } else {
            item.id()
        };
        self.select_row(&id, cx);
    }

    fn select_row(&self, id: &SharedString, cx: &mut Context<Self>) {
        self.binder.update(cx, |tree, cx| {
            // Expands collapsed groups on the way, for items picked by name.
            tree.reveal_item(id, ScrollStrategy::Nearest, cx);
            let ix = tree.index_of(id);
            if ix != tree.selected_index() {
                tree.set_selected_index(ix, cx);
            }
            if let Some(ix) = ix {
                tree.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        });
    }

    pub(super) fn command_row(&self, cx: &App) -> Option<SharedString> {
        self.context_row.clone().or_else(|| self.binder.read(cx).selected_item().map(|item| item.id.clone()))
    }

    /// A group, disabled row or empty result is never a proxy for a document.
    /// A focused editor or planning view can work outside a binder filter.
    pub(super) fn target(&self, cx: &App) -> Option<BinderRef> {
        if let Some(row) = self.command_row(cx) {
            return BinderRef::parse(&row);
        }
        if self.binder_active {
            return None;
        }
        if self.manuscript().is_some_and(|doc| doc.has_scenes()) {
            return self.pane.story_selection.clone();
        }
        self.pane.target().cloned()
    }

    /// The novel's title, and the gear that opens Project settings (as a
    /// click on the title does).
    fn render_binder_title(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tooltip = crate::keys::tooltip("Project settings", &OpenNovelSettings, cx);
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
        let drag = self.drag_marks(cx);
        let theme = cx.theme();
        let counts = counts.by_item.clone();
        let books: std::collections::HashSet<_> = self.project.manuscripts()
            .map(|s| BinderRef::Section(s.id.clone()).id()).chain([binder::MANUSCRIPT.id()]).collect();
        let stale = self.stale_ids.clone();
        let (muted, warning, border) = (theme.muted_foreground, theme.warning, theme.sidebar_border);
        let menu_target = cx.entity().downgrade();
        let split = self.split_label();
        let levels = self.project.levels().clone();
        let mistakes = self.misplaced_sections();
        let mut notes = self.finding_notes();
        notes.extend(self.research_labels());
        let icons = self.binder_icons();
        let [manuscript, codex] = crate::theme::section_colors(cx);
        let adding = self.adding();
        let empty_types = self.show_empty_types;
        let chapters: std::collections::HashSet<_> = self.project.chapters().map(|s| s.id.clone()).collect();
        let selected_in_view = self.manuscript().and_then(|_| self.pane.story_selection.clone());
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
            .children(self.binder_results(cx))
            .child(self.drag_area(
                tree(&self.binder, move |ix, entry, selected, _, cx| {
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
                    let words = counts.get(&item.id).filter(|w| **w > 0 || books.contains(&item.id)).map(|w| format_count(*w));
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
                    // The Manuscript and Story rows, parts and chapters, and
                    // the rows in Story open to their view with a click on the name; one on the chevron, or on any other
                    // group, shows or hides what is in it (the tree's own
                    // click).
                    let name = div().id(("binder-name", ix)).flex_1().min_w_0().text_sm().truncate().child(item.label.clone());
                    let name = name.when(item.id == BinderRef::Story.id(), |name| {
                        name.tooltip(crate::keys::tip("Timeline, Knowledge, Threads, Findings and Progress"))
                    });
                    let opens = BinderRef::of_row(&item.id).filter(|row| row.in_story() || opens_by_name(row, &selected_in_view));
                    let name = match opens {
                        Some(row) => {
                            let this = this.clone();
                            name.debug_selector(|| format!("binder-{}", item.id)).on_click(move |event, window, cx| {
                                cx.stop_propagation();
                                let twice = event.click_count() > 1;
                                // Gone with its window.
                                this.update(cx, |this, cx| this.click_row_name(row.clone(), twice, window, cx)).ok();
                            })
                        }
                        None => name,
                    };
                    let color = Section::of_row(&item.id).map(|section| match section {
                        Section::Manuscript => manuscript,
                        Section::Codex => codex,
                    });
                    let icon = icons.get(&item.id).map(|path| {
                        Icon::empty().path(path.clone()).small().when_some(color, |icon, color| icon.text_color(color))
                    });
                    let name = name.when_some(color, |name, color| {
                        if item.id == binder::MANUSCRIPT.id() || item.id == binder::CODEX.id() {
                            name.text_color(color).font_weight(FontWeight::BOLD)
                        } else if entry.depth() <= 1 {
                            name.font_weight(FontWeight::SEMIBOLD)
                        } else {
                            name.font_weight(FontWeight::MEDIUM)
                        }
                    });
                    // The same room in every row, so that the counts line up.
                    let add = h_flex().flex_none().w_5().justify_end().children(adding.button(ix, &item.id, selected));
                    let row = h_flex().id(("binder-row", ix));
                    ListItem::new(ix).selected(selected).py_0p5().child(
                        drag.row(row, &item.id, &item.label, cx)
                            .group(adding::ROW)
                            .w_full()
                            .gap_1()
                            .pl(indent(entry.depth()))
                            .child(chevron)
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1p5()
                                    .children(icon)
                                    .child(name),
                            )
                            .children(stale)
                            .children(misplaced)
                            .children(note.map(|note| div().flex_none().pr_2().text_xs().text_color(muted).child(note)))
                            .children(words.map(|w| div().flex_none().text_xs().text_color(muted).child(w)))
                            .child(add),
                    )
                })
                .context_menu(move |_, entry, menu, _, cx| {
                    let row = RowMenu::new(menu, menu_target.clone(), &entry.item().id);
                    row.build(&levels, empty_types, &chapters, split, cx)
                }),
                cx,
            ))
    }
}

/// Whether a click on the name of a row outside Story is the workspace's to
/// follow: the Manuscript row and the parts and chapters open to read, and the
/// scene selected on the corkboard is selected in the binder already, so
/// nothing would open it.
fn opens_by_name(row: &BinderRef, selected_in_view: &Option<BinderRef>) -> bool {
    *row == binder::MANUSCRIPT
        || matches!(row, BinderRef::Section(_) | BinderRef::Manuscript(_) | BinderRef::Editorial(_))
        || selected_in_view.as_ref() == Some(row)
}

/// How far in a row at this depth of the tree is.
fn indent(depth: usize) -> Pixels {
    px(f32::lossy_from(depth) * 14.)
}

impl Workspace {
    /// The icons of the sections' rows and the entity types', by row id.
    fn binder_icons(&self) -> HashMap<SharedString, SharedString> {
        let types = (self.project.entity_types()).map(|(id, _)| {
            (BinderRef::EntityType(id.clone()).id(), type_icon(self.project.entity_type_effective_icon(id)))
        });
        let sections = [
            (binder::MANUSCRIPT, LucideIcon::BookOpen),
            (binder::CODEX, LucideIcon::Library),
            (binder::CALENDARS, LucideIcon::CalendarDays),
            (BinderRef::Story, LucideIcon::Route),
            (binder::NOTES, LucideIcon::Notebook),
            (binder::EDITORIAL, LucideIcon::Book),
            (binder::RESEARCH, LucideIcon::Folder),
        ];
        // So that an empty one doesn't look like a note.
        let folders = (self.project.note_folders().into_iter())
            .map(|folder| (BinderRef::NoteFolder(folder.clone()).id(), LucideIcon::Folder.path()));
        let research = self.project.research().iter()
            .filter(|(_, entry)| matches!(entry, longhand_core::research::Entry::Folder))
            .map(|(path, _)| (BinderRef::ResearchFolder(path.clone()).id(), LucideIcon::Folder.path()));
        types.chain(research).chain(folders).chain(sections.map(|(row, icon)| (row.id(), icon.path()))).collect()
    }

    /// Why each section that the novel's levels don't allow where it is isn't
    /// allowed there, by row id.
    pub(super) fn misplaced_sections(&self) -> HashMap<SharedString, SharedString> {
        let mistakes = self.project.structure.mistakes(self.project.levels()).into_iter();
        mistakes.map(|m| (BinderRef::Section(m.section).id(), m.message.into())).collect()
    }

    /// Resolve the project and book covers against the inventory. A
    /// missing file gets a warning on the section, never a phantom row.
    pub(super) fn research_labels(&self) -> HashMap<SharedString, SharedString> {
        let manifest = &self.project.manifest;
        let books = manifest.manuscript.books.values().filter_map(|book| book.cover.as_deref());
        let covers = manifest.export.cover.as_deref().into_iter().chain(books);
        let mut labels = HashMap::new();
        for cover in covers {
            let file = self.root().join(cover.trim());
            let Ok(relative) = file.strip_prefix(self.root()) else { continue };
            let Some(path) = relative.to_str().filter(|path| path.starts_with("research/")) else { continue };
            let item = BinderRef::Research(path.to_owned());
            if self.exists(&item) {
                labels.insert(item.id(), "cover".into());
            } else {
                labels.insert(binder::RESEARCH.id(), "missing cover".into());
            }
        }
        labels
    }

    /// What the binder says beside the Findings group (how many are open)
    /// and beside the closed findings, by row id.
    fn finding_notes(&self) -> HashMap<SharedString, SharedString> {
        let (mut notes, mut open) = (HashMap::new(), 0usize);
        for finding in self.project.findings_by_id().map(|placed| placed.finding()) {
            if finding.status.is_open() {
                open += 1;
            } else {
                notes.insert(BinderRef::Finding(finding.id.clone()).id(), finding.status.label().to_lowercase().into());
            }
        }
        if open > 0 {
            notes.insert(binder::FINDINGS.id(), format!("{open} open").into());
        }
        notes
    }
}
