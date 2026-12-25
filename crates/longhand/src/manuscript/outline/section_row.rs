//! Drawing a container section row in the outline: disclosure chevron,
//! indentation, drill-down/read/add/delete actions, inline synopsis and word count.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;

use super::super::ItemRef;
use super::super::model::SectionRow;
use super::{Column, OutlineView};
use crate::binder::BinderRef;
use crate::manuscript::controls;
use crate::story::StoryEvent;

const ROW_H: f32 = 30.;
const INDENT: f32 = 16.;

impl OutlineView {
    pub(super) fn render_section(&self, section: &SectionRow, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let target = ItemRef::Section(section.id.clone());
        let selected = self.selected.as_ref() == Some(&target);
        let divider = theme.muted_foreground.opacity(0.35);
        let (border, hover, active, ring, muted, bg) =
            (theme.border, theme.list_hover, theme.list_active, theme.primary, theme.muted_foreground, theme.background);
        let id = section.id.clone();
        let group_name = SharedString::from(format!("outline-sec-{id}"));
        let collapsed = self.is_collapsed(&id);
        let indent = px(f32::lossy_from(section.depth) * INDENT);
        let tint = theme.muted.opacity(if section.depth == 0 { 0.45 } else { 0.25 });
        h_flex()
            .id(SharedString::from(format!("outline-section-{id}")))
            .debug_selector(|| format!("outline-section-{id}"))
            .group(group_name.clone())
            .w_full()
            .min_h(px(ROW_H + 2.))
            .border_b_1()
            .border_color(border)
            .text_sm()
            .bg(if selected { active } else { tint })
            .when(!selected, |this| this.hover(|s| s.bg(hover)))
            .child(self.cells(divider, |column| {
                let id = section.id.clone();
                let target = ItemRef::Section(id.clone());
                let here = selected && self.column == column;
                let editing = self.editing.as_ref().filter(|e| here && e.target == target && e.column == column);
                let key = column.key(&self.manuscript);
                let row_bg = if selected { active } else { bg };
                self.cell(column)
                    .id(SharedString::from(format!("sec-{id}-{key}")))
                    .border_1()
                    .border_color(if here && focused { ring } else { transparent_black() })
                    .rounded_sm()
                    .cursor_pointer()
                    .child(match editing {
                        Some(editing) => editing.render(column.label(&self.manuscript), cx),
                        None => self.render_section_cell(section, column, collapsed, selected, indent, &group_name, muted, row_bg, cx),
                    })
                    .when(editing.is_none(), |this| {
                        this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            this.focus.focus(window, cx);
                            this.finish(cx);
                            let was_here = this.selected.as_ref() == Some(&target) && this.column == column;
                            this.column = column;
                            this.select(Some(target.clone()), cx);
                            let twice = event.click_count() == 2;
                            match column {
                                Column::Title if twice => cx.emit(StoryEvent::ScopeSection(Some(id.clone()))),
                                Column::Synopsis if was_here || twice => this.edit_cell(window, cx),
                                Column::Title
                                | Column::Synopsis
                                | Column::Status
                                | Column::Pov
                                | Column::Goal
                                | Column::Words
                                | Column::Time
                                | Column::Threads
                                | Column::Location
                                | Column::Author => {}
                            }
                        }))
                    })
            }))
            .into_any_element()
    }

    #[expect(clippy::too_many_arguments, reason = "cell rendering needs section, column, toggle, selection, indent, hover group, colors, and context")]
    fn render_section_cell(
        &self,
        section: &SectionRow,
        column: Column,
        collapsed: bool,
        selected: bool,
        indent: Pixels,
        group_name: &SharedString,
        muted: Hsla,
        row_bg: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = section.id.clone();
        match column {
            Column::Title => {
                let toggle_id = id.clone();
                let read_id = id.clone();
                let chevron = if collapsed { IconName::ChevronRight } else { IconName::ChevronDown };
                let actions = h_flex()
                    .absolute()
                    .right_0()
                    .top_0()
                    .bottom_0()
                    .pl_1()
                    .bg(row_bg)
                    .items_center()
                    .gap_0p5()
                    .when(!selected, |row| row.invisible().group_hover(group_name.clone(), |s| s.visible()))
                    .child(controls::drill_button(&id, &section.title, cx))
                    .child(
                        div()
                            .id(SharedString::from(format!("read-sec-{id}")))
                            .debug_selector(|| format!("read-sec-{id}"))
                            .flex_none()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                Button::new(SharedString::from(format!("read-btn-{id}")))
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
                    .children(controls::section_add_button(&id, &section.child_levels, cx))
                    .child(controls::delete_button(
                        &format!("section-{id}"),
                        format!("Delete {}", section.title),
                        BinderRef::Section(id.clone()),
                        cx,
                    ));
                h_flex()
                    .relative()
                    .w_full()
                    .min_w_0()
                    .pl(indent)
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id(SharedString::from(format!("outline-toggle-{toggle_id}")))
                            .debug_selector(move || format!("outline-toggle-{toggle_id}"))
                            .flex_none()
                            .w(px(18.))
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .text_color(muted)
                            .hover(|s| s.text_color(cx.theme().foreground))
                            .tooltip(crate::keys::tip(if collapsed {
                                format!("Expand {}", section.title)
                            } else {
                                format!("Collapse {}", section.title)
                            }))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_collapsed(&id, cx);
                            }))
                            .child(Icon::new(chevron).xsmall()),
                    )
                    .child(
                        div()
                            .debug_selector(|| format!("outline-heading-{}", section.title))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_semibold()
                            .child(section.title.clone()),
                    )
                    .child(actions)
                    .into_any_element()
            }
            Column::Status => div()
                .min_w_0()
                .truncate()
                .text_xs()
                .text_color(muted)
                .child(section.child_summary.clone())
                .into_any_element(),
            Column::Synopsis => {
                let empty = section.synopsis.is_empty();
                let text = if empty {
                    if selected { "Add a synopsis…".to_owned() } else { String::new() }
                } else {
                    section.synopsis.replace('\n', " ")
                };
                div()
                    .min_w_0()
                    .when(!self.wrapped.iter().any(|k| k == "synopsis"), |d| d.truncate())
                    .text_color(muted)
                    .child(text)
                    .into_any_element()
            }
            Column::Words => div()
                .min_w_0()
                .truncate()
                .font_medium()
                .text_color(muted)
                .child(crate::inspector::thousands(section.words))
                .into_any_element(),
            Column::Threads => super::super::cards::thread_dots(&section.id, &section.threads, cx),
            Column::Pov | Column::Goal | Column::Time | Column::Location | Column::Author => {
                div().into_any_element()
            }
        }
    }
}
