//! Drawing the outline: the header with column titles, selectable/expandable
//! folder rows with drill-down/add/delete actions, and indented document rows.

use gpui_kit::component::scroll::{ScrollableElement as _, ScrollableMask, Scrollbar, ScrollbarMode};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;

use super::super::ItemRef;
use super::super::model::{Heading, Line, DocumentRow, When};
use super::{CONTEXT, Column, OutlineView};
use crate::binder::BinderRef;
use crate::manuscript::cards::{thousands_of, thread_dots, words};
use crate::manuscript::controls;
use crate::manuscript::dropdown::{Host, Kind};
use crate::metadata_feedback::Field;
use crate::story::StoryEvent;

const ROW_H: f32 = 30.;
const INDENT: f32 = 16.;

impl OutlineView {
    // Layout and paint must agree when keyboard navigation ends hover without
    // moving the pointer. Keep hover local to the visible row.
    pub(super) fn table_row(
        key: String, selected: bool, window: &mut Window, cx: &mut Context<Self>,
    ) -> (Stateful<Div>, bool) {
        let hovered = window.use_keyed_state(SharedString::from(format!("hover-{key}")), cx, |_, _| false);
        let show_actions = selected || *hovered.read(cx);
        let row = h_flex()
            .id(SharedString::from(key.clone()))
            .debug_selector(|| key)
            .relative()
            .w_full()
            .on_hover(move |over, _, cx| hovered.write(cx, *over));
        (row, show_actions)
    }

    // Leave the row's fill visible behind the buttons (docs/spec/planning.md#plan-012).
    // Only wrapped titles always reserve space, to keep the row height steady.
    pub(super) fn table_title(content: Div, actions: Div, show: bool, wrap: bool) -> Div {
        h_flex()
            .w_full()
            .min_w_0()
            .justify_end()
            .child(content.flex_1().min_w_0().overflow_hidden())
            .when(show || wrap, |row| row.child(actions.flex_none().pl_1().when(!show, |a| a.invisible())))
    }

    pub(super) fn cell(&self, column: Column) -> Div {
        h_flex()
            .flex_none()
            .min_h(px(ROW_H - 1.))
            .px_1p5()
            .overflow_hidden()
            .w(self.width(column))
            .when(matches!(column, Column::Goal | Column::Words), |this| this.justify_end())
    }

    fn render_titles(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, hover, fg) = (theme.muted_foreground, theme.list_hover, theme.foreground);
        h_flex()
            .flex_none()
            .w_full()
            .h(px(ROW_H))
            .border_b_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(muted)
            .child(self.cells(muted.opacity(0.35), |column| {
                let sort = self.sort.filter(|sort| sort.column == column);
                let key = column.key(&self.manuscript);
                let label = column.label(&self.manuscript);
                self.cell(column)
                    .id(SharedString::from(key.to_owned()))
                    .relative()
                    .px_1()
                    .pr(px(8.))
                    .debug_selector(move || format!("outline-sort-{key}"))
                    .gap_0p5()
                    .cursor_pointer()
                    .hover(|s| s.bg(hover))
                    .when(sort.is_some(), |this| this.text_color(fg).font_medium())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(matches!(column, Column::Goal | Column::Words), |this| this.text_right())
                            .child(label.to_owned()),
                    )
                    .children(sort.map(|sort| {
                        Icon::new(if sort.descending { IconName::ArrowDown } else { IconName::ArrowUp }).xsmall()
                    }))
                    .child(
                        h_flex()
                            .id(SharedString::from(format!("adjust-{key}")))
                            .debug_selector(move || format!("adjust-column-{key}"))
                            .flex_none()
                            .justify_center()
                            .w(px(16.))
                            .h(px(22.))
                            .rounded_sm()
                            .hover(|s| s.text_color(fg))
                            .tooltip(crate::keys::tip(format!("Adjust {label}")))
                            .child(Icon::new(IconName::ChevronDown).xsmall())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.finish(cx);
                                this.column = column;
                                this.reveal_column();
                                this.show(Kind::Heading(column), window, cx);
                            })),
                    )
                    .child(self.resize_handle(column, cx))
                    .children(
                        self.dropdown
                            .as_ref()
                            .filter(|menu| menu.kind == Kind::Heading(column))
                            .map(|menu| self.heading_menu(column, menu, cx)),
                    )
                    .tooltip(crate::keys::tip(match sort {
                        None => format!("Sort by {}", label.to_lowercase()),
                        Some(sort) if !sort.descending => "Sort the other way".to_owned(),
                        Some(_) => "Back to the manuscript's order".to_owned(),
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.focus.focus(window, cx);
                        this.sort_by(column, cx);
                    }))
            }))
            .into_any_element()
    }

    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let row = self.row_content(ix, window, cx);
        self.drag_row(ix, row, cx)
    }

    fn row_content(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let focused = self.focus.is_focused(window);
        if !self.table
            && let Some(row) = self.reading_row(ix, focused, cx)
        {
            return row;
        }
        match self.rows.get(ix).cloned() {
            Some(Line::Section(sec_ix)) => match self.manuscript.sections.get(sec_ix).cloned() {
                Some(section) => v_flex()
                    .w_full()
                    .child(self.render_section(&section, focused, window, cx))
                    .children(controls::details(&section, cx))
                    .into_any_element(),
                None => div().into_any_element(),
            },
            Some(Line::Unplaced(heading)) => render_unplaced(&heading, cx),
            Some(Line::Gap(gap)) => controls::gap(gap, cx).into_any_element(),
            Some(Line::Document(scene)) => match self.manuscript.scenes.get(scene).cloned() {
                Some(scene) => self.render_document(&scene, focused, window, cx),
                None => div().into_any_element(),
            },
            None => div().into_any_element(),
        }
    }

    fn render_document(&self, scene: &DocumentRow, focused: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let target = ItemRef::Document(scene.id().clone());
        let selected = self.selected.as_ref() == Some(&target);
        let divider = theme.muted_foreground.opacity(0.35);
        let (border, hover, active, ring) = (theme.border, theme.list_hover, theme.list_active, theme.primary);
        let (row, show_actions) = Self::table_row(format!("outline-{}", scene.id()), selected, window, cx);
        row.min_h(px(ROW_H))
            .border_b_1()
            .border_color(border.opacity(0.5))
            .text_sm()
            .when(self.manuscript.planning.highlighted.contains(scene.id()), |row| row.bg(ring.opacity(0.14)))
            .when(selected, |this| this.bg(active))
            .when(!cx.has_active_drag(), |row| crate::manuscript::feedback::row(row, ring, (!selected).then_some(hover)))
            .children(self.arrival.overlay(&target, cx))
            .child(self.cells(divider, |column| {
                let id = scene.id().clone();
                let target = ItemRef::Document(id.clone());
                let here = selected && self.column == column;
                let editing = self.editing.as_ref().filter(|e| here && e.target == target && e.column == column);
                let key = column.key(&self.manuscript);
                self.cell(column)
                    .id(SharedString::from(format!("{id}-{key}")))
                    .relative()
                    .debug_selector({
                        let id = id.clone();
                        move || format!("outline-{id}-{key}")
                    })
                    .border_1()
                    .border_color(if here && focused { ring } else { transparent_black() })
                    .rounded_sm()
                    .cursor_pointer()
                    .children(metadata_field(column).filter(|_| editing.is_none())
                        .and_then(|field| self.metadata_cue.field("outline", &id, field, cx)))
                    .child(match editing {
                        Some(editing) => editing.render(column.label(&self.manuscript), cx),
                        None => self.render_cell(scene, column, show_actions, cx),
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
                                Column::Title if twice => this.edit_cell(window, cx),
                                Column::Words if twice => this.open(cx),
                                Column::Title | Column::Words => {}
                                Column::Status
                                | Column::Pov
                                | Column::Synopsis
                                | Column::Goal
                                | Column::Time
                                | Column::Location
                                | Column::Author
                                | Column::Threads => {
                                    if was_here || twice {
                                        this.edit_cell(window, cx);
                                    }
                                }
                            }
                        }))
                    })
            }))
            .into_any_element()
    }

    fn render_cell(
        &self,
        scene: &DocumentRow,
        column: Column,
        show_actions: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let key = column.key(&self.manuscript);
        let wrap = self.wrapped.iter().any(|k| k == key);
        let text = |text: String| div().min_w_0().when(!wrap, |cell| cell.truncate()).child(text);
        match column {
            Column::Title => {
                let indent = px(f32::lossy_from(scene.depth) * INDENT).min(self.width(Column::Title) / 3.) + px(18.);
                let del = h_flex().child(controls::delete_button(
                    &format!("scene-{}", scene.id()),
                    format!("Delete {}", scene.label),
                    BinderRef::Document(scene.id().clone()),
                    cx,
                ));
                let content = h_flex()
                    .pl(indent)
                    .children(self.grip(&ItemRef::Document(scene.id().clone()), cx))
                    .child(Icon::new(IconName::FileText).xsmall().text_color(muted))
                    .gap_1()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(text(scene.label.clone()).font_medium())
                            .when(self.sort.is_some(), |this| {
                                this.child(
                                    text(scene.chapter.clone())
                                        .text_xs()
                                        .text_color(muted)
                                        .id(SharedString::from(format!("chapter-{}", scene.id())))
                                        .debug_selector(|| format!("outline-chapter-{}", scene.id()))
                                        .when_some(scene.parent.clone(), |chapter, id| {
                                            chapter
                                                .cursor_pointer()
                                                .hover(|s| s.underline())
                                                .tooltip(crate::keys::tip(format!("Open {}", scene.chapter)))
                                                .on_click(cx.listener(move |_, _, _, cx| {
                                                    cx.stop_propagation();
                                                    cx.emit(StoryEvent::Open(BinderRef::Section(id.clone())));
                                                }))
                                        }),
                                )
                            }),
                    );
                Self::table_title(content, del, show_actions, wrap).into_any_element()
            }
            Column::Status => text(scene.meta.status.label().to_owned()).into_any_element(),
            Column::Pov => text(scene.pov.clone().unwrap_or_default()).into_any_element(),
            Column::Synopsis => text(scene.meta.synopsis.replace('\n', " ")).text_color(muted).into_any_element(),
            Column::Goal => text(scene.meta.goal_words.map(thousands_of).unwrap_or_default()).into_any_element(),
            Column::Words => text(crate::inspector::thousands(scene.words)).into_any_element(),
            Column::Time => match &scene.when {
                When::Undated => div().into_any_element(),
                When::Own(when, _) => text(when.clone()).into_any_element(),
                When::FromEvents(when, _) => text(when.clone()).text_color(muted).into_any_element(),
                When::Wrong(why) => text(why.clone()).text_color(danger).into_any_element(),
            },
            Column::Threads => thread_dots(scene.id(), &scene.threads, cx),
            Column::Location => text(scene.location.clone().unwrap_or_default()).into_any_element(),
            Column::Author => text(scene.author.clone())
                .when(scene.meta.author.is_none(), |d| d.text_color(muted))
                .into_any_element(),
        }
    }
}

fn metadata_field(column: Column) -> Option<Field> {
    match column {
        Column::Status => Some(Field::Status),
        Column::Pov => Some(Field::Pov),
        Column::Threads => Some(Field::Threads),
        Column::Location => Some(Field::Location),
        Column::Time => Some(Field::Time),
        Column::Goal => Some(Field::Goal),
        Column::Title | Column::Synopsis | Column::Words | Column::Author => None,
    }
}

fn render_unplaced(heading: &Heading, cx: &mut Context<OutlineView>) -> AnyElement {
    let theme = cx.theme();
    h_flex()
        .w_full()
        .px_4()
        .pt_3()
        .pb_1()
        .gap_3()
        .items_baseline()
        .border_b_1()
        .border_color(theme.border)
        .child(div().min_w_0().truncate().font_semibold().text_sm().child(heading.title.clone()))
        .child(div().flex_none().text_xs().text_color(theme.muted_foreground).child(words(heading.words)))
        .into_any_element()
}

impl Render for OutlineView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.reflow.managed() && self.viewport != self.reflow.width {
            self.viewport = self.reflow.width;
            self.reveal_column();
            self.list.remeasure();
        }
        self.sample_insertion(window, cx);
        let error = self.edit_error.clone();
        let popup = self.dropdown.as_ref().and_then(|menu| match menu.kind {
            Kind::Content => Some((menu.kind, self.controls().menu(menu, cx))),
            Kind::Columns => Some((menu.kind, self.column_menu(menu, cx))),
            Kind::Field(_) | Kind::Heading(_) | Kind::Options | Kind::Lanes => None,
        });
        let foldable = self.foldable();
        let has_sections = !foldable.is_empty();
        let any_collapsed = foldable.iter().any(|s| self.is_collapsed(s));
        let any_expanded = foldable.iter().any(|s| !self.is_collapsed(s));
        let header = controls::Header {
            frame: self.reflow,
            unplaced: self.unplaced,
            width: self.viewport,
            has_columns: self.table,
            offer_table: !self.table,
            legend: self.legend,
            has_sections,
            any_collapsed,
            any_expanded,
            popup,
            view_options: None,
            filters: self.manuscript.filter_controls(controls::FilterScope::planning(self.unplaced), &self.first_filter, self.dropdown.as_ref(), cx),
            content: controls::Content::Outline(self.controls().label()),
        };
        let sort = self.sort.filter(|_| self.table).map(|sort| {
            let arrow = if sort.descending { "↓" } else { "↑" };
            h_flex()
                .w_full()
                .flex_none()
                .px_3()
                .py_1()
                .gap_2()
                .text_xs()
                .child(div().min_w_0().truncate().child(sort.column.label(&self.manuscript).to_owned()))
                .child(arrow)
                .child(
                    div()
                        .id("restore-order")
                        .debug_selector(|| "restore-order".into())
                        .flex_none()
                        .cursor_pointer()
                        .hover(|s| s.underline())
                        .text_color(cx.theme().primary)
                        .child("Restore manuscript order")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.focus.focus(window, cx);
                            this.set_sort(None, cx);
                        })),
                )
        });
        let body = v_flex().size_full().overflow_hidden().when(self.table, |d| d.child(self.render_titles(cx))).child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(list(self.list.clone(), cx.processor(Self::render_row)).size_full())
                .vertical_scrollbar(&self.list),
        );
        // Track horizontal bounds and content width for `Scrollbar` and
        // `ScrollableMask` without `overflow_x_scroll` (which maps vertical
        // wheel input onto horizontal scrolling) and without translating `body`.
        let track = div()
            .id("outline-horizontal-track")
            .absolute()
            .inset_0()
            .overflow_x_hidden()
            .track_scroll(&self.horizontal)
            .child(div().flex_none().h_full().w(self.content_width().max(self.viewport)));
        let table = div()
            .id("outline")
            .debug_selector(|| "outline".into())
            .track_focus(&self.focus)
            .on_drag_move(cx.listener(|this, _: &DragMoveEvent<super::dragging::RowDrag>, _, cx| this.clear_insertion(cx)))
            .on_drop(cx.listener(|this, _: &super::dragging::RowDrag, _, cx| this.clear_insertion(cx)))
            .when(self.editing.is_none() && self.dropdown.is_none(), |this| this.key_context(CONTEXT))
            .size_full()
            .relative()
            .when(!self.reflow.managed(), |d| d.child(self.measure(cx)))
            .when(self.table, |d| d.child(track))
            .child(body);
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.reflow.bar(header.render(&self.manuscript, &self.focus, cx)))
            .children(sort)
            .children(error.map(|why| div().px_3().truncate().text_xs().text_color(cx.theme().danger).child(why)))
            .child(div().relative().flex_1().min_h_0().w_full().child(Self::actions(table, cx)).when(self.table, |d| {
                d.child(ScrollableMask::new(Axis::Horizontal, &self.horizontal).id("outline-horizontal-wheel"))
                    .child(Scrollbar::horizontal(&self.horizontal).mode(ScrollbarMode::Always))
            }))
    }
}
