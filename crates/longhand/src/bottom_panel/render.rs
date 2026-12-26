//! Drawing the bottom panel: its tabs, the rows both tabs share, and the
//! `Render` that puts them together.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{BottomPanel, CONTEXT, Tab};
use crate::workspace::{FindInProject, ToggleBottomPanel};

/// Theme colors used while rendering, copied out so `cx` stays free.
#[derive(Clone, Copy)]
pub(crate) struct Colors {
    pub muted: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub selected_border: Hsla,
    pub border: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub added: Hsla,
    pub added_strong: Hsla,
    pub removed: Hsla,
    pub removed_strong: Hsla,
}

impl Colors {
    pub(crate) fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            muted: theme.muted_foreground,
            hover: theme.list_hover,
            selected: theme.list_active,
            selected_border: theme.list_active_border,
            border: theme.border,
            warning: theme.warning,
            danger: theme.danger,
            added: theme.green.opacity(0.14),
            added_strong: theme.green.opacity(0.38),
            removed: theme.red.opacity(0.14),
            removed_strong: theme.red.opacity(0.38),
        }
    }
}

// ---- Rendering ------------------------------------------------------------

impl BottomPanel {
    fn render_tabs(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let tab = |tab: Tab, label: &'static str, count: usize, cx: &mut Context<Self>| {
            let active = self.tab == tab;
            let tooltip = match tab {
                Tab::Highlights => "Browse highlights by color".into(),
                Tab::Search => crate::keys::tooltip("Find and replace in the whole novel", &FindInProject, cx),
            };
            crate::choice_button::tab(tab.key(), label, active, cx)
                .debug_selector(move || format!("bottom-tab-{}", tab.key()))
                .px_2()
                .when(count > 0, |this| this.child(div().font_normal().text_color(c.muted).child(count.to_string())))
                .tooltip(tooltip)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_tab(tab, cx);
                    this.focus(window, cx);
                }))
        };
        h_flex()
            .flex_none()
            .h(px(30.))
            .pl_1()
            .pr_1()
            .gap_1()
            .items_center()
            .text_xs()
            .border_b_1()
            .border_color(c.border)
            .child(tab(Tab::Search, "Search", self.search.as_ref().map_or(0, |s| s.read(cx).results().total), cx))
            .child(tab(Tab::Highlights, "Highlights", self.highlights.len(), cx))
            .child(div().flex_1())
            .child(
                Button::new("bottom-panel-close")
                    .ghost()
                    .xsmall()
                    // `IconName` doesn't have it.
                    .icon(Icon::empty().path("icons/panel-bottom-close.svg"))
                    .tooltip(crate::keys::tooltip("Hide bottom panel", &ToggleBottomPanel, cx))
                    .on_click(|_, window, cx| window.dispatch_action(ToggleBottomPanel.boxed_clone(), cx)),
            )
            .into_any_element()
    }

}

pub(crate) fn empty(message: &'static str, c: Colors) -> AnyElement {
    div().px_3().py_2().text_sm().text_color(c.muted).child(message).into_any_element()
}

pub(super) fn group_header(title: String, c: Colors) -> AnyElement {
    div()
        .px_2()
        .pt_1p5()
        .pb_0p5()
        .text_xs()
        .font_semibold()
        .text_color(c.muted)
        .truncate()
        .child(title)
        .into_any_element()
}

/// A selectable row: highlighted when selected, more so with focus.
pub(crate) fn list_row(id: impl Into<ElementId>, selected: bool, focused: bool, c: Colors) -> Stateful<Div> {
    div()
        .id(id)
        .mx_1()
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
        .when(selected, |this| {
            this.bg(c.selected).when(focused, |this| this.border_color(c.selected_border))
        })
}

impl Render for BottomPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Colors::new(cx);
        let focused = self.focus.contains_focused(window, cx);
        let tabs = self.render_tabs(c, cx);
        let body = match self.tab {
            Tab::Highlights => self.render_highlights(focused, c, cx),
            Tab::Search => match &self.search {
                Some(search) => search.clone().into_any_element(),
                None => empty("", c),
            },
        };
        let theme = cx.theme();
        v_flex()
            .id("bottom-panel")
            // The Search tab has key contexts of its own: the panel's
            // single-key bindings would otherwise take what is typed in
            // its fields.
            .when(self.tab != Tab::Search, |this| this.key_context(CONTEXT))
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_previous))
            .on_action(cx.listener(Self::on_select_first))
            .on_action(cx.listener(Self::on_select_last))
            .on_action(cx.listener(Self::on_activate))
            .on_action(cx.listener(Self::on_next_tab))
            .on_action(cx.listener(Self::on_previous_tab))
            .size_full()
            .bg(theme.sidebar)
            .text_color(theme.foreground)
            .border_t_1()
            .border_color(theme.border)
            .child(tabs)
            .child(div().flex_1().min_h_0().child(body))
    }
}
