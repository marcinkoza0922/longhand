//! Drawing the panes: the open document, or two beside each other with a line
//! between them that can be dragged. With two, each has a header that names
//! its document, marks the one that leads, and closes it.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::panels::MIN_EDITOR_WIDTH;
use super::super::{ClosePane, Workspace};
use super::Pane;

/// How much of the width the left pane can have at most, and the right one.
const MAX_SPLIT: f32 = 0.85;

impl Workspace {
    /// The editor area, `width` wide: what is open, in one pane or two.
    pub(in crate::workspace) fn render_panes(&self, width: Pixels, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(beside) = self.beside.as_deref().filter(|_| self.shows_both()) else {
            return self.render_pane(&self.pane, None, window, cx);
        };
        let (left, right) = if self.lead_right { (beside, &self.pane) } else { (&self.pane, beside) };
        let split = self.panels.pane_split().clamp(1. - MAX_SPLIT, MAX_SPLIT);
        let this = cx.entity().downgrade();
        let min = MIN_EDITOR_WIDTH.min(width / 2.);
        h_resizable("panes")
            .with_state(self.panels.pane_columns())
            .child(resizable_panel().size(width * split).size_range(min..Pixels::MAX).child(self.render_pane(
                left,
                Some("left"),
                window,
                cx,
            )))
            .child(resizable_panel().size_range(min..Pixels::MAX).child(self.render_pane(right, Some("right"), window, cx)))
            .on_resize(move |_, _, cx| {
                this.update(cx, |this, cx| this.on_panes_dragged(cx)).ok(); // closing
            })
            .into_any_element()
    }

    /// One pane, with a header if it is one of two.
    fn render_pane(&self, pane: &Pane, side: Option<&'static str>, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let leads = std::ptr::eq(pane, &self.pane);
        let handle = pane.focus.clone();
        let content = self.render_doc(pane.open.as_ref(), cx);
        let content = self.reading_context(pane, content, window, cx);
        v_flex()
            .id(side.map_or("pane", |side| if side == "left" { "pane-left" } else { "pane-right" }))
            .size_full()
            .when_some(side, |this, side| this.debug_selector(move || format!("pane-{side}")))
            .track_focus(&pane.focus)
            // Before whatever is clicked acts: it acts in the pane that leads.
            .when(!leads, |this| {
                this.capture_any_mouse_down(cx.listener(move |this, _, window, cx| {
                    this.keyboard_in(&handle, window, cx);
                }))
            })
            .children(side.map(|side| self.render_pane_header(pane, side, leads, cx)))
            .child(div().flex_1().min_h_0().w_full().child(content))
            .into_any_element()
    }

    fn render_pane_header(
        &self,
        pane: &Pane,
        side: &'static str,
        leads: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let title = pane.target().and_then(|target| self.title_of(target)).unwrap_or_default();
        let theme = cx.theme();
        let (color, line) = match leads {
            true => (theme.foreground, theme.primary),
            false => (theme.muted_foreground, theme.border),
        };
        h_flex()
            .debug_selector(move || format!("pane-header-{side}"))
            .flex_none()
            .w_full()
            .h(px(28.))
            .pl_3()
            .pr_1()
            .gap_2()
            .bg(theme.sidebar)
            .border_b_1()
            .border_color(line)
            .text_sm()
            .text_color(color)
            .child(div().flex_1().min_w_0().truncate().child(title))
            .when(!pane.is_saved(), |this| {
                this.child(div().flex_none().text_xs().text_color(theme.danger).child("● Not saved"))
            })
            .child(
                div().debug_selector(move || format!("close-pane-{side}")).flex_none().child(
                    Button::new(if side == "left" { "close-pane-left" } else { "close-pane-right" })
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .tooltip(crate::keys::tooltip("Close pane", &ClosePane, cx))
                        // The press made this the pane that leads.
                        .on_click(cx.listener(|this, _, window, cx| this.close_pane(window, cx))),
                ),
            )
    }
}
