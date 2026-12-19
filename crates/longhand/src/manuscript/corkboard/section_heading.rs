//! Expanded section headings (Parts, Acts, Chapters), group lane headings
//! (Status, POV, Thread), and the Unplaced divider on the corkboard.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::bubble::{BUBBLE_GAP, BUBBLE_PAD, BubbleFrame, bubble_colors, wrap_ancestors};
use super::dragging::{DraggedCard, LaneTarget, Mark};
use super::{Corkboard, PADDING};
use crate::binder::BinderRef;
use crate::manuscript::ItemRef;
use crate::manuscript::cards::words;
use crate::manuscript::controls;
use crate::manuscript::model::{Heading, SectionRow};
use crate::story::StoryEvent;

impl Corkboard {
    /// A section heading forming the top bar (or full collapsed bubble) of a
    /// rounded container wrapping its child cards or nested section bubbles.
    pub(super) fn render_section_heading(
        &self,
        sec_ix: usize,
        section: &SectionRow,
        frame: BubbleFrame,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (muted, primary, border_col, list_active, foreground, muted_bg, bg, radius) = {
            let theme = cx.theme();
            (
                theme.muted_foreground,
                theme.primary,
                theme.border,
                theme.list_active,
                theme.foreground,
                theme.muted,
                theme.background,
                theme.radius,
            )
        };
        let id = section.id.clone();
        let target = ItemRef::Section(id.clone());
        let selected = self.selected.as_ref() == Some(&target);
        let folded = !self.manuscript.planning.filters.active() && self.collapsed.contains(&id);
        let marked = self.dragging.drop.as_ref().is_some_and(|d| d.mark == Mark::Into(id.clone()));
        let top = section.depth == 0 && !section.holds_scenes;
        let is_tray = folded || self.section_is_tray(sec_ix);
        let (fill, stroke) = bubble_colors(is_tray, marked && (section.scenes > 0 || folded), false, cx);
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
                .min_w_0()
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
            .id(SharedString::from(format!("board-heading-row-{id}")))
            .group(group_name.clone())
            .px_1()
            .mx(px(-4.))
            .py_0p5()
            .gap_2()
            .items_center()
            .rounded_sm()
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
                    .border_1()
                    .border_color(border_col.opacity(0.65))
                    .bg(bg.opacity(0.7))
                    .cursor_pointer()
                    .text_color(muted)
                    .hover(move |s| s.text_color(foreground).bg(bg).border_color(primary.opacity(0.65)))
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
            .when(top, |row| {
                row.child(
                    div()
                        .flex_none()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .bg(muted_bg.opacity(0.75))
                        .text_xs()
                        .font_medium()
                        .text_color(muted)
                        .child(section.level_name.to_uppercase()),
                )
            })
            .child(title_el)
            .when(!section.threads.is_empty(), |el| {
                el.child(super::super::cards::thread_dots(&section.id, &section.threads, cx))
            })
            .child(
                h_flex()
                    .flex_none()
                    .items_center()
                    .gap_0p5()
                    .when(!selected, |row| row.invisible().group_hover(group_name.clone(), |s| s.visible()))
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
                    .child(controls::delete_button(
                        &format!("section-{}", section.id),
                        format!("Delete {}", section.title),
                        BinderRef::Section(section.id.clone()),
                        cx,
                    )),
            )
            .child(div().flex_1().min_w(px(8.)))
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
                    .when(!selected, |row| row.opacity(0.65).group_hover(group_name, |s| s.opacity(1.)))
                    .children(controls::section_add_button(&section.id, &section.child_levels, cx)),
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

        let synopsis_line = if let Some(input) = syn_input {
            Some(div().w_full().child(input).into_any_element())
        } else if !section.synopsis.is_empty() {
            let syn_target = target.clone();
            Some(
                div()
                    .id(SharedString::from(format!("board-sec-syn-{}", section.id)))
                    .w_full()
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

        let folded_hint = folded
            .then(|| self.render_folded_hint(sec_ix, section, usize::from(frame.ancestors), cx))
            .flatten();
        let has_hint = folded_hint.is_some();

        let bubble = v_flex()
            .w_full()
            .px(px(BUBBLE_PAD))
            .pt_2()
            .when(frame.closes_self, |b| {
                b.pb(px(if has_hint { BUBBLE_PAD } else { 8. }))
                    .rounded(radius)
                    .border_1()
                    .when(folded, |b| b.border_dashed())
            })
            .when(!frame.closes_self, |b| b.pb_2().rounded_t(radius).border_t_1().border_l_1().border_r_1())
            .border_color(stroke)
            .bg(fill)
            .gap_1p5()
            .child(heading_row)
            .children(synopsis_line)
            .children(controls::details(section, cx))
            .children(folded_hint);

        if frame.ancestors == 0 {
            div()
                .w_full()
                .px(px(PADDING))
                .when(frame.closes_self, |d| d.pb(px(BUBBLE_GAP)))
                .child(bubble)
                .into_any_element()
        } else {
            let inner = div()
                .w_full()
                .when(frame.closes_self && frame.closes_ancestors == 0, |d| d.pb(px(BUBBLE_GAP)))
                .child(bubble)
                .into_any_element();
            wrap_ancestors(inner, frame, cx)
        }
    }

    /// Heading for a horizontal group lane (`Status`, `POV`, `Thread`) in Grid mode.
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
