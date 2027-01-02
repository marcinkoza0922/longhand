//! The binder: following its selection and filter, moving through it, and
//! drawing it with its context menus.
use gpui_base::actions::{SelectFirst, SelectLast};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::tree::{TreeEntry, TreeState, tree};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use self::labels::indent;

use super::notes::divider;
use super::{
    BINDER_CONTEXT, ClearBinderFilter, FilterBinder, FocusEditor, OpenItem,
    ToggleEmptyTypes, Workspace,
};
use crate::binder::{self, BinderRef, Section};
use crate::ui_state::BinderTab;

mod adding;
mod combine;
mod draft_mark;
mod dragging;
mod labels;
mod landing;
mod menu;
mod renaming;
mod results;

pub(super) use self::{dragging::Dragging, labels::RowData, landing::Landing, renaming::Renaming};
pub(super) use draft_mark::DraftMarks;
use renaming::{attach_row_clicks, opens_on_click};
use menu::RowMenu;

impl Workspace {
    pub(super) fn on_binder_changed(&mut self, tree: Entity<TreeState>, window: &mut Window, cx: &mut Context<Self>) {
        // Filtering highlights a possible destination. Opening intermediate
        // matches would displace the page that Ctrl+Enter should keep.
        if self.binder_filter.focus_handle(cx).is_focused(window) {
            return;
        }
        let selected = tree.read(cx).selected_item().and_then(|item| BinderRef::parse(&item.id));
        // In sight already: in the other pane, on the corkboard, or selected in the open timeline.
        let is_timeline_selection = |item: &BinderRef| {
            matches!((&self.pane.story_selection, item), (Some(BinderRef::Event(a)), BinderRef::Entity(b)) if a == b)
        };
        if selected
            .as_ref()
            .is_some_and(|item| self.is_beside(item) || self.is_manuscript_selection(item) || is_timeline_selection(item)
                || (matches!(item, BinderRef::Research(_)) && self.is_open(item)))
        {
            return;
        }
        // Preview documents, entries, notes and references as selection moves.
        // Codex types open on Enter so the writer can navigate through them.
        match selected {
            Some(BinderRef::Document(id)) => self.open_document(id, false, window, cx),
            Some(BinderRef::Entity(id)) => self.open_entity(id, false, window, cx),
            Some(BinderRef::Research(path)) => self.select_research(path, false, true, window, cx),
            Some(BinderRef::Note(path)) => self.open_note(path, false, window, cx),
            _ => {}
        }
    }
    pub(super) fn set_binder_tab(&mut self, tab: BinderTab, cx: &mut Context<Self>) {
        if self.binder_tab == tab {
            return;
        }
        self.binder_tab = tab;
        self.refresh_binder(cx);
        self.persist_ui_state(cx);
    }

    pub(super) fn refresh_binder(&mut self, cx: &mut Context<Self>) {
        self.reload_related(cx);
        for pane in self.panes() {
            pane.navigation.invalidate();
        }
        self.binder_rows.take();
        self.clear_story_cache();
        self.prune_kept();
        self.beside_dirty = true;
        let selected = self.binder.read(cx).selected_item().map(|item| item.id.clone());
        let filter = self.binder_filter.read(cx).value();
        self.keep_expanded_notes(&filter, cx);
        let items = binder::items_for_tab(
            &self.project,
            self.binder_tab,
            &filter,
            &self.expanded_notes.rows,
            self.show_empty_types,
        );
        self.binder.update(cx, |tree, cx| {
            tree.set_branch_motion(filter.trim().is_empty());
            tree.set_items(items, cx);
        });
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

    /// Select the first enabled leaf left by the binder filter.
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
        self.update_editor_checkers(cx);
        self.review_changed(cx);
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
        // Groups have nothing to open; everything else opens in the editor area.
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

    pub(super) fn select_in_binder(&mut self, item: &BinderRef, cx: &mut Context<Self>) {
        if let Some(tab) = labels::tab_for(item)
            && tab != self.binder_tab
            && self.binder_filter.read(cx).value().trim().is_empty()
        {
            self.binder_tab = tab;
            let items = binder::items_for_tab(
                &self.project,
                self.binder_tab,
                "",
                &self.expanded_notes.rows,
                self.show_empty_types,
            );
            self.binder.update(cx, |tree, cx| tree.set_items(items, cx));
            self.persist_ui_state(cx);
        }
        self.select_in_current_tab(item, cx);
    }

    /// Highlight `item` if it belongs to the currently visible sidebar tree,
    /// without switching the tab the writer chose.
    pub(super) fn select_in_current_tab(&self, item: &BinderRef, cx: &mut Context<Self>) {
        let id = match item {
            BinderRef::View(binder::StoryView::Progress | binder::StoryView::Issues)
            | BinderRef::Issue(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import => {
                self.binder.update(cx, |tree, cx| tree.set_selected_index(None, cx));
                return;
            }
            BinderRef::Event(id) => BinderRef::Entity(id.clone()).id(),
            BinderRef::Manuscript(_) if self.binder.read(cx).index_of(&item.id()).is_none() => binder::MANUSCRIPT.id(),
            BinderRef::Group(_)
            | BinderRef::Section(_)
            | BinderRef::Document(_)
            | BinderRef::EntityType(_)
            | BinderRef::Entity(_)
            | BinderRef::View(binder::StoryView::Timeline | binder::StoryView::Knowledge)
            | BinderRef::Manuscript(_)
            | BinderRef::Calendar(_)
            | BinderRef::Fact(_)
            | BinderRef::Thread(_)
            | BinderRef::Note(_)
            | BinderRef::NoteFolder(_)
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_) => item.id(),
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
    /// See `docs/spec/workspace.md#ui-006` for Delete with no valid target.
    pub(super) fn target(&self, cx: &App) -> Option<BinderRef> {
        // Threads can select items with no visible binder row. Never fall back
        // to the folder that scopes the graph (docs/spec/story.md#story-008).
        if !self.binder_active && self.context_row.is_none()
            && matches!(self.manuscript(), Some(crate::manuscript::ManuscriptDoc::Threads(_)))
        {
            return self.pane.story_selection.clone();
        }
        if let Some(row) = self.command_row(cx) {
            return BinderRef::parse(&row);
        }
        if self.binder_active {
            return None;
        }
        if self.manuscript().is_some_and(|doc| doc.is_corkboard_or_outline()) {
            return self.pane.story_selection.clone();
        }
        self.pane.target().cloned()
    }

    pub(super) fn render_binder(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let drag = self.drag_marks(cx);
        let draft = self.draft_binder_row(cx);
        let draft_marks = self.draft_marks.sample(draft.as_ref(), window, cx);
        let theme = cx.theme();
        let rows = self.binder_rows.get_or_init(|| RowData::new(self)).clone();
        let beside_id = self.beside.as_ref().and_then(|pane| pane.target()).map(BinderRef::id);
        let (muted, warning, border, primary) =
            (theme.muted_foreground, theme.warning, theme.sidebar_border, theme.primary);
        let menu_target = cx.entity().downgrade();
        let split = self.split_label();
        let levels = self.project.levels().clone();
        let notes = self.research_labels();
        let [manuscript, codex] = crate::theme::section_colors(cx);
        let book_color = crate::theme::manuscript_color(cx);
        let renaming = self.renaming.as_ref().and_then(|r| r.clone_target_id().map(|id| (id, r.input().clone())));
        let empty_types = self.show_empty_types;
        let this = cx.entity().downgrade();
        v_flex()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .key_context(BINDER_CONTEXT)
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .child(self.render_binder_title(cx))
            .child(self.render_binder_tabs(!rows.manuscripts.is_empty(), cx))
            .on_action(cx.listener(Self::on_binder_first))
            .on_action(cx.listener(Self::on_binder_last))
            .child(
                h_flex()
                    .px_2()
                    .pt_2()
                    .pb_2()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(Input::new(&self.binder_filter).small()))
                    .when(self.binder_tab == BinderTab::Manuscript, |row| row.child(self.add_top_level_button())),
            )
            .children(self.binder_results(cx))
            .child(self.drag_area(
                tree(&self.binder, move |ix, entry, selected, _, cx| {
                    let item = entry.item();
                    // The line that sets Notes/Research apart.
                    if item.id == binder::NOTES_DIVIDER {
                        return divider(ix, border);
                    }
                    if item.id == binder::CODEX_RECORDS_DIVIDER {
                        return ListItem::new(ix).disabled(true).py_0p5().child(
                            h_flex()
                                .w_full()
                                .pl(indent(entry.depth()))
                                .pr_2()
                                .gap_2()
                                .items_center()
                                .child(div().text_xs().text_color(muted).child("World"))
                                .child(div().flex_1().h(px(1.)).bg(border)),
                        );
                    }
                    let chevron = if entry.is_folder() {
                        let turn = entry.disclosure().unwrap_or(if entry.is_expanded() { 1. } else { 0. });
                        Icon::new(IconName::ChevronRight).xsmall().rotate(radians(turn * std::f32::consts::FRAC_PI_2)).into_any_element()
                    } else {
                        div().w_3().into_any_element()
                    };
                    // A section the novel's levels don't allow where it is.
                    let misplaced = rows.mistakes.get(&item.id).cloned().map(|message| {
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
                    let is_excluded = rows.excluded.contains(&item.id);
                    let excluded_tag = rows.direct_excluded.contains(&item.id).then(|| SharedString::from("excluded"));
                    let note = notes
                        .get(&item.id)
                        .or(excluded_tag.as_ref())
                        .or_else(|| rows.roles.get(&item.id).filter(|_| misplaced.is_none()))
                        .cloned();
                    let rename_input = renaming.as_ref().filter(|(id, _)| *id == item.id).map(|(_, input)| input.clone());
                    // Every openable row opens in the last-focused pane on click.
                    // Folder rows (and rows with a **+** button) open from their
                    // name so the chevron expands or collapses them; leaf rows
                    // open from anywhere on the row.
                    let name = div().id(("binder-name", ix)).flex_1().min_w_0().pr_2().text_sm().truncate()
                        .child(drag.action(&item.id).unwrap_or_else(|| item.label.clone()));
                    let opens = BinderRef::of_row(&item.id).filter(opens_on_click);
                    let add_button = rows.adding.button(ix, &item.id, selected, this.clone());
                    let click_whole_row = !entry.is_folder() && add_button.is_none() && rename_input.is_none();
                    let name = match &opens {
                        Some(target) if rename_input.is_none() => {
                            let name = name.debug_selector(|| format!("binder-{}", item.id));
                            if click_whole_row {
                                name
                            } else {
                                attach_row_clicks(name, &this, target)
                            }
                        }
                        None if rename_input.is_none() => match BinderRef::parse(&item.id) {
                            Some(target @ BinderRef::NoteFolder(_)) => {
                                let name = name.debug_selector(|| format!("binder-{}", item.id));
                                attach_row_clicks(name, &this, &target)
                            }
                            _ => name,
                        },
                        _ => name,
                    };
                    let is_book = rows.manuscripts.contains(&item.id);
                    let color = if is_book {
                        Some(book_color)
                    } else {
                        Section::of_row(&item.id).map(|section| match section {
                            Section::Manuscript => manuscript,
                            Section::Codex => codex,
                        })
                    };
                    let icon = rows.icons.get(&item.id).map(|path| {
                        Icon::empty()
                            .path(path.clone())
                            .small()
                            .when(is_excluded, |icon| icon.text_color(muted))
                            .when(!is_excluded, |icon| {
                                icon.when_some(color, |icon, color| icon.text_color(color))
                            })
                    });
                    let name = name
                        .when(is_excluded, |name| name.text_color(muted))
                        .when(!is_excluded, |name| {
                            name.when_some(color, |name, color| {
                                if item.id == binder::MANUSCRIPT.id() || item.id == binder::CODEX.id() {
                                    name.text_color(color).font_weight(FontWeight::BOLD)
                                } else if is_book {
                                    name.text_color(color).font_weight(FontWeight::SEMIBOLD)
                                } else if entry.depth() <= 1 {
                                    name.font_weight(FontWeight::SEMIBOLD)
                                } else {
                                    name.font_weight(FontWeight::MEDIUM)
                                }
                            })
                        });
                    let name_el = match rename_input {
                        Some(input) => this
                            .upgrade()
                            .map(|ws| ws.update(cx, |ws, cx| ws.render_inline_rename_input(&input, "binder-rename-input", cx).into_any_element()))
                            .unwrap_or_else(|| name.into_any_element()),
                        None => name.into_any_element(),
                    };
                    let end_slot = h_flex().flex_none().w_5().justify_end().children(add_button)
                        .when_some(draft_marks.get(&item.id), |slot, &opacity| {
                            let current = draft.as_ref().is_some_and(|(_, id)| *id == item.id);
                            slot.justify_center().child(draft_mark::dot(ix, &item.id, primary, opacity, current))
                        });
                    let is_beside = beside_id.as_ref() == Some(&item.id);
                    let row = h_flex()
                        .id(("binder-row", ix))
                        .when(is_book && !selected, |row| {
                            row.rounded_sm().bg(book_color.opacity(0.08))
                        })
                        .when_some(opens.filter(|_| click_whole_row), |row, target| {
                            attach_row_clicks(row, &this, &target)
                        });
                    let beside_mark = is_beside.then(|| labels::beside_mark(ix, &item.id, primary));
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
                                    .child(name_el),
                            )
                            .children(beside_mark)
                            .children(misplaced)
                            .children(rows.numbers.get(&item.id).map(|label| div().flex_none().pr_2().text_xs().text_color(muted).child(label.clone())))
                            .children(note.map(|note| div().flex_none().pr_2().text_xs().text_color(muted).child(note)))
                            .child(end_slot),
                    )
                })
                .context_menu(move |_, entry, menu, _, cx| {
                    let row = RowMenu::new(menu, menu_target.clone(), &entry.item().id);
                    row.build(&levels, empty_types, split, cx)
                }),
                cx,
            ))
            .child(self.editorial_row(cx))
    }
}
