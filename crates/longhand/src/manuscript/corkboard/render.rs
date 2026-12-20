//! Drawing the corkboard shell: the desk surface, display options trigger,
//! row dispatcher, empty chapter drop zone, action handlers, and layout switcher.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::bubble::{BubbleFrame, wrap_ancestors};
use super::dragging::{DraggedCard, Mark};
use super::options::{CardSize, ColorBy, GroupBy, LayoutMode};
use super::section_heading::render_unplaced;
use super::{CONTEXT, CardItem, Corkboard, GAP, PADDING, PAGE, Row};
use crate::manuscript::controls;
use crate::manuscript::dropdown::{Host, Kind};
use crate::manuscript::model::Filters;
use crate::manuscript::{
    CardSizeDown, CardSizeUp, ChooseCardDetails, ClearFilters, CollapseAll, CycleColorBy, EditSelected, EditTitle,
    ExpandAll, FilterScenes, GoToParent, ItemRef, MoveDown, MoveFirst, MoveLast, MoveLeft, MovePageDown, MovePageUp,
    MoveRight, MoveUp, NextSection, OpenSelected, PrevSection, SelectAllCards, StopEditing, ToggleColumnsMode,
    ToggleCompactCards, ToggleSectionCollapse, ToggleThreadLegend,
};
use crate::story::StoryEvent;

impl Corkboard {
    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.rows.get(ix).cloned() {
            Some(Row::SectionHeading { ix: sec_ix, frame, .. }) => match self.manuscript.sections.get(sec_ix).cloned() {
                Some(section) => self.render_section_heading(sec_ix, &section, frame, cx),
                None => div().into_any_element(),
            },
            Some(Row::LaneHeading { title, count, words, accent, target }) => {
                self.render_lane_heading(&title, count, words, accent, target, cx)
            }
            Some(Row::Unplaced(heading)) => render_unplaced(&heading, cx),
            Some(Row::Gap(gap, frame)) => {
                let el = controls::gap(gap, cx)
                    .on_drag_move(cx.listener(|this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                        if event.bounds.contains(&event.event.position) && this.dragging.drop.take().is_some() {
                            cx.notify();
                        }
                    }))
                    .into_any_element();
                wrap_ancestors(el, frame, cx)
            }
            Some(Row::Cards(cards, frame)) => {
                let focused = self.focus.is_focused(window);
                let solo_ghost = cards.len() == 1 && matches!(cards.first(), Some(CardItem::GhostAdd { .. }));
                let in_bubble = frame.ancestors > 0;
                let row = h_flex()
                    .w_full()
                    .when(!in_bubble, |r| r.px(px(PADDING)).pb(px(GAP)))
                    .when(in_bubble && !frame.closes_innermost(), |r| r.pb(px(GAP)))
                    .gap(px(GAP))
                    .items_start();
                let blank = if solo_ghost { 0 } else { self.columns.saturating_sub(cards.len()) };
                let inner = row
                    .children(cards.into_iter().filter_map(|card| match card {
                        CardItem::Scene(ix) => {
                            let scene = self.manuscript.scenes.get(ix)?.clone();
                            Some(self.render_card(&scene, focused, cx))
                        }
                        CardItem::Section(ix) => {
                            let section = self.manuscript.sections.get(ix)?.clone();
                            Some(self.render_section_card(&section, focused, cx))
                        }
                        CardItem::GhostAdd { section, at } => Some(self.render_ghost_add(&section, at, solo_ghost, cx)),
                    }))
                    .children((0..blank).map(|_| div().flex_1()))
                    .into_any_element();
                wrap_ancestors(inner, frame, cx)
            }
            Some(Row::Empty(section, frame)) => self.render_empty(&section, frame, cx),
            None => div().into_any_element(),
        }
    }

    fn render_empty(&self, section: &Slug, frame: BubbleFrame, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let marked = self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Into(section.clone()));
        let into = section.clone();
        let leaf = self
            .manuscript
            .section(section)
            .and_then(|s| s.child_levels.iter().find(|c| c.is_leaf).cloned());
        let in_bubble = frame.ancestors > 0;
        let inner = div()
            .w_full()
            .when(!in_bubble, |d| d.px(px(PADDING)).pb(px(GAP)))
            .child(
                h_flex()
                    .debug_selector(|| format!("board-empty-{section}"))
                    .w_full()
                    .py_3()
                    .gap_2()
                    .justify_center()
                    .items_center()
                    .rounded(theme.radius)
                    .border_1()
                    .border_dashed()
                    .border_color(if marked { theme.primary } else { theme.border.opacity(0.75) })
                    .bg(if marked { theme.drop_target } else { theme.background.opacity(0.45) })
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child("No scenes yet")
                    .children(leaf.map(|child| {
                        let parent = Some(section.clone());
                        let level = child.id.clone();
                        Button::new(SharedString::from(format!("empty-add-{section}")))
                            .xsmall()
                            .outline()
                            .icon(IconName::Plus)
                            .label(format!("New {}", child.name.to_lowercase()))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(StoryEvent::AddItem { parent: parent.clone(), level: level.clone() });
                            }))
                    }))
                    .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                        if event.bounds.contains(&event.event.position) {
                            let drag = event.drag(cx).kind.clone();
                            this.drag_over_chapter(&drag, &into, cx);
                        }
                    })),
            )
            .into_any_element();
        wrap_ancestors(inner, frame, cx)
    }

    /// Segmented level switcher (e.g. `Parts | Chapters | Scenes`) when the
    /// current scope has container levels above scenes.
    fn level_switcher(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.group_by != GroupBy::Structure
            || self.manuscript.planning.filters.active()
            || self.manuscript.board_levels.len() <= 1
        {
            return None;
        }
        let active = self.active_card_level().cloned();
        let theme = cx.theme();
        let levels = self.manuscript.board_levels.clone();
        Some(
            h_flex()
                .debug_selector(|| "corkboard-level-switcher".into())
                .flex_none()
                .items_center()
                .p(px(1.))
                .gap(px(1.))
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted.opacity(0.45))
                .children(levels.into_iter().map(|entry| {
                    let is_active = active == entry.level;
                    let key = entry.level.as_ref().map_or_else(|| "scenes".to_owned(), ToString::to_string);
                    let selector = format!("board-level-{key}");
                    let target = entry.level.clone();
                    let tip = format!("Show {} as cards", entry.plural.to_lowercase());
                    let btn = Button::new(SharedString::from(selector.clone()))
                        .xsmall()
                        .compact()
                        .ghost()
                        .label(entry.plural)
                        .tooltip(tip)
                        .selected(is_active)
                        .when(is_active, |b| b.bg(theme.list_active).text_color(theme.foreground).font_semibold())
                        .when(!is_active, |b| b.text_color(theme.muted_foreground))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.focus.focus(window, cx);
                            this.set_card_level(target.clone(), cx);
                        }));
                    div().debug_selector(move || selector.clone()).flex_none().child(btn)
                }))
                .into_any_element(),
        )
    }

    fn view_options_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.color_by != ColorBy::None
            || self.group_by != GroupBy::Structure
            || self.layout != LayoutMode::Grid
            || self.size != CardSize::Medium
            || self.legend;
        let label = match (self.group_by, self.layout) {
            (GroupBy::Structure, LayoutMode::Grid) => "Display".to_owned(),
            (GroupBy::Structure, LayoutMode::Columns) => "Columns".to_owned(),
            (group, LayoutMode::Columns) => format!("{} · Columns", group.label()),
            (group, LayoutMode::Grid) => format!("By {}", group.label()),
        };
        div()
            .debug_selector(|| "corkboard-display".into())
            .flex_none()
            .child(
                Button::new("corkboard-display")
                    .xsmall()
                    .outline()
                    .selected(active)
                    .icon(IconName::SlidersHorizontal)
                    .label(label)
                    .dropdown_caret(true)
                    .tooltip("Card size, details, color stripe, grouping, layout and legend")
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.dropdown.as_ref().is_some_and(|d| matches!(d.kind, Kind::Options | Kind::Details)) {
                            this.dismiss(window, cx);
                        } else {
                            this.show(Kind::Options, window, cx);
                        }
                    })),
            )
            .into_any_element()
    }

    fn actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &crate::workspace::FocusBinder, _, cx| {
            if this.selected_scenes.len() > 1 {
                this.selected_scenes.clear();
                if let Some(ItemRef::Scene(id)) = &this.selected {
                    this.selected_scenes.insert(id.clone());
                }
                cx.notify();
            } else {
                cx.propagate();
            }
        }))
        .on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.step(-1, cx)))
        .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.step(1, cx)))
        .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.step_row(-1, cx)))
        .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.step_row(1, cx)))
        .on_action(cx.listener(|this, _: &MovePageUp, _, cx| this.step_row(-PAGE, cx)))
        .on_action(cx.listener(|this, _: &MovePageDown, _, cx| this.step_row(PAGE, cx)))
        .on_action(cx.listener(|this, _: &MoveFirst, _, cx| this.step(isize::MIN, cx)))
        .on_action(cx.listener(|this, _: &MoveLast, _, cx| this.step(isize::MAX, cx)))
        .on_action(cx.listener(|this, _: &PrevSection, _, cx| this.step_section(false, cx)))
        .on_action(cx.listener(|this, _: &NextSection, _, cx| this.step_section(true, cx)))
        .on_action(cx.listener(|this, _: &OpenSelected, _, cx| this.open(cx)))
        .on_action(cx.listener(|this, _: &EditSelected, window, cx| this.edit_synopsis(window, cx)))
        .on_action(cx.listener(|this, _: &EditTitle, window, cx| this.edit_title(window, cx)))
        .on_action(cx.listener(|this, _: &StopEditing, window, cx| this.cancel_editing(window, cx)))
        .on_action(cx.listener(|this, _: &GoToParent, _, cx| this.go_to_parent(cx)))
        .on_action(cx.listener(|this, _: &ExpandAll, _, cx| this.expand_all(cx)))
        .on_action(cx.listener(|this, _: &CollapseAll, _, cx| this.collapse_all(cx)))
        .on_action(cx.listener(|this, _: &ToggleSectionCollapse, _, cx| this.toggle_current_section_collapse(cx)))
        .on_action(cx.listener(|this, _: &FilterScenes, window, cx| this.show(Kind::Filters, window, cx)))
        .on_action(cx.listener(|this, _: &ChooseCardDetails, window, cx| this.show(Kind::Details, window, cx)))
        .on_action(cx.listener(|_, _: &ClearFilters, _, cx| cx.emit(StoryEvent::FilterScenes(Filters::default()))))
        .on_action(cx.listener(|this, _: &SelectAllCards, _, cx| this.select_all_visible(cx)))
        .on_action(cx.listener(|this, _: &ToggleThreadLegend, _, cx| {
            this.legend = !this.legend;
            this.scroll_to_selection();
            cx.emit(StoryEvent::StateChanged);
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &ToggleCompactCards, _, cx| {
            let next = if this.size.is_compact() { CardSize::Medium } else { CardSize::Compact };
            this.set_card_size(next, cx);
        }))
        .on_action(cx.listener(|this, _: &CardSizeUp, _, cx| this.set_card_size(this.size.larger(), cx)))
        .on_action(cx.listener(|this, _: &CardSizeDown, _, cx| this.set_card_size(this.size.smaller(), cx)))
        .on_action(cx.listener(|this, _: &CycleColorBy, _, cx| {
            this.color_by = this.color_by.next();
            cx.emit(StoryEvent::StateChanged);
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &ToggleColumnsMode, _, cx| {
            this.layout = match this.layout {
                LayoutMode::Grid => LayoutMode::Columns,
                LayoutMode::Columns => LayoutMode::Grid,
            };
            this.lay_out(cx);
            this.scroll_to_selection();
            cx.emit(StoryEvent::StateChanged);
            cx.notify();
        }))
    }
}

impl Render for Corkboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, drawn) = (cx.entity().downgrade(), self.width.clone());
        let measure = canvas(
            move |bounds, _, cx| {
                let width = bounds.size.width;
                if drawn.replace(width) != width {
                    cx.defer(move |cx| {
                        this.update(cx, |this, cx| {
                            this.set_width(width, cx);
                            cx.notify();
                        })
                        .ok();
                    });
                }
            },
            |_, (), _, _| (),
        );
        let focused = self.focus.is_focused(window);
        let desk = crate::theme::page_colors(cx).desk;
        let board_body = match self.layout {
            LayoutMode::Grid => div()
                .size_full()
                .child(list(self.list.clone(), cx.processor(Self::render_row)).size_full().pt_1p5())
                .vertical_scrollbar(&self.list)
                .into_any_element(),
            LayoutMode::Columns => self.render_columns_board(focused, cx),
        };
        let board = div()
            .id("corkboard")
            .debug_selector(|| "corkboard".into())
            .track_focus(&self.focus)
            .when(self.editing.is_none(), |this| this.key_context(CONTEXT))
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(desk)
            .child(measure.absolute().size_full())
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<DraggedCard>, _, cx| this.follow_drag(event, cx)))
            .on_drop(cx.listener(|this, card: &DraggedCard, _, cx| this.drop_card(card, cx)))
            .child(board_body);
        let popup = self.dropdown.as_ref().and_then(|menu| match menu.kind {
            Kind::Filters => Some((menu.kind, self.manuscript.filter_menu(menu, cx))),
            Kind::Details => Some((menu.kind, self.details_menu(menu, cx))),
            Kind::Options => Some((menu.kind, self.options_menu(menu, cx))),
            Kind::Heading(_) | Kind::Columns => None,
        });
        let foldable = self.foldable_section_ids();
        let has_sections = !foldable.is_empty();
        let any_collapsed = has_sections && foldable.iter().any(|id| self.collapsed.contains(id));
        let any_expanded = has_sections && foldable.iter().any(|id| !self.collapsed.contains(id));
        let header = controls::Header {
            width: self.width.get(),
            has_columns: false,
            legend: self.legend,
            has_sections,
            any_collapsed,
            any_expanded,
            popup,
            view_options: Some(self.view_options_button(cx)),
            level_switcher: self.level_switcher(cx),
        };
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(header.render(&self.manuscript, &self.focus, cx))
            .children(self.render_selection_bar(cx))
            .child(Self::actions(board, cx))
    }
}
