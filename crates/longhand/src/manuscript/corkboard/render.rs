//! Drawing the corkboard: the header, section headings/cards and scene cards.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::num::LossyFrom;

use super::dragging::{DraggedCard, Mark};
use super::section_card::render_unplaced;
use super::{CONTEXT, CardItem, Corkboard, GAP, PADDING, PAGE, Row};
use crate::binder::BinderRef;
use crate::manuscript::FIELD_CONTEXT;
use crate::manuscript::cards::{thousands_of, thread_dots, words};
use crate::manuscript::controls;
use crate::manuscript::dropdown::{Host, Kind};
use crate::manuscript::model::{Filters, SceneRow};
use crate::manuscript::{
    ChooseCardDetails, ClearFilters, CollapseAll, EditSelected, ExpandAll, FilterScenes, GoToParent, ItemRef,
    MoveDown, MoveFirst, MoveLast, MoveLeft, MovePageDown, MovePageUp, MoveRight, MoveUp, OpenSelected, StopEditing,
    ToggleCompactCards, ToggleThreadLegend,
};
use crate::story::StoryEvent;

const CARD_H: f32 = 164.;
const COMPACT_H: f32 = 118.;

impl Corkboard {
    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.rows.get(ix).cloned() {
            Some(Row::SectionHeading(sec_ix)) => match self.manuscript.sections.get(sec_ix).cloned() {
                Some(section) => self.render_section_heading(ix, &section, cx),
                None => div().into_any_element(),
            },
            Some(Row::Unplaced(heading)) => render_unplaced(&heading, cx),
            // A gap may span chapters. Never land on the last card crossed
            // when the pointer is over the gap itself.
            Some(Row::Gap(gap)) => controls::gap(gap, cx)
                .on_drag_move(cx.listener(|this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) && this.dragging.drop.take().is_some() {
                        cx.notify();
                    }
                }))
                .into_any_element(),
            Some(Row::Cards(cards)) => {
                let focused = self.focus.is_focused(window);
                let row = h_flex().w_full().px(px(PADDING)).pb(px(GAP)).gap(px(GAP)).items_start();
                let blank = self.columns.saturating_sub(cards.len());
                row.children(cards.into_iter().filter_map(|card| match card {
                    CardItem::Scene(ix) => {
                        let scene = self.manuscript.scenes.get(ix)?.clone();
                        Some(self.render_card(&scene, focused, cx))
                    }
                    CardItem::Section(ix) => {
                        let section = self.manuscript.sections.get(ix)?.clone();
                        Some(self.render_section_card(&section, focused, cx))
                    }
                }))
                // So that the cards of a short row are as wide as the others.
                .children((0..blank).map(|_| div().flex_1()))
                .into_any_element()
            }
            Some(Row::Empty(section)) => self.render_empty(&section, cx),
            None => div().into_any_element(),
        }
    }

    /// Where the scenes of an expanded chapter without any would be.
    fn render_empty(&self, section: &Slug, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let marked = self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Into(section.clone()));
        let into = section.clone();
        let leaf = self
            .manuscript
            .section(section)
            .and_then(|s| s.child_levels.iter().find(|c| c.is_leaf).cloned());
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
                    .border_color(theme.border)
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .when(marked, |this| this.bg(theme.drop_target))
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
                            let moving = event.drag(cx).scene.clone();
                            this.drag_over_chapter(&moving, &into, cx);
                        }
                    })),
            )
            .into_any_element()
    }

    fn render_card(&self, scene: &SceneRow, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let details = self.render_details(scene, cx);
        let extra = f32::lossy_from(details.len()) * 24.;
        let theme = cx.theme();
        let (muted, radius) = (theme.muted_foreground, theme.radius);
        let id = scene.id().clone();
        let target = ItemRef::Scene(id.clone());
        let selected = self.selected.as_ref() == Some(&target);
        let editing = self.editing.as_ref().filter(|editing| editing.target == target);
        let mark = self.dragging.drop.as_ref().map(|drop| &drop.mark);
        let line = || {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(2.))
                .bg(theme.drag_border)
                .debug_selector(|| "board-drop-line".into())
        };
        let border = match (selected, focused || editing.is_some()) {
            (true, true) => theme.primary,
            (true, false) => theme.muted_foreground,
            (false, _) => theme.border,
        };
        let dragged = DraggedCard { scene: id.clone(), title: scene.label.clone().into() };
        let this = cx.entity().downgrade();
        let (clicked, over) = (target.clone(), id.clone());
        let group_name = SharedString::from(format!("scene-card-grp-{id}"));
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .when(mark == Some(&Mark::Before(id.clone())), |this| this.child(line().left(px(-GAP / 2. - 1.))))
            .when(mark == Some(&Mark::After(id.clone())), |this| this.child(line().right(px(-GAP / 2. - 1.))))
            .child(
                v_flex()
                    .id(SharedString::from(format!("card-{id}")))
                    .debug_selector(|| format!("card-{id}"))
                    .group(group_name.clone())
                    .map(|card| {
                        if self.compact && editing.is_none() {
                            card.h(px(COMPACT_H + extra)).p_2().gap_1()
                        } else {
                            card.h(px(CARD_H + extra)).p_3().gap_1p5()
                        }
                    })
                    .rounded(radius)
                    .border_1()
                    .border_color(border)
                    .bg(if selected {
                        theme.background.blend(theme.list_active.opacity(0.35))
                    } else {
                        theme.background
                    })
                    .shadow_sm()
                    .cursor_pointer()
                    .child(
                        h_flex()
                            .flex_none()
                            .w_full()
                            .items_center()
                            .gap_1()
                            .child(div().flex_1().min_w_0().truncate().text_sm().font_semibold().child(scene.label.clone()))
                            .child(
                                div()
                                    .flex_none()
                                    .when(!selected, |d| d.invisible().group_hover(group_name, |s| s.visible()))
                                    .child(controls::delete_button(
                                        &format!("scene-{id}"),
                                        format!("Delete {}", scene.label),
                                        BinderRef::Scene(id.clone()),
                                        cx,
                                    )),
                            ),
                    )
                    .child(match editing {
                        Some(editing) => div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .key_context(FIELD_CONTEXT)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(Textarea::new(&editing.input).h_full().aria_label("Synopsis"))
                            .into_any_element(),
                        None => self.render_synopsis(scene, muted, cx),
                    })
                    .children(details)
                    .child(render_foot(scene, muted, cx))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.focus.focus(window, cx);
                        this.select(Some(clicked.clone()), cx);
                        if event.click_count() == 2 {
                            this.open(cx);
                        }
                    }))
                    .on_drag(dragged, move |dragged, _, _, cx| {
                        this.update(cx, |this, cx| this.start_drag(&dragged.scene, cx)).ok(); // gone with its window
                        cx.new(|_| dragged.clone())
                    }),
            )
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                let pointer = event.event.position;
                if event.bounds.contains(&pointer) {
                    let moving = event.drag(cx).scene.clone();
                    this.drag_over_card(&moving, &over, pointer.x < event.bounds.center().x, cx);
                }
            }))
            .into_any_element()
    }

    /// The synopsis, which a click edits in place once the card is selected;
    /// a double-click opens the scene, as anywhere on the card.
    fn render_synopsis(&self, scene: &SceneRow, muted: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let id = scene.id().clone();
        let target = ItemRef::Scene(id.clone());
        let empty = scene.meta.synopsis.is_empty();
        let text = if empty { "Add a synopsis…".to_owned() } else { scene.meta.synopsis.clone() };
        div()
            .id(SharedString::from(format!("card-synopsis-{id}")))
            .debug_selector(|| format!("card-synopsis-{id}"))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .text_sm()
            .line_height(relative(1.35))
            .cursor_text()
            .when(empty, |this| this.text_color(muted))
            .child(if self.compact {
                div().w_full().truncate().child(text.replace('\n', " "))
            } else {
                div().line_clamp(if scene.pov.is_some() { 3 } else { 4 }).text_ellipsis().child(text)
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                let selected = this.selected.as_ref() == Some(&target);
                if event.click_count() == 1 && (selected || empty) {
                    cx.stop_propagation();
                    this.select(Some(target.clone()), cx);
                    this.edit_synopsis(window, cx);
                }
            }))
            .into_any_element()
    }

    fn actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.step_row(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.step_row(1, cx)))
            .on_action(cx.listener(|this, _: &MovePageUp, _, cx| this.step_row(-PAGE, cx)))
            .on_action(cx.listener(|this, _: &MovePageDown, _, cx| this.step_row(PAGE, cx)))
            .on_action(cx.listener(|this, _: &MoveFirst, _, cx| this.step(isize::MIN, cx)))
            .on_action(cx.listener(|this, _: &MoveLast, _, cx| this.step(isize::MAX, cx)))
            .on_action(cx.listener(|this, _: &OpenSelected, _, cx| this.open(cx)))
            .on_action(cx.listener(|this, _: &EditSelected, window, cx| this.edit_synopsis(window, cx)))
            .on_action(cx.listener(|this, _: &StopEditing, window, cx| {
                this.finish(cx);
                this.focus.focus(window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoToParent, _, cx| this.go_to_parent(cx)))
            .on_action(cx.listener(|this, _: &ExpandAll, _, cx| this.expand_all(cx)))
            .on_action(cx.listener(|this, _: &CollapseAll, _, cx| this.collapse_all(cx)))
            .on_action(cx.listener(|this, _: &FilterScenes, window, cx| this.show(Kind::Filters, window, cx)))
            .on_action(cx.listener(|this, _: &ChooseCardDetails, window, cx| this.show(Kind::Details, window, cx)))
            .on_action(cx.listener(|_, _: &ClearFilters, _, cx| cx.emit(StoryEvent::FilterScenes(Filters::default()))))
            .on_action(cx.listener(|this, _: &ToggleThreadLegend, _, cx| {
                this.legend = !this.legend;
                cx.emit(StoryEvent::StateChanged);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleCompactCards, _, cx| {
                this.compact = !this.compact;
                this.set_width(this.width.get(), cx);
                this.list.remeasure();
                this.scroll_to_selection();
                cx.emit(StoryEvent::StateChanged);
                cx.notify();
            }))
    }
}

/// Status, POV, threads and words, along the bottom of a card.
fn render_foot(scene: &SceneRow, muted: Hsla, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let count = match scene.meta.goal_words {
        Some(goal) => format!("{} / {}", crate::inspector::thousands(scene.words), thousands_of(goal)),
        None => words(scene.words),
    };
    let (track, fill) = (theme.border, theme.primary);
    v_flex()
        .flex_none()
        .w_full()
        .gap_1()
        .when_some(scene.pov.clone(), |foot, pov| {
            foot.child(
                div()
                    .id(SharedString::from(format!("card-pov-{}", scene.id())))
                    .w_full()
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .tooltip(crate::keys::tip(pov.clone()))
                    .child(pov),
            )
        })
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .text_xs()
                .text_color(muted)
                .child(div().flex_none().child(scene.meta.status.label()))
                .child(h_flex().flex_1().min_w_0().overflow_hidden().child(thread_dots(scene.id(), &scene.threads, cx)))
                .child(div().flex_none().child(count)),
        )
        .child(div().w_full().h(px(3.)).rounded_full().when_some(scene.progress(), |bar, done| {
            bar.bg(track).child(div().h_full().rounded_full().w(relative(done)).bg(fill))
        }))
        .into_any_element()
}

impl Render for Corkboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, drawn) = (cx.entity().downgrade(), self.width.clone());
        let measure = canvas(
            move |bounds, _, cx| {
                // How many cards fit is known once it is laid out: the next
                // frame has them in their rows.
                let width = bounds.size.width;
                if drawn.replace(width) != width {
                    cx.defer(move |cx| {
                        this.update(cx, |this, cx| {
                            this.set_width(width, cx);
                            cx.notify();
                        })
                        .ok(); // gone with its window
                    });
                }
            },
            |_, (), _, _| (),
        );
        let board = div()
            .id("corkboard")
            .debug_selector(|| "corkboard".into())
            .track_focus(&self.focus)
            .when(self.editing.is_none(), |this| this.key_context(CONTEXT))
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(measure.absolute().size_full())
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<DraggedCard>, _, cx| this.follow_drag(event, cx)))
            .on_drop(cx.listener(|this, card: &DraggedCard, _, cx| this.drop_card(card, cx)))
            .child(list(self.list.clone(), cx.processor(Self::render_row)).size_full().pt_1())
            .vertical_scrollbar(&self.list);
        let popup = self.dropdown.as_ref().and_then(|menu| match menu.kind {
            Kind::Filters => Some((menu.kind, self.manuscript.filter_menu(menu, cx))),
            Kind::Details => Some((menu.kind, self.details_menu(menu, cx))),
            Kind::Heading(_) | Kind::Columns => None,
        });
        let has_sections = !self.manuscript.sections.is_empty();
        let any_collapsed = has_sections && self.manuscript.sections.iter().any(|s| self.collapsed.contains(&s.id));
        let any_expanded = has_sections && self.manuscript.sections.iter().any(|s| !self.collapsed.contains(&s.id));
        let header = controls::Header {
            width: self.width.get(),
            compact: Some(self.compact),
            legend: self.legend,
            has_sections,
            any_collapsed,
            any_expanded,
            popup,
        };
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(header.render(&self.manuscript, &self.focus, cx))
            .child(Self::actions(board, cx))
    }
}
