//! Drawing the bottom panel: its tabs, the rows both tabs share, and the
//! `Render` that puts them together.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{BottomPanel, CONTEXT, Tab};
use crate::workspace::{FindInProject, ShowDiagnostics, ShowHistory, ShowReview, ToggleBottomPanel};

/// Theme colors used while rendering, copied out so `cx` stays free.
#[derive(Clone, Copy)]
pub(crate) struct Colors {
    pub fg: Hsla,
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
    pub(super) fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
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
    /// The same list and comparison keep their selection and scroll offsets
    /// when the sidebars leave too little space to show both at once.
    pub(super) fn comparison(
        &self,
        list: impl IntoElement,
        detail: AnyElement,
        position: (usize, usize),
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let content = div()
            .id("comparison")
            .debug_selector(|| "comparison".into())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.detail_scroll)
            .child(detail)
            .vertical_scrollbar(&self.detail_scroll);
        if !self.compact {
            return h_flex()
                .size_full()
                .items_start()
                .child(div().h_full().w(relative(0.38)).min_w(px(260.)).max_w(px(520.)).border_r_1().border_color(c.border).child(list))
                .child(div().h_full().flex_1().min_w_0().child(content))
                .into_any_element();
        }
        let (index, len) = position;
        if self.browsing || len == 0 {
            return list.into_any_element();
        }
        let back = Button::new("back-to-list")
            .xsmall()
            .ghost()
            .label("← Back to list")
            .tooltip("Show the list (Backspace)")
            .on_click(cx.listener(|this, _, window, cx| {
                this.browsing = true;
                this.focus(window, cx);
                cx.notify();
            }));
        let bar = h_flex()
            .flex_none()
            .px_2()
            .gap_2()
            .text_xs()
            .text_color(c.muted)
            .child(div().debug_selector(|| "back-to-list".into()).child(back))
            .child(format!("{} of {len}", index + 1))
            .child(div().flex_1())
            .when(self.tab == Tab::Review, |bar| {
                bar.child(Button::new("review-open").xsmall().ghost().label("Open")
                    .on_click(cx.listener(|this, _, window, cx| this.activate(window, cx))))
            });
        v_flex().size_full().child(bar).child(div().flex_1().min_h_0().child(content)).into_any_element()
    }

    fn render_tabs(&self, diagnostics: usize, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let proposals = self.proposal_count();
        let notes = self.review.len() - proposals;
        let tab = |tab: Tab, label: &'static str, count: usize, cx: &mut Context<Self>| {
            let active = self.tab == tab;
            let tooltip = match tab {
                Tab::Review => crate::keys::tooltip("Proposals, comments, suggestions and stale items", &ShowReview, cx),
                Tab::Diagnostics => crate::keys::tooltip("Spelling and grammar in the open scene", &ShowDiagnostics, cx),
                Tab::History => crate::keys::tooltip("Commits of the open document or the whole project", &ShowHistory, cx),
                Tab::Search => crate::keys::tooltip("Find and replace in the whole novel", &FindInProject, cx),
            };
            h_flex()
                .id(tab.key())
                .debug_selector(move || format!("bottom-tab-{}", tab.key()))
                .h_full()
                .px_2()
                .gap_1p5()
                .border_b_2()
                .border_color(if active { c.selected_border } else { transparent_black() })
                .text_color(if active { c.fg } else { c.muted })
                .cursor_pointer()
                .hover(|s| s.text_color(c.fg))
                .child(label)
                .when(count > 0, |this| this.child(div().text_color(c.muted).child(count.to_string())))
                .tooltip(crate::keys::tip(tooltip))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_tab(tab, cx);
                    this.focus(window, cx);
                }))
        };
        h_flex()
            .flex_none()
            .h(px(28.))
            .pl_1()
            .pr_1()
            .gap_1()
            .text_xs()
            .border_b_1()
            .border_color(c.border)
            .child(tab(Tab::Review, "REVIEW", proposals + notes, cx))
            .child(tab(Tab::Diagnostics, if self.compact { "SPELLING" } else { "SPELLING AND GRAMMAR" }, diagnostics, cx))
            .child(tab(Tab::History, "HISTORY", 0, cx))
            .child(tab(Tab::Search, "SEARCH", self.search.as_ref().map_or(0, |s| s.read(cx).results().total), cx))
            .child(div().flex_1())
            .child(
                Button::new("bottom-panel-close")
                    .ghost()
                    .xsmall()
                    // `IconName` doesn't have it.
                    .icon(Icon::empty().path("icons/panel-bottom-close.svg"))
                    .tooltip(crate::keys::tooltip("Hide the panel", &ToggleBottomPanel, cx))
                    .on_click(|_, window, cx| window.dispatch_action(ToggleBottomPanel.boxed_clone(), cx)),
            )
            .into_any_element()
    }

}

pub(super) fn empty(message: &'static str, c: Colors) -> AnyElement {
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
pub(super) fn list_row(id: impl Into<ElementId>, selected: bool, focused: bool, c: Colors) -> Stateful<Div> {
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
        let diagnostics = self.diagnostic_rows(cx);
        let tabs = self.render_tabs(diagnostics.len(), c, cx);
        let body = match self.tab {
            Tab::Review => self.render_review(focused, c, cx),
            Tab::Diagnostics => self.render_diagnostics(diagnostics, focused, c, cx),
            Tab::History => self.render_history(focused, c, cx),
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
            .when(self.compact && matches!(self.tab, Tab::Review | Tab::History), |panel| {
                panel.on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "backspace" {
                        this.browsing = true;
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
            })
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_previous))
            .on_action(cx.listener(Self::on_select_first))
            .on_action(cx.listener(Self::on_select_last))
            .on_action(cx.listener(Self::on_activate))
            .on_action(cx.listener(Self::on_next_tab))
            .on_action(cx.listener(Self::on_previous_tab))
            .on_action(cx.listener(Self::on_toggle_history_scope))
            .on_action(cx.listener(Self::on_toggle_history_compare))
            .size_full()
            .bg(theme.sidebar)
            .text_color(theme.foreground)
            .border_t_1()
            .border_color(theme.border)
            .child(tabs)
            .child(div().flex_1().min_h_0().child(body))
    }
}
