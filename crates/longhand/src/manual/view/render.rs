//! Drawing the manual: the header with its single fuzzy search bar (matching
//! Settings), the chapter list on the left, and either the page (one
//! Markdown view per section) or the ranked search results on the right.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::{chapters, search};
use super::{Back, CONTEXT, Forward, MEASURE, ManualView, PAGE_CONTEXT, RESULT_CONTEXT, SEARCH_CONTEXT};
use crate::{fuzzy, keys};

impl ManualView {
    fn chapters_button(&self, cx: &Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        Button::new("manual-contents")
            .debug_selector(|| "manual-contents".into())
            .small()
            .ghost()
            .label("Chapters")
            .icon(IconName::ChevronDown)
            .dropdown_menu(move |menu, window, cx| {
                let Some(view) = view.upgrade() else { return menu };
                let manual = view.read(cx);
                let mut menu = menu.scrollable(true).max_h(window.viewport_size().height * 0.7);
                let item = |title: String, chapter, anchor: Option<String>| {
                    let weak = view.downgrade();
                    PopupMenuItem::new(title).on_click(move |_, window, cx| {
                        // A pane can close while the menu is open.
                        weak.update(cx, |this, cx| {
                            this.go_to_place(chapter, anchor.as_deref(), true, cx);
                            this.clear_search(window, cx);
                            this.focus.focus(window, cx);
                        }).ok();
                    })
                };
                for (ix, chapter) in chapters().iter().enumerate() {
                    let current = ix == manual.chapter;
                    menu = menu.item(item(chapter.title.clone(), ix, None).checked(current));
                    if current {
                        for part in manual.parts.iter().filter(|p| p.section.level == 2) {
                            let label = format!("    {}", part.section.title);
                            menu = menu.item(item(label, ix, Some(part.section.anchor.clone())));
                        }
                    }
                }
                menu
            })
    }

    fn render_header(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let tip = |label: &str, action: &dyn Action| keys::tooltip(label, action, cx);
        let button = |id: &'static str, label: &'static str, tooltip: SharedString, back: bool| {
            Button::new(id)
                .debug_selector(move || id.to_owned())
                .ghost()
                .xsmall()
                .icon(if back { IconName::ArrowLeft } else { IconName::ArrowRight })
                .accessibility_label(label)
                .when(!compact, |b| b.label(label))
                .tooltip(tooltip)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if back {
                        this.on_back(&Back, window, cx);
                    } else {
                        this.on_forward(&Forward, window, cx);
                    }
                }))
        };
        let back = match self.back.is_empty() {
            true => "Nowhere to go back to yet".into(),
            false => tip("Back to where you were", &Back),
        };
        let forward = match self.forward.is_empty() {
            true => "Nowhere to go forward to: you haven't gone back".into(),
            false => tip("Forward again", &Forward),
        };
        h_flex()
            .flex_none()
            .map(|row| if compact { row.gap_2().px_2() } else { row.gap_4().px_4() })
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .map(|row| if compact {
                row.child(self.chapters_button(cx))
            } else {
                row.child(div().text_lg().font_semibold().child("Manual"))
            })
            .child(
                div()
                    .key_context(SEARCH_CONTEXT)
                    .min_w_0()
                    .map(|field| if compact { field.flex_1() } else { field.w(px(360.)) })
                    .child(Input::new(&self.search).small().cleanable(true)),
            )
            .when(!compact, |row| row.child(div().flex_1()))
            .child(
                h_flex()
                    .gap_1()
                    .child(button("manual-back", "Back", back, true).disabled(self.back.is_empty()))
                    .child(button("manual-forward", "Forward", forward, false).disabled(self.forward.is_empty())),
            )
    }

    fn render_chapters(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, accent, selected_bg) = (theme.muted_foreground, theme.foreground, theme.list_active);
        let searching = self.searching();
        let top = self.current_section();
        let mut list = v_flex().size_full().py_2().gap_0p5();
        for (ix, chapter) in chapters().iter().enumerate() {
            let current = !searching && ix == self.chapter;
            list = list.child(
                div()
                    .id(("manual-chapter", ix))
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .mx_1()
                    .text_sm()
                    .cursor_pointer()
                    .when(current, |this| this.bg(selected_bg).font_semibold().text_color(accent))
                    .hover(|this| this.bg(theme.list_hover))
                    .child(chapter.title.clone())
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.go_to_place(ix, None, true, cx);
                        this.clear_search(window, cx);
                        if !this.search.focus_handle(cx).contains_focused(window, cx) {
                            this.focus.focus(window, cx);
                        }
                    })),
            );
            if current {
                // The chapter's sections, to jump to.
                for (part, p) in self.parts.iter().enumerate().filter(|(_, p)| p.section.level == 2) {
                    let anchor = p.section.anchor.clone();
                    list = list.child(
                        div()
                            .id(("manual-section", part))
                            .pl_6()
                            .pr_3()
                            .py_0p5()
                            .mx_1()
                            .text_xs()
                            .truncate()
                            .cursor_pointer()
                            .text_color(if part == top { accent } else { muted })
                            .hover(|this| this.bg(theme.list_hover))
                            .child(p.section.title.clone())
                            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let chapter = this.chapter;
                                this.go_to_place(chapter, Some(&anchor), true, cx);
                                this.clear_search(window, cx);
                            })),
                    );
                }
            }
        }
        v_flex()
            .flex_none()
            .debug_selector(|| "manual-sidebar".into())
            .w(rems(15.))
            .h_full()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(div().flex_1().min_h_0().child(list.overflow_y_scrollbar().id("manual-chapters")))
    }

    fn render_results(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<AnyElement> = Vec::new();
        let hits = self.hits.clone();
        for (ix, hit) in hits.into_iter().enumerate() {
            let focus = self.result_rows.entry((hit.chapter, hit.anchor)).or_insert_with(|| cx.focus_handle()).clone();
            let active = focus.contains_focused(window, cx);
            let theme = cx.theme();
            let (muted, accent) = (theme.muted_foreground, theme.blue);
            let style = HighlightStyle { color: Some(accent), font_weight: Some(FontWeight::BOLD), ..Default::default() };
            let ranges = fuzzy::highlight_ranges(&hit.label, &hit.positions, hit.label.len());
            let title = StyledText::new(hit.label).with_highlights(ranges.into_iter().map(|r| (r, style)));
            rows.push(
                div()
                    .w_full()
                    .max_w(px(MEASURE))
                    .child(
                        v_flex()
                            .id(("manual-result", ix))
                            .key_context(RESULT_CONTEXT)
                            .track_focus(&focus)
                            .px_3()
                            .py_2()
                            .gap_0p5()
                            .rounded_md()
                            .cursor_pointer()
                            .when(active, |this| this.bg(theme.list_active))
                            .hover(|this| this.bg(theme.list_hover))
                            .child(div().font_semibold().child(title))
                            .children(hit.detail.map(|d| div().text_sm().text_color(muted).child(d)))
                            .on_click(cx.listener(move |this, _, window, cx| this.open_hit(ix, window, cx))),
                    )
                    .into_any_element(),
            );
        }
        let empty = rows.is_empty().then(|| {
            let theme = cx.theme();
            v_flex()
                .w_full()
                .max_w(px(MEASURE))
                .gap_2()
                .px_3()
                .py_3()
                .child(div().text_color(theme.muted_foreground).child("No section matches."))
                .child(
                    h_flex().child(
                        Button::new("manual-search-clear")
                            .ghost()
                            .small()
                            .label("Clear search")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_search(window, cx);
                                this.search.focus_handle(cx).focus(window, cx);
                            })),
                    ),
                )
        });
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                v_flex()
                    .id("manual-results")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.results_scroll)
                    .px_4()
                    .py_3()
                    .gap_1()
                    .children(rows)
                    .children(empty),
            )
            .vertical_scrollbar(&self.results_scroll)
            .into_any_element()
    }

    fn render_page(&self, compact: bool, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        // The chapter column can slide without rewrapping the page at
        // each intermediate width (docs/spec/workspace.md#ui-017).
        let page_width = if compact { self.width } else { self.width - window.rem_size() * 15. };
        let this = cx.entity().downgrade();
        let parts = self.parts.iter().map(|part| {
            let this = this.clone();
            // The sections are the scrolled element's own children, so the
            // scroll handle can scroll to each.
            div().w_full()
                .when(self.reflow.moving(), |part| part.w(page_width))
                .max_w(px(MEASURE))
                .map(|part| if compact { part.px_4() } else { part.px_8() }).pb_2().child(
                TextView::new(&part.state).on_link_click(move |url, _, _, cx| {
                    this.update(cx, |view, cx| view.follow_link(url, cx)).ok();
                }),
            )
        });
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                v_flex()
                    .id("manual-page")
                    .debug_selector(|| "manual-page".into())
                    .size_full()
                    .items_center()
                    .pt_4()
                    .pb(px(240.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .on_scroll(cx.listener(|this, _, _, cx| {
                        // Scrolled by hand: the page is where its top is now.
                        this.anchored = None;
                        cx.notify();
                    }))
                    .children(parts),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }
}

impl Render for ManualView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A new keymap (another preset, the writer's file reloaded): write
        // the page's keys and search index again.
        let version = cx.key_bindings().borrow().version();
        if self.keymap != Some(version) {
            let place = self.place();
            self.load_chapter(self.chapter, cx);
            self.entries = search::index(cx);
            if self.searching() {
                self.update_hits();
            }
            self.pending = Some(place.section.min(self.parts.len().saturating_sub(1)));
        }
        let breakpoint = window.rem_size() * 43.;
        if self.reflow.managed() && self.width != self.reflow.width {
            self.resize_page(self.reflow.width, breakpoint);
            if !self.searching() && self.pending.is_none() && self.scroll.offset().y < px(0.) {
                self.preserve_passage(cx);
            }
        }
        // Scroll to the section asked for once every section is parsed, so
        // the ones above it have their heights.
        if !self.searching()
            && let Some(section) = self.pending
        {
            let parsed =
                self.parts.iter().all(|p| p.state.read(cx).rendered_text().source() == p.section.text.trim_end());
            if parsed {
                if section == 0 {
                    // The very top, with the page's margin above the title.
                    self.scroll.set_offset(point(px(0.), px(0.)));
                } else {
                    self.scroll.scroll_to_top_of_item(section);
                }
                self.pending = None;
            } else {
                cx.notify();
            }
        }
        let compact = self.width < breakpoint;
        let body = if self.searching() {
            self.render_results(window, cx)
        } else {
            self.render_page(compact, window, cx)
        };
        let theme = cx.theme();
        v_flex()
            .id("manual")
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_scroll_down))
            .on_action(cx.listener(Self::on_scroll_up))
            .on_action(cx.listener(Self::on_page_down))
            .on_action(cx.listener(Self::on_page_up))
            .on_action(cx.listener(Self::on_top))
            .on_action(cx.listener(Self::on_bottom))
            .on_action(cx.listener(Self::on_next_chapter))
            .on_action(cx.listener(Self::on_previous_chapter))
            .on_action(cx.listener(Self::on_back))
            .on_action(cx.listener(Self::on_forward))
            .on_action(cx.listener(Self::on_find))
            .on_action(cx.listener(Self::on_find_next))
            .on_action(cx.listener(Self::on_find_previous))
            .on_action(cx.listener(Self::on_close_find))
            .on_action(cx.listener(Self::on_open_result))
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .when(!self.reflow.managed(), |d| d.child(crate::page::measure_width(self.width, cx, move |this, width| {
                this.resize_page(width, breakpoint);
            })))
            .child(self.render_header(compact, cx))
            .child(
                h_flex()
                    .id("manual-body")
                    .key_context(PAGE_CONTEXT)
                    .track_focus(&self.focus)
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.reflow.column(crate::page::reflow::Side::Leading, (!compact).then(|| self.render_chapters(cx).into_any_element())))
                    .child(body),
            )
    }
}
