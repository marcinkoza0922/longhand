//! Drawing the manual: the chapter list, the toolbar (back, forward, find)
//! and the page, one Markdown view per section.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::chapters;
use super::find::reveal_line;
use super::{Back, CONTEXT, CloseFind, Find, FindNext, FindPrevious, Forward, MEASURE, ManualView, PAGE_CONTEXT};
use crate::keys;

impl ManualView {
    fn render_chapters(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, accent, selected_bg) = (theme.muted_foreground, theme.foreground, theme.list_active);
        let top = self.current_section();
        let mut list = v_flex().size_full().py_2().gap_0p5();
        for (ix, chapter) in chapters().iter().enumerate() {
            let current = ix == self.chapter;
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
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to_place(ix, None, true, cx))),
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
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let chapter = this.chapter;
                                this.go_to_place(chapter, Some(&anchor), true, cx);
                            })),
                    );
                }
            }
        }
        v_flex()
            .flex_none()
            .w(px(240.))
            .h_full()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(div().px_3().pt_2().text_xs().text_color(muted).child("MANUAL"))
            .child(div().flex_1().min_h_0().child(list.overflow_y_scrollbar().id("manual-chapters")))
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let tip = |label: &str, action: &dyn Action| keys::tooltip(label, action, cx);
        let button = |id: &'static str, label: &'static str, tooltip: SharedString, action: Box<dyn Action>| {
            Button::new(id)
                .ghost()
                .xsmall()
                .label(label)
                .tooltip(tooltip)
                .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
        };
        let count = match (self.matches.len(), self.current) {
            (0, _) => "No matches".to_owned(),
            (n, Some(c)) => format!("{} of {n}", c + 1),
            (n, None) => format!("{n} matches"),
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
            .gap_1()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .child(
                button("manual-back", "Back", back, Box::new(Back))
                    .disabled(self.back.is_empty()),
            )
            .child(
                button("manual-forward", "Forward", forward, Box::new(Forward))
                    .disabled(self.forward.is_empty()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .px_2()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(self.shown_chapter().title.clone()),
            )
            .when(self.find_open, |this| {
                this.child(div().w(px(220.)).child(Input::new(&self.find).small()))
                    .child(div().text_xs().text_color(theme.muted_foreground).child(count))
                    .child(button(
                        "manual-find-previous",
                        "Previous",
                        tip("Previous match", &FindPrevious),
                        Box::new(FindPrevious),
                    ))
                    .child(button("manual-find-next", "Next", tip("Next match", &FindNext), Box::new(FindNext)))
                    .child(button("manual-find-close", "Close", tip("Stop finding", &CloseFind), Box::new(CloseFind)))
            })
            .when(!self.find_open, |this| {
                this.child(button("manual-find", "Find", tip("Find in this chapter", &Find), Box::new(Find)))
            })
            .child(button(
                "manual-search",
                "Search the manual",
                tip("Search every chapter", &crate::picker::Manual),
                Box::new(crate::picker::Manual),
            ))
    }

    fn render_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let scroll = self.scroll.clone();
        let parts = self.parts.iter().map(|part| {
            let this = this.clone();
            let scroll = scroll.clone();
            // The sections are the scrolled element's own children, so the
            // scroll handle can scroll to each.
            div().w_full().max_w(px(MEASURE)).px_8().pb_2().child(
                TextView::new(&part.state)
                    .on_link_click(move |url, _, _, cx| {
                        this.update(cx, |view, cx| view.follow_link(url, cx)).ok();
                    })
                    .on_reveal(move |line, window, _| reveal_line(&scroll, line, window)),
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
    }
}

impl Render for ManualView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A new keymap (another preset, the writer's file reloaded): write
        // the page's keys again.
        let version = cx.key_bindings().borrow().version();
        if self.keymap != Some(version) {
            let place = self.place();
            self.load_chapter(self.chapter, cx);
            self.pending = Some(place.section.min(self.parts.len().saturating_sub(1)));
        }
        // Scroll to the section asked for once every section is parsed, so
        // the ones above it have their heights.
        if let Some(section) = self.pending {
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
        if self.find_dirty && self.find_open {
            self.update_matches(cx);
        }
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
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.render_toolbar(cx))
            .child(
                h_flex()
                    .id("manual-body")
                    .key_context(PAGE_CONTEXT)
                    .track_focus(&self.focus)
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_chapters(cx))
                    .child(self.render_page(cx)),
            )
    }
}
