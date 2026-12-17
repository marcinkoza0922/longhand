//! Drawing the corkboard: the header, the chapters' headings and the cards.

use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::num::LossyFrom;

use super::dragging::{DraggedCard, Mark};
use super::{CONTEXT, Corkboard, GAP, PADDING, Row};
use crate::binder::BinderRef;
use crate::manuscript::FIELD_CONTEXT;
use crate::manuscript::cards::{thousands_of, thread_dots, words};
use crate::manuscript::controls;
use crate::manuscript::dropdown::Kind;
use crate::manuscript::model::{Heading, SceneRow};
use crate::story::StoryEvent;

const CARD_H: f32 = 164.;
const COMPACT_H: f32 = 118.;

impl Corkboard {
    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.rows.get(ix).cloned() {
            Some(Row::Heading(heading)) => v_flex()
                .w_full()
                .child(self.render_heading(ix, &heading, cx))
                .children(controls::details(&heading, cx))
                .into_any_element(),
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
                row.children(cards.into_iter().filter_map(|card| {
                    let scene = self.manuscript.scenes.get(card)?.clone();
                    Some(self.render_card(&scene, focused, cx))
                }))
                // So that the cards of a short row are as wide as the others.
                .children((0..blank).map(|_| div().flex_1()))
                .into_any_element()
            }
            Some(Row::Empty(section)) => self.render_empty(&section, cx),
            None => div().into_any_element(),
        }
    }

    /// A part's or a chapter's title, which opens it to read.
    fn render_heading(&self, ix: usize, heading: &Heading, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, lit) = (theme.muted_foreground, theme.drop_target);
        let into = heading.section.clone().filter(|_| heading.holds_scenes);
        let marked =
            into.is_some() && self.dragging.drop.as_ref().map(|d| &d.mark) == into.clone().map(Mark::Into).as_ref();
        let top = heading.depth == 0 && !heading.holds_scenes;
        h_flex()
            .w_full()
            .px(px(PADDING))
            .pt_3()
            .pb_2()
            .gap_3()
            .items_baseline()
            .when(marked && heading.scenes > 0, |this| this.bg(lit))
            .child(
                div()
                    .id(("board-heading", ix))
                    .debug_selector(|| format!("board-heading-{}", heading.title))
                    .min_w_0()
                    .truncate()
                    .font_semibold()
                    .map(|this| if top { this.text_lg() } else { this.text_base() })
                    .child(heading.title.clone())
                    .when_some(heading.section.clone(), |this, section| {
                        this.cursor_pointer()
                            .hover(|s| s.underline())
                            .tooltip(crate::keys::tip("Read it as one page"))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(StoryEvent::Open(BinderRef::Section(section.clone())));
                            }))
                    }),
            )
            .child(div().flex_none().text_xs().text_color(muted).child(words(heading.words)))
            .when_some(into, |this, section| {
                this.on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let moving = event.drag(cx).scene.clone();
                        this.drag_over_chapter(&moving, &section, cx);
                    }
                }))
            })
            .into_any_element()
    }

    /// Where the scenes of a chapter without any would be.
    fn render_empty(&self, section: &Slug, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let marked = self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Into(section.clone()));
        let into = section.clone();
        div()
            .w_full()
            .px(px(PADDING))
            .pb(px(GAP))
            .child(
                div()
                    .debug_selector(|| format!("board-empty-{section}"))
                    .w_full()
                    .py_3()
                    .rounded(theme.radius)
                    .border_1()
                    .border_dashed()
                    .border_color(theme.border)
                    .text_sm()
                    .text_center()
                    .text_color(theme.muted_foreground)
                    .when(marked, |this| this.bg(theme.drop_target))
                    .child("No scenes yet")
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
        let selected = self.selected.as_ref() == Some(&id);
        let editing = self.editing.as_ref().filter(|editing| editing.scene == id);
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
        let (clicked, over) = (id.clone(), id.clone());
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
                    .child(div().flex_none().w_full().truncate().text_sm().font_semibold().child(scene.label.clone()))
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
                let selected = this.selected.as_ref() == Some(&id);
                if event.click_count() == 1 && (selected || empty) {
                    cx.stop_propagation();
                    this.select(Some(id.clone()), cx);
                    this.edit_synopsis(window, cx);
                }
            }))
            .into_any_element()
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
        let header =
            controls::Header { width: self.width.get(), compact: Some(self.compact), legend: self.legend, popup };
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(header.render(&self.manuscript, &self.focus, cx))
            .child(Self::actions(board, cx))
    }
}
