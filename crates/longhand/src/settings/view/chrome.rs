//! The chrome of a settings view: header with search, left rail with page
//! sections and optional manuscript selector, and the broken-file banner.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{SEARCH_CONTEXT, SettingsView};

impl SettingsView {
    pub(super) fn render_pages(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let searching = !self.query.trim().is_empty();
        let mut list = v_flex().flex_1().min_h_0().py_2().gap_0p5();
        let mut last_section: Option<&'static str> = None;
        for (ix, page) in super::bindings_page::pages(self.scope).into_iter().enumerate() {
            let section = crate::settings::registry::page_section(self.scope, page);
            if section != last_section {
                if last_section.is_some() {
                    list = list.child(div().mx_3().my_2().h(px(1.)).bg(theme.border));
                }
                if let Some(title) = section {
                    list = list.child(
                        div()
                            .px_3()
                            .pt_1()
                            .pb_1()
                            .text_xs()
                            .font_semibold()
                            .text_color(theme.muted_foreground)
                            .child(title.to_uppercase()),
                    );
                    if title == "This manuscript"
                        && let Some(selector) = self.source.book_selector(cx)
                    {
                        list = list.child(div().px_2().pb_1p5().child(selector));
                    }
                }
                last_section = section;
            }
            let current = !searching && page == self.page;
            list = list.child(
                div()
                    .id(("settings-page", ix))
                    .debug_selector(move || format!("settings-page-{page}"))
                    .px_3()
                    .py_1()
                    .mx_1()
                    .rounded_sm()
                    .text_sm()
                    .cursor_pointer()
                    .when(current, |this| this.bg(theme.list_active).font_semibold())
                    .hover(|this| this.bg(theme.list_hover))
                    .child(page)
                    // The click doesn't take the keyboard from the search
                    // field (which would flash it out of focus and back).
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.show_page(page, window, cx);
                        this.keep_focus_in_view(window, cx);
                    })),
            );
        }
        v_flex()
            .flex_none()
            .w(px(210.))
            .h_full()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(list.overflow_y_scrollbar().id("settings-pages"))
    }

    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .flex_none()
            .gap_4()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(div().text_lg().font_semibold().child(self.title.clone().unwrap_or_else(|| self.scope.title().into())))
            .child(div().key_context(SEARCH_CONTEXT).w(px(360.)).child(Input::new(&self.search).small().cleanable(true)))
    }

    /// The file's problem, which makes the view read-only, with Start over.
    pub(super) fn render_problem(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let problem = self.source.problem(cx)?;
        let theme = cx.theme();
        let file = self.scope.file();
        let start_over = self.source.can_start_over().then(|| {
            Button::new("settings-start-over")
                .small()
                .label("Start over")
                .tooltip(format!("Rename {file} to {file}.broken and start from the defaults"))
                .on_click(cx.listener(|this, _, _, cx| this.start_over(cx)))
        });
        let restore = self.source.restore_label().map(|label| {
            Button::new("settings-restore")
                .small()
                .label(label)
                .on_click(cx.listener(|this, _, window, cx| this.source.clone().restore(window, cx)))
        });
        Some(
            v_flex()
                .gap_1()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(theme.danger)
                .child(
                    div()
                        .font_semibold()
                        .child(format!("{file} has a mistake, so these settings can't be changed until it's fixed.")),
                )
                .child(div().text_sm().text_color(theme.danger).child(problem))
                .child(div().text_sm().text_color(theme.muted_foreground).child(self.source.problem_help()))
                .children(start_over.map(|b| div().pt_1().child(b)))
                .children(restore.map(|b| div().pt_1().child(b)))
                .into_any_element(),
        )
    }
}
