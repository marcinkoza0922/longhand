//! Expanded section headings (Parts, Acts, Chapters), group lane headings
//! (Status, POV, Thread), and the Unplaced divider on the corkboard.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::dragging::{DraggedCard, LaneTarget, Mark};
use super::{Corkboard, PADDING};
use crate::binder::BinderRef;
use crate::manuscript::ItemRef;
use crate::manuscript::cards::words;
use crate::manuscript::controls;
use crate::manuscript::model::{Heading, SectionRow};
use crate::story::StoryEvent;

impl Corkboard {
    pub(super) fn render_section_heading(&self, sec_ix: usize, section: &SectionRow, cx: &mut Context<Self>) -> AnyElement {
        let (muted, list_active, foreground, bg) = {
            let theme = cx.theme();
            (theme.muted_foreground, theme.list_active, theme.foreground, theme.background)
        };
        let id = section.id.clone();
        let target = ItemRef::Section(id.clone());
        let selected = self.selected.as_ref() == Some(&target);
        let folded = !self.manuscript.planning.filters.active() && self.collapsed.contains(&id);
        let marked = self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Into(id.clone()));
        let top = section.depth == 0 && !section.holds_scenes;
        let group_name = SharedString::from(format!("board-sec-{id}"));
        let (toggle_id, select_target, drill_id, read_id) = (id.clone(), target.clone(), id.clone(), id.clone());
        let editing = self.editing.as_ref().filter(|e| e.target == target);
        let title_input = editing.and_then(|e| e.render_title(cx));
        let syn_input = editing.and_then(|e| e.render_synopsis(Some(px(64.)), cx));
        let board = cx.entity().downgrade();
        let sec_for_menu = section.clone();
        let drop_id = id.clone();

        let title_el = match title_input {
            Some(input) => input,
            None => div()
                .id(SharedString::from(format!("board-heading-{id}")))
                .debug_selector(|| format!("board-heading-{}", section.title))
                .flex_1()
                .min_w(px(64.))
                .truncate()
                .font_semibold()
                .cursor_pointer()
                .map(|this| if top { this.text_base() } else { this.text_sm() })
                .child(section.title.clone())
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.focus.focus(window, cx);
                    if event.click_count() == 2 {
                        cx.emit(StoryEvent::ScopeSection(Some(drill_id.clone())));
                    } else if this.selected.as_ref() == Some(&select_target) {
                        this.edit_title(window, cx);
                    } else {
                        this.select(Some(select_target.clone()), cx);
                    }
                }))
                .into_any_element(),
        };

        let heading_row = h_flex()
            .relative()
            .id(SharedString::from(format!("board-heading-row-{id}")))
            .group(group_name.clone())
            .px_1()
            .mx(px(-4.))
            .py_0p5()
            .gap_2()
            .items_center()
            .rounded_sm()
            .when(marked, |row| row.bg(cx.theme().drop_target))
            .when(selected && !marked, |this| this.bg(list_active.opacity(0.38)))
            .child(
                div()
                    .id(SharedString::from(format!("board-toggle-{toggle_id}")))
                    .debug_selector(move || format!("board-toggle-{toggle_id}"))
                    .flex_none()
                    .w(px(22.))
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .cursor_pointer()
                    .text_color(muted)
                    .hover(move |s| s.text_color(foreground).bg(bg))
                    .tooltip(crate::keys::tip(if folded {
                        format!("Expand {}", section.title)
                    } else {
                        format!("Collapse {}", section.title)
                    }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_collapsed(&id, cx);
                    }))
                    .child(Icon::new(if folded { IconName::ChevronRight } else { IconName::ChevronDown }).xsmall()),
            )
            .child(title_el)
            .when(self.show_metadata && !section.threads.is_empty(), |el| {
                el.child(super::super::cards::thread_dots(&section.id, &section.threads, cx))
            })
            .child(
                h_flex()
                    .flex_none()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .text_color(muted)
                    .child(section.child_summary.clone())
                    .child("·")
                    .child(words(section.words)),
            )
            .child(
                h_flex()
                    .flex_none()
                    .items_center()
                    .when(!selected, |row| row.opacity(0.65).group_hover(group_name.clone(), |s| s.opacity(1.)))
                    .children(controls::section_add_button(&section.id, &section.child_levels, cx)),
            )
            .child(
                h_flex()
                    .absolute()
                    .right_6()
                    .top_0()
                    .bottom_0()
                    .px_1()
                    .rounded_sm()
                    .bg(crate::theme::page_colors(cx).desk)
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
                                    .tooltip("Open in Continuous draft")
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.stop_propagation();
                                        cx.emit(StoryEvent::Open(BinderRef::Section(read_id.clone())));
                                    })),
                            ),
                    )
                    .child(controls::delete_button(
                        &format!("section-{}", section.id),
                        format!("Delete {}", section.title),
                        BinderRef::Section(section.id.clone()),
                        cx,
                    )),
            )
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                if event.bounds.contains(&event.event.position) {
                    let drag = event.drag(cx).kind.clone();
                    this.drag_over_chapter(&drag, &drop_id, cx);
                }
            }))
            .context_menu(move |menu, _, cx| {
                if let Some(b) = board.upgrade() {
                    b.read(cx).section_context_menu(&sec_for_menu, menu, board.clone())
                } else {
                    menu
                }
            });

        let folded_hint = folded.then(|| self.render_folded_hint(sec_ix, section, cx)).flatten();
        v_flex()
            .w_full()
            .px(px(PADDING))
            .py_1()
            .child(heading_row)
            .children(syn_input)
            .children(folded_hint)
            .into_any_element()
    }

    pub(super) fn render_lane_heading(
        &self,
        title: &str,
        count: usize,
        word_count: usize,
        accent: Option<Hsla>,
        target: Option<LaneTarget>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let marked = target
            .as_ref()
            .is_some_and(|t| self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Lane(t.clone())));
        let count_label = if count == 1 { "1 scene".to_owned() } else { format!("{count} scenes") };
        h_flex()
            .w_full()
            .px(px(PADDING))
            .pt_3()
            .pb_1p5()
            .gap_2()
            .items_center()
            .when(marked, |row| row.bg(theme.drop_target))
            .when_some(accent, |row, color| row.child(div().flex_none().size(px(9.)).rounded_full().bg(color)))
            .child(div().flex_none().text_sm().font_semibold().child(title.to_owned()))
            .child(div().flex_1().h(px(1.)).bg(theme.border.opacity(0.6)))
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("{count_label} · {}", words(word_count))),
            )
            .when_some(target, |row, target| {
                row.on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let drag = event.drag(cx).kind.clone();
                        this.drag_over_lane(&drag, target.clone(), cx);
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
        .pb_1p5()
        .gap_2()
        .items_center()
        .child(div().flex_none().font_semibold().text_sm().child(heading.title.clone()))
        .child(div().flex_1().h(px(1.)).bg(theme.border.opacity(0.5)))
        .child(div().flex_none().text_xs().text_color(theme.muted_foreground).child(words(heading.words)))
        .into_any_element()
}
