//! Drawing the corkboard shell: the desk surface, display options trigger,
//! row dispatcher, action handlers, and layout switcher.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::dragging::DraggedCard;
use super::options::{CardSize, ColorBy, GroupBy, LayoutMode};
use super::{CONTEXT, CardItem, Corkboard, GAP, PADDING, PAGE, Row};
use crate::manuscript::controls;
use crate::manuscript::overview::{Choice, PlanningView as _};
use crate::manuscript::dropdown::{Host, Kind};
use crate::manuscript::model::Filters;
use crate::manuscript::{
    CardSizeDown, CardSizeUp, ChooseCardDetails, ClearFilters, CycleColorBy, EditSelected, EditTitle,
    FilterScenes, GoToParent, ItemRef, MoveDown, MoveFirst, MoveLast, MoveLeft, MovePageDown, MovePageUp,
    MoveRight, MoveUp, OpenSelected, SelectAllCards, StopEditing, ToggleColumnsMode,
    ToggleCompactCards, ToggleThreadLegend,
};
use crate::story::StoryEvent;

impl Corkboard {
    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.rows.get(ix).cloned() {
            Some(Row::LaneHeading { title, count, words, accent, target }) => {
                self.render_lane_heading(&title, count, words, accent, target, cx)
            }
            Some(Row::Gap(gap)) => controls::gap(gap, cx).into_any_element(),
            Some(Row::Cards(cards)) => {
                let focused = self.focus.is_focused(window);
                let blank = self.columns.saturating_sub(cards.len());
                let track = self.dragging.scrolling.is_some() && self.group_by == GroupBy::Structure;
                h_flex()
                    .when(track, |row| {
                        let hit = self.dragging.hit.clone();
                        let pointer = self.dragging.pointer;
                        let targets: Vec<_> = cards.iter().filter_map(|card| self.card_ref(card)).collect();
                        row.on_children_prepainted(move |bounds, window, _| {
                            if !window.content_mask().bounds.contains(&pointer) {
                                return;
                            }
                            for (card, bounds) in targets.iter().zip(bounds) {
                                if bounds.contains(&pointer) {
                                    hit.set(Some((card.clone(), pointer.x < bounds.center().x)));
                                }
                            }
                        })
                    })
                    .w_full()
                    .when(self.reflow.moving(), |row| row.w(self.reflow.width))
                    .px(px(PADDING))
                    .pb(px(GAP))
                    .gap(px(GAP))
                    .items_stretch()
                    .children(cards.into_iter().enumerate().filter_map(|(column, card)| match card {
                        CardItem::Document(ix) => {
                            let scene = self.manuscript.scenes.get(ix)?.clone();
                            Some(self.reflow.card(SharedString::from(format!("moving-{column}-scene-{}", scene.id())),
                                self.render_card(&scene, focused, cx)))
                        }
                        CardItem::Section(ix) => {
                            let section = self.manuscript.sections.get(ix)?.clone();
                            Some(self.reflow.card(SharedString::from(format!("moving-{column}-section-{}", section.id)),
                                self.render_section_card(&section, focused, cx)))
                        }
                    }))
                    .children((0..blank).map(|_| div().flex_1()))
                    .into_any_element()
            }
            None => div().into_any_element(),
        }
    }

    fn view_options_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.color_by != ColorBy::None
            || self.group_by != GroupBy::Structure
            || self.layout != LayoutMode::Grid
            || self.size != CardSize::Medium
            || self.legend;
        let tooltip = crate::keys::tooltip("Card size, metadata, color, grouping and layout", &ChooseCardDetails, cx);
        let open = self.dropdown.as_ref().is_some_and(|menu| menu.kind == Kind::Options);
        controls::display_button("corkboard-display", tooltip, active || open, cx)
    }

    fn actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &crate::workspace::FocusBinder, _, cx| {
            if this.selected_documents.len() > 1 {
                this.selected_documents.clear();
                if let Some(ItemRef::Document(id)) = &this.selected {
                    this.selected_documents.insert(id.clone());
                }
                cx.notify();
            } else {
                cx.propagate();
            }
        }))
        .on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.arrow(true, -1, cx)))
        .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.arrow(true, 1, cx)))
        .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.arrow(false, -1, cx)))
        .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.arrow(false, 1, cx)))
        .on_action(cx.listener(|this, _: &MovePageUp, _, cx| this.arrow(false, -PAGE, cx)))
        .on_action(cx.listener(|this, _: &MovePageDown, _, cx| this.arrow(false, PAGE, cx)))
        .on_action(cx.listener(|this, _: &MoveFirst, _, cx| this.step(isize::MIN, cx)))
        .on_action(cx.listener(|this, _: &MoveLast, _, cx| this.step(isize::MAX, cx)))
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
        .on_action(
            cx.listener(|this, _: &crate::manuscript::ChooseContent, _, cx| {
                let field = if this.overview.titles_only() { "synopsis" } else { "titles" };
                this.choose(Choice::Text(field.into()), cx);
            }),
        )
        .on_action(cx.listener(|this, _: &FilterScenes, window, cx| this.first_filter.focus(window, cx)))
        .on_action(cx.listener(|this, _: &crate::manuscript::ToggleUnplaced, _, cx| this.toggle_unplaced(cx)))
        .on_action(cx.listener(|this, _: &ChooseCardDetails, window, cx| this.show(Kind::Options, window, cx)))
        .on_action(cx.listener(|_, _: &ClearFilters, _, cx| cx.emit(StoryEvent::FilterDocuments(Filters::default()))))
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
        if let Some(menu) = &mut self.dropdown {
            menu.viewport = window.viewport_size();
        }
        let frame = self.reflow;
        if frame.managed() && self.width.replace(frame.width) != frame.width {
            self.set_width(frame.width, cx);
        }
        self.sample_insertion(window, cx);
        let (this, drawn) = (cx.entity().downgrade(), self.width.clone());
        let measure = canvas(
            move |bounds, _, cx| {
                let width = bounds.size.width;
                if !frame.managed() && drawn.replace(width) != width {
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
        self.dragging.hit.take();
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
            // The first click can open a field and resize its card. Catch the second
            // anywhere on the board before the new field or another card takes it.
            .when(self.editing.is_some(), |board| {
                board.capture_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    if let Some(edit) = &mut this.editing
                        && std::mem::take(&mut edit.first_pointer_down)
                        && event.button == MouseButton::Left && event.click_count == 2
                        && let ItemRef::Section(id) = edit.target.clone()
                    {
                        cx.stop_propagation();
                        this.focus.focus(window, cx);
                        this.drill_into(&id, cx);
                    }
                }))
            })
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
            Kind::Content => None,
            Kind::Field(_) => None,
            Kind::Options => Some((menu.kind, self.options_menu(menu, cx))),
            Kind::Heading(_) | Kind::Columns | Kind::Lanes => None,
        });
        let header = controls::Header {
            frame: self.reflow,
            unplaced: self.unplaced,
            width: self.width.get(),
            has_columns: false,
            offer_table: false,
            legend: self.legend,
            has_sections: false,
            any_collapsed: false,
            any_expanded: false,
            popup,
            view_options: Some(self.view_options_button(cx)),
            content: controls::Content::Synopses(!self.overview.titles_only()),
            filters: self.manuscript.filter_controls(controls::FilterScope::planning(self.unplaced), &self.first_filter, self.dropdown.as_ref(), cx),
        };
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.reflow.bar(header.render(&self.manuscript, &self.focus, cx)))
            .children(self.render_selection_bar(cx))
            .child(Self::actions(board, cx))
    }
}
