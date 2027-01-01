//! Responsive master and detail layout with a virtualized list.

use super::*;
use crate::bottom_panel::{Colors, list_row};
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use std::ops::Range;

impl IssuesView {
    fn render_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let colors = Colors::new(cx);
        range
            .filter_map(|ix| {
                let row = self.rows.get(*self.visible.get(ix)?)?;
                let selected = Some(&row.summary.key) == self.selected.as_ref();
                let key = row.summary.key.clone();
                let label = format!("{} · {}", row.kind, row.title);
                Some(
                    list_row(
                        SharedString::from(format!("{key:?}")),
                        selected,
                        self.focus.is_focused(window),
                        colors,
                    )
                    .debug_selector(move || format!("review-row-{ix}"))
                    .h_16()
                    .px_3()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(div().text_sm().truncate().font_medium().child(label))
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(colors.muted)
                            .child(format!("{} · {}", row.source, row.author)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .truncate()
                            .text_color(colors.muted)
                            .child(outcome_label(row.summary.outcome)),
                    )
                    .on_click(cx.listener(move |this, event: &ClickEvent, w, cx| {
                        this.focus.focus(w, cx);
                        this.select(Some(key.clone()), cx);
                        if this.narrow {
                            this.show_detail(w, cx);
                        } else if event.click_count() > 1 {
                            this.activate(w, cx);
                        }
                    }))
                    .into_any_element(),
                )
            })
            .collect()
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let list = uniform_list("issues-list", self.visible.len(), cx.processor(Self::render_rows))
            .size_full()
            .track_scroll(&self.scroll);
        let groups = self.model.groups(&self.filters.scope, self.order).into_iter().filter_map(|group| {
            let count = self.rows.iter().filter(|r| r.group == group).count();
            if count == 0 {
                return None;
            }
            let collapsed = self.collapsed.contains(&group);
            let marker = if collapsed { "▸" } else { "▾" };
            Some(
                Button::new(group.label())
                    .ghost()
                    .small()
                    .label(format!("{marker} {} · {count}", group.label()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.chosen.contains(&group) { this.chosen.push(group); }
                        if collapsed {
                            this.collapsed.retain(|g| *g != group);
                        } else {
                            this.collapsed.push(group);
                        }
                        this.relist(cx);
                        cx.emit(Event::Changed);
                    })),
            )
        });
        v_flex()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(h_flex().flex_wrap().px_2().py_1().children(groups))
            .child(
                div()
                    .id("issues-rows")
                    .track_focus(&self.focus)
                    .key_context(CONTEXT)
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(1, cx)))
                    .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(-1, cx)))
                    .on_action(cx.listener(|this, _: &SelectPageUp, _, cx| this.step(-8, cx)))
                    .on_action(cx.listener(|this, _: &SelectPageDown, _, cx| this.step(8, cx)))
                    .on_action(cx.listener(|this, _: &SelectFirst, _, cx| this.select_index(0, cx)))
                    .on_action(cx.listener(|this, _: &SelectLast, _, cx| {
                        this.select_index(this.visible.len().saturating_sub(1), cx)
                    }))
                    .on_action(cx.listener(|this, _: &OpenSelected, w, cx| this.activate(w, cx)))
                    .on_action(cx.listener(|this, _: &CycleStatus, _, cx| this.cycle_status(cx)))
                    .on_action(cx.listener(|this, _: &FilterKind, w, cx| this.pick_type(w, cx)))
                    .on_action(cx.listener(|this, _: &ToggleInScene, _, cx| this.toggle_document(cx)))
                    .child(list)
                    .vertical_scrollbar(&self.scroll),
            )
            .into_any_element()
    }

    fn back_to_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.showing_detail = false;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.rows.is_empty() {
            let empty = self.shows_open_project_issues(cx);
            return v_flex()
                .track_focus(&self.focus)
                .key_context(CONTEXT)
                .gap_3()
                .p_4()
                .text_sm()
                .items_start()
                .child(if self.model.checking.as_ref().is_some_and(|s|s.done<s.total) {
                    "No matching items so far."
                } else if empty {
                    "No open items. Select text in a scene or open a Codex entry, then choose Story › Report issue…"
                } else {
                    "No matching items."
                })
                .when(!empty,|d|d.child(Button::new("empty-clear").small().label("Clear filters")
                    .tooltip(crate::keys::tooltip("Clear filters", &ClearFilters, cx))
                    .on_click(cx.listener(|this,_,w,cx|this.show_project(w,cx)))))
                .into_any_element();
        }
        let detail = div()
            .id("comparison")
            .debug_selector(|| "comparison".into())
            .track_focus(&self.detail_focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &OpenSelected, w, cx| {
                if this.detail_focus.is_focused(w) { this.activate(w,cx); } else { cx.propagate(); }
            }))
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.detail_scroll)
            .children(self.row().map(|row| self.detail(row, cx)))
            .vertical_scrollbar(&self.detail_scroll);
        if self.narrow && self.showing_detail {
            return v_flex()
                .size_full()
                .child(
                    div().debug_selector(|| "back-to-list".into()).child(
                        Button::new("back-to-list")
                            .ghost()
                            .small()
                            .label("← Back to list")
                            .on_click(cx.listener(|this, _, window, cx| this.back_to_list(window, cx))),
                    ),
                )
                .child(div().flex_1().min_h_0().child(detail))
                .into_any_element();
        }
        let wide = self.wide_preview();
        let comparison = (!self.narrow).then(|| {
            h_flex()
                .flex_none()
                .w(self.width - self.layout.list - px(1.))
                .h_full()
                .items_stretch()
                .child(div().min_w_0().when(wide, |d| d.flex_none().w(self.layout.detail.unwrap_or_default()))
                    .when(!wide, |d| d.flex_1()).child(detail))
                .when(wide, |d| d.child(self.divider(true,cx))
                    .child(div().flex_1().min_w_0().child(self.source_column(cx))))
                .into_any_element()
        });
        h_flex()
            .items_stretch()
            .size_full()
            .child(div().flex_1().min_w_0().child(self.list(cx)))
            .when(!self.narrow, |row| row.child(self.divider(false, cx)))
            .child(self.reflow.column(crate::page::reflow::Side::Trailing, comparison))
            .into_any_element()
    }
}

impl Render for IssuesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.reflow.managed() {
            self.width = self.reflow.width;
        }
        let wide = self.layout.detail.is_some();
        self.layout = self.preferences.layout(self.width, window.rem_size());
        if !wide && self.layout.detail.is_some() {
            self.reveal_source();
        }
        let narrow = self.layout.narrow;
        if self.narrow != narrow {
            self.narrow = narrow;
            self.showing_detail = narrow && self.detail_focus.contains_focused(window, cx);
        }
        self.sync_fields(window,cx); let count=self.rows.len(); let compact=self.width<window.rem_size()*58.;
        let title = if count == 1 {
            "1 item".to_owned()
        } else {
            format!("{count} items")
        };
        v_flex()
            .id("issues")
            .on_action(cx.listener(|this, _: &ClearFilters, w, cx| this.show_project(w, cx)))
            .on_action(cx.listener(|this, _: &crate::editor::annotations::ResolveComment, _, cx| {
                if let Some(row) = this.resolvable_comment() {
                    cx.emit(Event::Decide(row.clone(), true));
                }
            }))
            .size_full()
            .relative()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .when(!self.reflow.managed(), |d| d.child(super::super::measure_width(self.width, cx, |this, width| {
                this.width = width
            })))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                if this.dropdown_open(cx){return;} let key = event.keystroke.key.as_str();
                let searching = this.search.focus_handle(cx).contains_focused(w, cx);
                match key {
                    "escape" if searching && !this.search.read(cx).value().is_empty() => {
                        this.search.update(cx, |input, cx| input.set_value("", w, cx))
                    }
                    "escape" | "backspace" if this.narrow && this.showing_detail && !searching => {
                        this.back_to_list(w, cx)
                    }
                    "escape" => cx.emit(Event::Back),
                    "down" | "up" if searching => this.focus.focus(w, cx),
                    "enter" if searching => this.activate(w, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(
                v_flex()
                    .flex_none()
                    .id("issues-controls").max_h(relative(0.5)).overflow_y_scroll()
                    .child(self.reflow.bar(v_flex()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .when(self.reflow.moving(), |row| row.border_color(cx.theme().background))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_3()
                            .child(div().text_lg().font_semibold().child("Issues"))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(rems(9.))
                                    .max_w_96()
                                    .child(Input::new(&self.search).small().cleanable(true)),
                            )
                            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(title))
                            .child(self.reflow.group("move-order", self.order_field(cx)))
                    )
                    .child(self.filter_bar(compact,self.width<window.rem_size()*21.,cx))
                    .when_some(self.model.checking.as_ref(),|bar,status|{
                        let retry = !status.errors.is_empty();
                        let stopped = status.stopped;
                        bar.child(h_flex().flex_wrap().gap_2().text_sm().child(status.label())
                            .when(status.done < status.total,|line|line.child(
                                Button::new("check-control").small().outline()
                                .label(if retry {"Retry"} else if stopped {"Resume"} else {"Stop checking"})
                                .on_click(cx.listener(move |_,_,_,cx|cx.emit(Event::Check(!retry && !stopped))))))
                            .children(status.errors.iter().cloned()))
                    })
                    .when(!self.model.problems.is_empty(), |bar| {
                        bar.child(
                            v_flex()
                                .text_sm()
                                .text_color(cx.theme().danger)
                                .children(self.model.problems.iter().cloned())
                                .child(
                                    Button::new("retry")
                                        .small()
                                        .label("Retry")
                                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Retry))),
                                ),
                        )
                    }))),
            )
            .child(div().flex_1().min_h_0().child(self.content(cx)))
    }
}
