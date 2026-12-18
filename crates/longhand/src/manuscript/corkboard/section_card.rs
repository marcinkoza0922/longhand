//! Rendering container sections on the corkboard: as expanded headings over
//! their children, or as collapsed index cards in the grid.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::dragging::{DraggedCard, Mark};
use super::{Corkboard, PADDING};
use crate::binder::BinderRef;
use crate::manuscript::{FIELD_CONTEXT, ItemRef};
use crate::manuscript::cards::words;
use crate::manuscript::controls;
use crate::manuscript::model::{Heading, SectionRow};
use crate::story::StoryEvent;

const CARD_H: f32 = 164.;
const COMPACT_H: f32 = 118.;

impl Corkboard {
    pub(super) fn toggle_collapsed(&mut self, id: &longhand_core::Slug, cx: &mut Context<Self>) {
        self.finish(cx);
        if !self.collapsed.remove(id) {
            self.collapsed.insert(id.clone());
        }
        let place = self.selected_visible_index();
        self.rebuild(place, false, cx);
        cx.emit(StoryEvent::StateChanged);
    }

    pub(super) fn expand_all(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        let mut changed = false;
        for sec in &self.manuscript.sections {
            changed |= self.collapsed.remove(&sec.id);
        }
        if changed {
            let place = self.selected_visible_index();
            self.rebuild(place, false, cx);
            cx.emit(StoryEvent::StateChanged);
        }
    }

    pub(super) fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.finish(cx);
        let mut changed = false;
        for sec in &self.manuscript.sections {
            changed |= self.collapsed.insert(sec.id.clone());
        }
        if changed {
            let place = self.selected_visible_index();
            self.rebuild(place, false, cx);
            cx.emit(StoryEvent::StateChanged);
        }
    }

    pub(super) fn go_to_parent(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.manuscript.parent_crumb() {
            cx.emit(StoryEvent::ScopeSection(parent.section.clone()));
        }
    }

    /// An expanded section heading over its children, with collapse, drill-down,
    /// read, add-child, delete, and editable synopsis.
    pub(super) fn render_section_heading(&self, ix: usize, section: &SectionRow, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, lit) = (theme.muted_foreground, theme.drop_target);
        let id = section.id.clone();
        let target = ItemRef::Section(id.clone());
        let selected = self.selected.as_ref() == Some(&target);
        let into = section.holds_scenes.then(|| id.clone());
        let marked =
            into.is_some() && self.dragging.drop.as_ref().map(|d| &d.mark) == into.clone().map(Mark::Into).as_ref();
        let top = section.depth == 0 && !section.holds_scenes;
        let group_name = SharedString::from(format!("board-sec-{id}"));
        let toggle_id = id.clone();
        let select_target = target.clone();
        let drill_id = id.clone();
        let read_id = id.clone();
        let editing = self.editing.as_ref().filter(|e| e.target == target);

        let heading_row = h_flex()
            .id(("board-heading-row", ix))
            .group(group_name.clone())
            .w_full()
            .px(px(PADDING))
            .pt_3()
            .pb_1p5()
            .gap_2()
            .items_center()
            .when(marked && section.scenes > 0, |this| this.bg(lit))
            .when(selected && !marked, |this| this.bg(theme.list_active.opacity(0.4)))
            .child(
                div()
                    .id(SharedString::from(format!("board-toggle-{toggle_id}")))
                    .debug_selector(move || format!("board-toggle-{toggle_id}"))
                    .flex_none()
                    .w(px(20.))
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_color(muted)
                    .hover(|s| s.text_color(theme.foreground).bg(theme.list_hover))
                    .tooltip(crate::keys::tip(format!("Collapse {}", section.title)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_collapsed(&id, cx);
                    }))
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            )
            .child(
                div()
                    .id(("board-heading", ix))
                    .debug_selector(|| format!("board-heading-{}", section.title))
                    .min_w_0()
                    .truncate()
                    .font_semibold()
                    .cursor_pointer()
                    .map(|this| if top { this.text_lg() } else { this.text_base() })
                    .child(section.title.clone())
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.focus.focus(window, cx);
                        this.select(Some(select_target.clone()), cx);
                        if event.click_count() == 2 {
                            cx.emit(StoryEvent::ScopeSection(Some(drill_id.clone())));
                        }
                    })),
            )
            .child(div().flex_none().text_xs().text_color(muted).child(section.child_summary.clone()))
            .child(div().flex_none().text_xs().text_color(muted).child("·"))
            .child(div().flex_none().text_xs().text_color(muted).child(words(section.words)))
            .when(!section.threads.is_empty(), |el| {
                el.child(super::super::cards::thread_dots(&section.id, &section.threads, cx))
            })
            .child(
                h_flex()
                    .flex_none()
                    .items_center()
                    .gap_0p5()
                    .when(!selected, |row| row.invisible().group_hover(group_name, |s| s.visible()))
                    .child(controls::drill_button(&section.id, &section.title, cx))
                    .child(
                        div()
                            .id(SharedString::from(format!("board-read-{}", section.id)))
                            .flex_none()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                Button::new(SharedString::from(format!("board-read-btn-{}", section.id)))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::BookOpen)
                                    .tooltip("Read as one page")
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.stop_propagation();
                                        cx.emit(StoryEvent::Open(BinderRef::Section(read_id.clone())));
                                    })),
                            ),
                    )
                    .children(controls::section_add_button(&section.id, &section.child_levels, cx))
                    .child(controls::delete_button(
                        &format!("section-{}", section.id),
                        format!("Delete {}", section.title),
                        BinderRef::Section(section.id.clone()),
                        cx,
                    )),
            )
            .when_some(into, |this, sec_id| {
                this.on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let moving = event.drag(cx).scene.clone();
                        this.drag_over_chapter(&moving, &sec_id, cx);
                    }
                }))
            });

        let synopsis_line = if let Some(editing) = editing {
            Some(
                div()
                    .px(px(PADDING))
                    .pb_1()
                    .w_full()
                    .key_context(FIELD_CONTEXT)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(Textarea::new(&editing.input).h(px(64.)).aria_label("Synopsis"))
                    .into_any_element(),
            )
        } else if !section.synopsis.is_empty() {
            let syn_target = target.clone();
            Some(
                div()
                    .id(SharedString::from(format!("board-sec-syn-{}", section.id)))
                    .px(px(PADDING))
                    .pb_1()
                    .text_xs()
                    .text_color(muted)
                    .truncate()
                    .cursor_text()
                    .child(section.synopsis.replace('\n', " "))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select(Some(syn_target.clone()), cx);
                        this.edit_synopsis(window, cx);
                    }))
                    .into_any_element(),
            )
        } else {
            None
        };

        v_flex()
            .w_full()
            .child(heading_row)
            .children(synopsis_line)
            .children(controls::details(section, cx))
            .into_any_element()
    }

    /// A collapsed container section shown as an index card in the grid.
    pub(super) fn render_section_card(&self, section: &SectionRow, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, radius) = (theme.muted_foreground, theme.radius);
        let id = section.id.clone();
        let target = ItemRef::Section(id.clone());
        let selected = self.selected.as_ref() == Some(&target);
        let editing = self.editing.as_ref().filter(|e| e.target == target);
        let into = section.holds_scenes.then(|| id.clone());
        let marked =
            into.is_some() && self.dragging.drop.as_ref().map(|d| &d.mark) == into.clone().map(Mark::Into).as_ref();
        let border = match (selected, focused || editing.is_some()) {
            (true, true) => theme.primary,
            (true, false) => theme.muted_foreground,
            (false, _) => theme.border,
        };
        let group_name = SharedString::from(format!("sec-card-grp-{id}"));
        let toggle_id = id.clone();
        let clicked_target = target.clone();
        let drill_id = id.clone();
        let syn_target = target.clone();
        let empty = section.synopsis.is_empty();
        let syn_text = if empty { "Add a synopsis…".to_owned() } else { section.synopsis.clone() };

        let card_body = match editing {
            Some(editing) => div()
                .flex_1()
                .min_h_0()
                .w_full()
                .key_context(FIELD_CONTEXT)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(Textarea::new(&editing.input).h_full().aria_label("Synopsis"))
                .into_any_element(),
            None => div()
                .id(SharedString::from(format!("card-synopsis-section-{id}")))
                .debug_selector(|| format!("card-synopsis-section-{id}"))
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .text_sm()
                .line_height(relative(1.35))
                .cursor_text()
                .when(empty, |this| this.text_color(muted))
                .child(if self.compact {
                    div().w_full().truncate().child(syn_text.replace('\n', " "))
                } else {
                    div().line_clamp(3).text_ellipsis().child(syn_text)
                })
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    let is_selected = this.selected.as_ref() == Some(&syn_target);
                    if event.click_count() == 1 && (is_selected || empty) {
                        cx.stop_propagation();
                        this.select(Some(syn_target.clone()), cx);
                        this.edit_synopsis(window, cx);
                    }
                }))
                .into_any_element(),
        };

        div()
            .relative()
            .flex_1()
            .min_w_0()
            .child(
                v_flex()
                    .id(SharedString::from(format!("card-section-{id}")))
                    .debug_selector(|| format!("card-section-{id}"))
                    .group(group_name.clone())
                    .map(|card| {
                        if self.compact && editing.is_none() {
                            card.h(px(COMPACT_H)).p_2().gap_1()
                        } else {
                            card.h(px(CARD_H)).p_3().gap_1p5()
                        }
                    })
                    .rounded(radius)
                    .border_1()
                    .border_t_2()
                    .border_color(if marked { theme.primary } else { border })
                    .bg(if marked {
                        theme.drop_target
                    } else if selected {
                        theme.background.blend(theme.list_active.opacity(0.35))
                    } else {
                        theme.background.blend(theme.muted.opacity(0.2))
                    })
                    .shadow_sm()
                    .cursor_pointer()
                    .child(
                        h_flex()
                            .flex_none()
                            .w_full()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .id(SharedString::from(format!("board-toggle-{toggle_id}")))
                                    .debug_selector(move || format!("board-toggle-{toggle_id}"))
                                    .flex_none()
                                    .w(px(18.))
                                    .h(px(18.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_sm()
                                    .text_color(muted)
                                    .hover(|s| s.text_color(theme.foreground).bg(theme.list_hover))
                                    .tooltip(crate::keys::tip(format!("Expand {}", section.title)))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.toggle_collapsed(&id, cx);
                                    }))
                                    .child(Icon::new(IconName::ChevronRight).xsmall()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .font_semibold()
                                    .child(section.title.clone()),
                            )
                            .child(
                                h_flex()
                                    .flex_none()
                                    .items_center()
                                    .gap_0p5()
                                    .when(!selected, |r| r.invisible().group_hover(group_name, |s| s.visible()))
                                    .children(controls::section_add_button(&section.id, &section.child_levels, cx))
                                    .child(controls::delete_button(
                                        &format!("section-{}", section.id),
                                        format!("Delete {}", section.title),
                                        BinderRef::Section(section.id.clone()),
                                        cx,
                                    )),
                            ),
                    )
                    .child(card_body)
                    .child(
                        h_flex()
                            .flex_none()
                            .w_full()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_color(muted)
                            .child(div().flex_none().child(section.level_name.clone()))
                            .child(div().flex_1().min_w_0().truncate().child(section.child_summary.clone()))
                            .child(div().flex_none().child(words(section.words)))
                            .child(controls::drill_button(&section.id, &section.title, cx)),
                    )
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.focus.focus(window, cx);
                        this.select(Some(clicked_target.clone()), cx);
                        if event.click_count() == 2 {
                            cx.emit(StoryEvent::ScopeSection(Some(drill_id.clone())));
                        }
                    })),
            )
            .when_some(into, |this, sec_id| {
                this.on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let moving = event.drag(cx).scene.clone();
                        this.drag_over_chapter(&moving, &sec_id, cx);
                    }
                }))
            })
            .into_any_element()
    }
}

pub(super) fn render_unplaced(heading: &Heading, cx: &App) -> AnyElement {
    let theme = cx.theme();
    h_flex()
        .w_full()
        .px(px(PADDING))
        .pt_3()
        .pb_2()
        .gap_3()
        .items_baseline()
        .child(div().min_w_0().truncate().font_semibold().text_base().child(heading.title.clone()))
        .child(div().flex_none().text_xs().text_color(theme.muted_foreground).child(words(heading.words)))
        .into_any_element()
}
