//! Rendering the Codex update preview dialog: header controls, book jumps,
//! inline custom replacement bar, virtualized rows, and action footer.

use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::view::{Preview, Row};

impl Preview {
    fn render_row(&self, row: &Row, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let check = |yes| if yes { "☑" } else { "☐" };
        let line = h_flex().gap_2().w_full().min_w_0().items_center();
        match row {
            Row::Diff(diff_ix) => self.render_diff_row(*diff_ix, cx),
            Row::Group { title, range, count, book } => {
                let selected = self.selected_in(range.clone());
                let mark =
                    if selected > 0 && selected < *count { "⊟" } else { check(selected == *count && *count > 0) };
                line.when(!book, |l| l.pl_4().text_xs())
                    .when(*book, |l| l.font_semibold())
                    .child(mark)
                    .child(div().flex_1().truncate().child(title.clone()))
                    .child(div().text_xs().text_color(muted).child(format!("{selected} / {count}")))
            }
            Row::Hit(i) => {
                let Some(hit) = self.review.hits.get(*i) else { return line };
                let snippet = &hit.context;
                let replacement = self.effective_replacement(*i);
                let context = format!("{}{}{}", snippet.before, snippet.matched, snippet.after);
                let start = snippet.before.len();
                let highlight = HighlightStyle {
                    font_weight: Some(FontWeight::BOLD),
                    background_color: Some(theme.yellow.opacity(0.25)),
                    ..Default::default()
                };
                let text =
                    StyledText::new(context).with_highlights([(start..start + snippet.matched.len(), highlight)]);
                let show_badge = self.active_diffs.len() > 1 || hit.manual;
                let hit_ix = *i;
                let repl_label = match &replacement {
                    Some(to) => format!("→ {to}"),
                    None => "Set replacement…".to_owned(),
                };
                let repl_color = if replacement.is_some() { theme.foreground } else { muted };
                line.pl_8()
                    .child(check(self.selected.contains(i) && replacement.is_some()))
                    .when(show_badge, |l| {
                        l.child(
                            div()
                                .flex_none()
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .bg(theme.muted)
                                .text_xs()
                                .text_color(muted)
                                .child(hit.field_label.clone()),
                        )
                    })
                    .child(div().flex_1().min_w_0().truncate().child(text))
                    .child(
                        div()
                            .flex_none()
                            .max_w(px(240.))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                Button::new(("edit-repl", hit_ix))
                                    .xsmall()
                                    .ghost()
                                    .label(repl_label)
                                    .text_color(repl_color)
                                    .tooltip("Edit replacement text (E)")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.edit_replacement(hit_ix, window, cx);
                                    })),
                            ),
                    )
            }
        }
    }

    fn render_diff_row(&self, diff_ix: usize, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let line = h_flex().gap_2().w_full().min_w_0().items_center();
        let Some(diff) = self.review.diffs.get(diff_ix) else { return line };
        let (selected, total) = self.diff_counts(diff_ix);
        let mark = if selected > 0 && selected < total {
            "⊟"
        } else if selected == total && total > 0 {
            "☑"
        } else {
            "☐"
        };
        let old_text = if diff.old_display.is_empty() { "(empty)".to_owned() } else { diff.old_display.clone() };
        let is_unmapped_alias = diff.old_alias.is_some() && diff.default_replacement.is_none();
        if is_unmapped_alias {
            let current = self.diff_overrides.get(&diff_ix).cloned();
            let button_label = current.clone().unwrap_or_else(|| "Leave unchanged".to_owned());
            let spellings = self.review.current_spellings.clone();
            let view = cx.entity().downgrade();
            return line
                .child(mark)
                .child(div().w(px(72.)).text_xs().text_color(muted).truncate().child(diff.label.clone()))
                .child(div().truncate().font_medium().child(format!("{old_text}  →")))
                .child(
                    div()
                        .flex_none()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            Button::new(("diff-map", diff_ix))
                                .outline()
                                .xsmall()
                                .dropdown_caret(true)
                                .label(button_label)
                                .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                                    let v = view.clone();
                                    menu = menu.item(
                                        PopupMenuItem::new("Leave unchanged")
                                            .checked(current.is_none())
                                            .on_click(move |_, _, cx| {
                                                v.update(cx, |this, cx| this.set_diff_override(diff_ix, None, cx))
                                                    .ok();
                                            }),
                                    );
                                    if !spellings.is_empty() {
                                        menu = menu.separator();
                                    }
                                    for spelling in &spellings {
                                        let v = view.clone();
                                        let target = spelling.clone();
                                        let is_checked = current.as_deref() == Some(spelling.as_str());
                                        menu = menu.item(
                                            PopupMenuItem::new(spelling.clone()).checked(is_checked).on_click(
                                                move |_, _, cx| {
                                                    v.update(cx, |this, cx| {
                                                        this.set_diff_override(diff_ix, Some(target.clone()), cx);
                                                    })
                                                    .ok();
                                                },
                                            ),
                                        );
                                    }
                                    menu
                                }),
                        ),
                )
                .child(div().flex_1())
                .child(div().text_xs().text_color(muted).child(format!("{selected} / {total}")));
        }

        let new_text = self
            .diff_overrides
            .get(&diff_ix)
            .cloned()
            .or_else(|| diff.new_display.clone())
            .unwrap_or_else(|| "(cleared)".to_owned());
        line.child(mark)
            .child(div().w(px(72.)).text_xs().text_color(muted).truncate().child(diff.label.clone()))
            .child(div().flex_1().min_w_0().truncate().font_medium().child(format!("{old_text}  →  {new_text}")))
            .child(div().text_xs().text_color(muted).child(format!("{selected} / {total}")))
    }

    fn render_rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let accent = cx.theme().accent;
        range
            .filter_map(|i| {
                let row = self.rows.get(i)?;
                Some(
                    h_flex()
                        .id(("mention", i))
                        .w_full()
                        .min_w_0()
                        .h(px(31.))
                        .px_2()
                        .rounded_sm()
                        .cursor_pointer()
                        .debug_selector(move || format!("mention-{i}"))
                        .when(i == self.current, |r| r.bg(accent))
                        .hover(move |r| r.bg(accent))
                        .child(self.render_row(row, cx))
                        .on_click(cx.listener(move |this, _, window, cx| this.toggle(i, window, cx)))
                        .into_any_element(),
                )
            })
            .collect()
    }

    fn book_links(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let links = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                let Row::Group { title, range, count, book: true } = row else { return None };
                let included = self.selected_in(range.clone());
                Some(
                    Button::new(("jump-book", i))
                        .xsmall()
                        .outline()
                        .label(format!("{title}  {included} / {count}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.current = i;
                            this.scroll.scroll_to_item(i, ScrollStrategy::Top);
                            cx.notify();
                        })),
                )
            })
            .collect::<Vec<_>>();
        (links.len() > 1).then(|| h_flex().gap_2().children(links).overflow_x_scrollbar().id("mention-books"))
    }
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = uniform_list("mentions", self.rows.len(), cx.processor(Self::render_rows))
            .track_scroll(&self.scroll)
            .size_full();
        let count = self.selected_count();
        let selectable = self.selectable_count();
        let total = self.total;
        let all_selected = count == selectable && selectable > 0;
        let muted = cx.theme().muted_foreground;
        let summary = format!("{count} of {total} selected · Review and choose which occurrences to update.");

        v_flex()
            .gap_2()
            .text_sm()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .debug_selector(|| "mention-preview".into())
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().truncate().child(summary))
                    .child(
                        Button::new("toggle-all-mentions")
                            .debug_selector(|| "toggle-all-mentions".into())
                            .xsmall()
                            .outline()
                            .label(if all_selected { "Select none" } else { "Select all" })
                            .disabled(selectable == 0)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_all(cx))),
                    ),
            )
            .children(self.book_links(cx))
            .when_some(
                self.editing_hit.as_ref().map(|(ix, input, _)| (*ix, input.clone())),
                |body, (hit_ix, input)| {
                    let matched = self
                        .review
                        .hits
                        .get(hit_ix)
                        .map(|h| h.context.matched.clone())
                        .unwrap_or_default();
                    let inp_for_ok = input.clone();
                    body.child(
                        h_flex()
                            .gap_2()
                            .p_2()
                            .rounded_sm()
                            .bg(cx.theme().muted)
                            .items_center()
                            .child(div().text_xs().text_color(muted).child(format!("Replace “{matched}” with:")))
                            .child(div().flex_1().child(Input::new(&input).small()))
                            .child(
                                Button::new("apply-custom-repl")
                                    .xsmall()
                                    .primary()
                                    .label("Set")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let text = inp_for_ok.read(cx).value().to_string();
                                        this.commit_edit_replacement(hit_ix, text, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("cancel-custom-repl")
                                    .xsmall()
                                    .ghost()
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.cancel_edit_replacement(window, cx);
                                    })),
                            ),
                    )
                },
            )
            .child(
                div()
                    .relative()
                    .h((window.viewport_size().height * 0.46).min(px(460.)))
                    .child(list)
                    .vertical_scrollbar(&self.scroll),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("↑ ↓ Move · Space toggle · A select all · E edit replacement · F find · Ctrl+Enter update"),
            )
            .when_some(self.error.clone(), |body, error| {
                body.child(
                    h_flex()
                        .gap_2()
                        .debug_selector(|| "mentions-stale".into())
                        .child(div().flex_1().text_color(cx.theme().warning).child(error))
                        .child(
                            Button::new("review-again")
                                .small()
                                .outline()
                                .label("Review again (R)")
                                .on_click(cx.listener(|this, _, window, cx| this.refresh(window, cx))),
                        ),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("find-old")
                            .ghost()
                            .label("Find in project")
                            .on_click(cx.listener(|this, _, window, cx| this.find(window, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("cancel-rename")
                            .ghost()
                            .label("Skip")
                            .on_click(cx.listener(|this, _, window, cx| this.skip(window, cx))),
                    )
                    .child(
                        Button::new("apply-rename")
                            .primary()
                            .label(format!("Update selected ({count})"))
                            .disabled(count == 0 || self.error.is_some())
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    ),
            )
    }
}
