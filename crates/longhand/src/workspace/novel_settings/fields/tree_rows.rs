//! Pure row builders for the left-hand schema tree.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;

use super::Page;

/// Convert a tree nesting depth into left padding without `as` casts.
pub(super) fn depth_px(base: f32, depth: usize, step: f32) -> Pixels {
    px(base + f32::lossy_from(depth) * step)
}

impl Page {
    #[expect(clippy::too_many_arguments, reason = "root tree row builder")]
    pub(super) fn root_row(
        &self,
        key: &'static str,
        selector: &'static str,
        label: &'static str,
        icon_path: SharedString,
        color: Hsla,
        expanded: bool,
        selected: bool,
        action: Option<Button>,
        on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let chevron = if expanded { IconName::ChevronDown } else { IconName::ChevronRight };
        h_flex()
            .id(SharedString::from(format!("tree-root-{key}")))
            .debug_selector(move || selector.into())
            .px_2()
            .py_1()
            .mx_1()
            .gap_1()
            .rounded_sm()
            .cursor_pointer()
            .when(selected, |row| row.bg(theme.list_active))
            .hover(|row| row.bg(theme.list_hover))
            .on_click(on_select)
            .child(
                div()
                    .id(SharedString::from(format!("tree-toggle-{key}")))
                    .p_0p5()
                    .rounded_sm()
                    .hover(|d| d.bg(theme.secondary))
                    .child(Icon::new(chevron).xsmall().text_color(theme.muted_foreground))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_tree(key.into(), false, cx);
                    })),
            )
            .child(Icon::empty().path(icon_path).small().text_color(color))
            .child(div().flex_1().min_w_0().text_sm().font_semibold().text_color(color).truncate().child(label))
            .children(action)
            .into_any_element()
    }

    #[expect(clippy::too_many_arguments, reason = "branch tree row builder")]
    pub(super) fn branch_row(
        &self,
        key: &str,
        selector: String,
        depth: usize,
        label: &str,
        badge: Option<&str>,
        icon_path: SharedString,
        color: Hsla,
        expanded: bool,
        selected: bool,
        action: Option<Button>,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let indent = depth_px(8., depth, 14.);
        let chevron = if expanded { IconName::ChevronDown } else { IconName::ChevronRight };
        h_flex()
            .id(SharedString::from(format!("tree-node-{key}")))
            .debug_selector(move || selector)
            .pl(indent)
            .pr_2()
            .py_0p5()
            .mx_1()
            .gap_1()
            .rounded_sm()
            .cursor_pointer()
            .when(selected, |row| row.bg(theme.list_active).font_semibold())
            .hover(|row| row.bg(theme.list_hover))
            .on_click(on_select)
            .child(
                div()
                    .id(SharedString::from(format!("tree-toggle-{key}")))
                    .p_0p5()
                    .rounded_sm()
                    .hover(|d| d.bg(theme.secondary))
                    .child(Icon::new(chevron).xsmall().text_color(theme.muted_foreground))
                    .on_click(on_toggle),
            )
            .child(Icon::empty().path(icon_path).xsmall().text_color(color))
            .child(div().flex_1().min_w_0().text_sm().truncate().child(label.to_owned()))
            .children(badge.map(|b| {
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(b.to_owned())
            }))
            .children(action)
            .into_any_element()
    }

    #[expect(clippy::too_many_arguments, reason = "field tree row builder")]
    pub(super) fn field_row(
        &self,
        id: &str,
        indent: Pixels,
        label: &str,
        kind: &str,
        selected: bool,
        is_new: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        theme: &component::Theme,
    ) -> AnyElement {
        h_flex()
            .id(SharedString::from(id.to_owned()))
            .pl(indent)
            .pr_2()
            .py_0p5()
            .mx_1()
            .gap_1p5()
            .rounded_sm()
            .cursor_pointer()
            .when(selected, |row| row.bg(theme.list_active).font_semibold())
            .hover(|row| row.bg(theme.list_hover))
            .on_click(on_click)
            .child(
                div()
                    .text_xs()
                    .text_color(if is_new { theme.blue } else { theme.muted_foreground })
                    .child(if is_new { "+" } else { "•" }),
            )
            .child(div().flex_1().min_w_0().text_xs().truncate().child(label.to_owned()))
            .child(div().flex_none().text_xs().text_color(theme.muted_foreground).child(kind.to_owned()))
            .into_any_element()
    }
}
