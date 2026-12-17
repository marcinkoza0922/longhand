//! Pure row builders for the left-hand schema tree, with drop marks and
//! distinct Manuscript styling.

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

/// Visual drop indicator drawn on a tree row during drag-and-drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DropMark {
    None,
    Before,
    Into,
    After,
}

/// Styling options for a branch row in the schema tree.
pub(super) struct BranchStyle {
    pub(super) icon_path: SharedString,
    pub(super) icon_color: Hsla,
    pub(super) label_color: Option<Hsla>,
    pub(super) manuscript_pill: Option<Hsla>,
    pub(super) count_badge: Option<String>,
    pub(super) drop_mark: DropMark,
}

/// Compact pill marking a Manuscript-role level.
pub(super) fn manuscript_pill(color: Hsla) -> Div {
    div()
        .flex_none()
        .px_1p5()
        .py(px(1.))
        .rounded_sm()
        .border_1()
        .border_color(color.opacity(0.4))
        .bg(color.opacity(0.12))
        .text_xs()
        .font_medium()
        .text_color(color)
        .child("Manuscript")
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
        drop_into: bool,
        action: Option<Button>,
        on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let chevron = if expanded { IconName::ChevronDown } else { IconName::ChevronRight };
        h_flex()
            .id(SharedString::from(format!("tree-root-{key}")))
            .debug_selector(move || selector.into())
            .relative()
            .px_2()
            .py_1()
            .mx_1()
            .gap_1()
            .rounded_sm()
            .cursor_pointer()
            .when(selected, |row| row.bg(theme.list_active))
            .when(drop_into, |row| row.bg(theme.drop_target))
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
    }

    #[expect(clippy::too_many_arguments, reason = "branch tree row builder")]
    pub(super) fn branch_row(
        &self,
        key: &str,
        selector: String,
        depth: usize,
        label: &str,
        style: BranchStyle,
        expandable: bool,
        expanded: bool,
        selected: bool,
        action: Option<Button>,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let indent = depth_px(8., depth, 14.);
        let chevron = if expanded { IconName::ChevronDown } else { IconName::ChevronRight };
        let toggle = if expandable {
            let toggle_sel = format!("tree-toggle-{key}");
            div()
                .id(SharedString::from(toggle_sel.clone()))
                .debug_selector(move || toggle_sel)
                .p_0p5()
                .rounded_sm()
                .hover(|d| d.bg(theme.secondary))
                .child(Icon::new(chevron).xsmall().text_color(theme.muted_foreground))
                .on_click(on_toggle)
                .into_any_element()
        } else {
            div().w(px(16.)).flex_none().into_any_element()
        };
        let label_el = div()
            .flex_1()
            .min_w_0()
            .text_sm()
            .truncate()
            .when_some(style.label_color, |d, c| d.text_color(c).font_semibold())
            .child(label.to_owned());
        let line_color = theme.drag_border;
        let line = || div().absolute().left(indent).right_1().h(px(2.)).bg(line_color);
        h_flex()
            .id(SharedString::from(format!("tree-node-{key}")))
            .debug_selector(move || selector)
            .relative()
            .pl(indent)
            .pr_2()
            .py_0p5()
            .mx_1()
            .gap_1()
            .rounded_sm()
            .cursor_pointer()
            .when(selected, |row| row.bg(theme.list_active).font_semibold())
            .when(style.drop_mark == DropMark::Into, |row| row.bg(theme.drop_target))
            .hover(|row| row.bg(theme.list_hover))
            .on_click(on_select)
            .child(toggle)
            .child(Icon::empty().path(style.icon_path).xsmall().text_color(style.icon_color))
            .child(label_el)
            .children(style.manuscript_pill.map(manuscript_pill))
            .children(style.count_badge.map(|b| {
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(b)
            }))
            .children(action)
            .when(style.drop_mark == DropMark::Before, |row| row.child(line().top(px(-1.))))
            .when(style.drop_mark == DropMark::After, |row| row.child(line().bottom(px(-1.))))
    }
}
