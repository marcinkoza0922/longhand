//! Drawing the corkboard shell: the desk surface, display options trigger,
//! row dispatcher, empty chapter drop zone, action handlers, and layout switcher.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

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
            Some(Row::SectionHeading { ix: sec_ix, .. }) => match self.manuscript.sections.get(sec_ix).cloned() {
                Some(section) => self.render_section_heading(sec_ix, &section, cx),
                None => div().into_any_element(),
            },
            Some(Row::LaneHeading { title, count, words, accent, target }) => {
                self.render_lane_heading(&title, count, words, accent, target, cx)
            }
            Some(Row::Unplaced(heading)) => render_unplaced(&heading, cx),
            Some(Row::Gap(gap)) => controls::gap(gap, cx)
                .on_drag_move(cx.listener(|this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) && this.dragging.drop.take().is_some() {
                        cx.notify();
                    }
                }))
                .into_any_element(),
            Some(Row::Cards(cards)) => {
                let focused = self.focus.is_focused(window);
                // Let short chapters use the full row. Keep the grid aligned
                // for the last row of a chapter that occupies several rows.
                let short_chapter = matches!(cards.first(), Some(CardItem::Scene(_)))
                    && ix
                        .checked_sub(1)
                        .and_then(|i| self.rows.get(i))
                        .is_some_and(|r| matches!(r, Row::SectionHeading { .. }))
                    && !matches!(self.rows.get(ix + 1), Some(Row::Cards(_)));
                let blank = if short_chapter { 0 } else { self.columns.saturating_sub(cards.len()) };
                h_flex()
                    .w_full()
                    .px(px(PADDING))
                    .pb(px(GAP))
                    .gap(px(GAP))
                    .items_stretch()
                    .children(cards.into_iter().filter_map(|card| match card {
                        CardItem::Scene(ix) => {
                            let scene = self.manuscript.scenes.get(ix)?.clone();
                            Some(self.render_card(&scene, focused, cx))
                        }
                        CardItem::Section(ix) => {
                            let section = self.manuscript.sections.get(ix)?.clone();
                            Some(self.render_section_card(&section, focused, cx))
                        }
                    }))
                    .children((0..blank).map(|_| div().flex_1()))
                    .into_any_element()
            }
            Some(Row::Empty(section)) => self.render_empty(&section, cx),
            None => div().into_any_element(),
        }
    }

    fn render_empty(&self, section: &Slug, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let marked = self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Into(section.clone()));
        let into = section.clone();
        let leaf = self.manuscript.section(section).and_then(|s| s.child_levels.iter().find(|c| c.is_leaf).cloned());
        div()
            .w_full()
            .px(px(PADDING))
            .pb(px(GAP))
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
                            .label(format!("New {}…", child.name.to_lowercase()))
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
            .into_any_element()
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
        .on_action(cx.listener(|this, _: &crate::manuscript::ShowInFolder, _, cx| {
            if let Some(item) = this.selected.clone() {
                this.show_in_folder(&item, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &EditSelected, window, cx| this.edit_synopsis(window, cx)))
        .on_action(cx.listener(|this, _: &EditTitle, window, cx| this.edit_title(window, cx)))
        .on_action(cx.listener(|this, _: &StopEditing, window, cx| this.cancel_editing(window, cx)))
        .on_action(cx.listener(|this, _: &GoToParent, _, cx| this.go_to_parent(cx)))
        .on_action(cx.listener(|this, _: &ExpandAll, _, cx| this.expand_all(cx)))
        .on_action(cx.listener(|this, _: &CollapseAll, _, cx| this.collapse_all(cx)))
        .on_action(cx.listener(|this, _: &ToggleSectionCollapse, _, cx| this.toggle_current_section_collapse(cx)))
        .on_action(
            cx.listener(|this, _: &crate::manuscript::ChooseContent, window, cx| this.show(Kind::Content, window, cx)),
        )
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
            this.rebuild(None, true, cx);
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
            Kind::Content => Some((menu.kind, self.controls().menu(menu, cx))),
            Kind::Filters => Some((menu.kind, self.manuscript.filter_menu(menu, cx))),
            Kind::Details => Some((menu.kind, self.details_menu(menu, cx))),
            Kind::Options => Some((menu.kind, self.options_menu(menu, cx))),
            Kind::Heading(_) | Kind::Columns => None,
        });
        let foldable = self.foldable_section_ids();
        let has_sections = !self.manuscript.planning.filters.active() && !foldable.is_empty();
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
            content: self.controls().label(),
            level_switcher: self.controls().switcher(cx),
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
