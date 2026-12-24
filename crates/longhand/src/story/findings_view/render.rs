//! Drawing the Findings view: its header, then a line per finding and
//! heading, or what to do when there is nothing to list.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::finding::FindingStatus;

use super::model::{Item, Row};
use super::{CONTEXT, FindingsView};
use crate::empty_state::{Empty, Room};
use crate::story::colors::{finding_color, finding_icon};

/// The column of the kind's icon and word.
const KIND_W: f32 = 124.;

#[derive(Clone, Copy)]
struct Colors {
    fg: Hsla,
    muted: Hsla,
    border: Hsla,
    hover: Hsla,
    selected: Hsla,
    selected_border: Hsla,
    warning: Hsla,
    finding: Hsla,
}

impl Colors {
    fn of(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            border: theme.border,
            hover: theme.list_hover,
            selected: theme.list_active,
            selected_border: theme.list_active_border,
            warning: theme.warning,
            finding: finding_color(cx),
        }
    }
}

impl FindingsView {
    /// A line of the list: a click selects it, a double click opens it.
    fn line(&self, ix: usize, focused: bool, c: Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let selected = self.selected_index() == Some(ix);
        div()
            .id(("finding-line", ix))
            .debug_selector(move || format!("finding-line-{ix}"))
            .mx_2()
            .px_2()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
            .when(selected, |this| this.bg(c.selected).when(focused, |this| this.border_color(c.selected_border)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.focus.focus(window, cx);
                this.select_index(ix, cx);
                let heading = matches!(this.items.get(ix), Some(Item::Heading { .. }));
                if heading || event.click_count() == 2 {
                    this.open_selected(cx);
                }
            }))
    }

    /// What shows while nothing is listed: what findings are, or that the
    /// filters leave none.
    fn render_empty(&self, c: Colors, cx: &App) -> AnyElement {
        if self.rows.is_empty() {
            return Empty::Findings.render(Room::View, cx);
        }
        div().p_4().text_sm().text_color(c.muted).child("No findings match the filters above.").into_any_element()
    }
}

fn render_heading(status: FindingStatus, count: usize, expanded: bool, c: Colors) -> Div {
    use gpui_kit::component::IconName;
    let chevron = if expanded { IconName::ChevronDown } else { IconName::ChevronRight };
    h_flex()
        .py_1()
        .gap_1()
        .text_xs()
        .font_semibold()
        .text_color(c.muted)
        .child(Icon::new(chevron).xsmall())
        .child(status.label().to_uppercase())
        .child(div().font_normal().child(count.to_string()))
}

fn render_row(row: &Row, c: Colors, compact: bool) -> Div {
    let open = row.status.is_open();
    let mut details = vec![row.scene_names(), row.author.clone()];
    if let Some((_, name)) = &row.check {
        details.push(name.clone());
    }
    if row.check_changed {
        details.push("Check changed or removed".into());
    }
    if row.uncertain {
        details.push("Uncertain".into());
    }
    if let Some(reason) = &row.reason {
        details.push(format!("“{reason}”"));
    }
    let row_layout = if compact { v_flex().gap_1() } else { h_flex().gap_2().items_start() };
    row_layout
        .w_full()
        .min_w_0()
        .py_1p5()
        .child(
            h_flex()
                .flex_none()
                .when(!compact, |kind| kind.w(px(KIND_W)))
                .pt(px(1.))
                .gap_1p5()
                .text_xs()
                .text_color(c.muted)
                .child(Icon::new(finding_icon(row.kind)).small().text_color(if open { c.finding } else { c.muted }))
                .child(row.kind.label()),
        )
        .child(
            v_flex()
                .when(!compact, |body| body.flex_1())
                .min_w_0()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .text_color(if open { c.fg } else { c.muted })
                        .when(!compact, |text| text.line_clamp(3))
                        .child(row.summary.clone()),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .text_xs()
                        .text_color(c.muted)
                        .child(div().min_w_0().truncate().child(details.join(" · ")))
                        .when(row.changed, |this| {
                            this.child(
                                h_flex().flex_none().gap_1().text_color(c.warning).child("●").child("changed since"),
                            )
                        }),
                ),
        )
}

impl Render for FindingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Colors::of(cx);
        let focused = self.focus.contains_focused(window, cx);
        let toolbar = self.render_toolbar(window, cx);
        let lines: Vec<AnyElement> = (self.items.iter().enumerate())
            .filter_map(|(ix, item)| {
                let content = match item {
                    Item::Heading { status, count, expanded } => render_heading(*status, *count, *expanded, c),
                    Item::Finding(row) => render_row(self.rows.get(*row)?, c, self.width < window.rem_size() * 30.),
                };
                Some(self.line(ix, focused, c, cx).child(content).into_any_element())
            })
            .collect();
        let empty = lines.is_empty().then(|| self.render_empty(c, cx));
        let list = div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("findings-list")
                    .size_full()
                    .py_2()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(lines),
            )
            .vertical_scrollbar(&self.scroll);
        v_flex()
            .size_full()
            .relative()
            .child(crate::story::measure_width(self.width, cx, |view, width| view.width = width))
            .bg(cx.theme().background)
            .text_color(c.fg)
            .border_color(c.border)
            .child(toolbar)
            // The keys are the list's, not the header's: its dropdown is
            // typed in.
            .child(
                div()
                    .id("findings_view")
                    .key_context(CONTEXT)
                    .track_focus(&self.focus)
                    .on_action(cx.listener(Self::on_select_next))
                    .on_action(cx.listener(Self::on_select_previous))
                    .on_action(cx.listener(Self::on_select_first))
                    .on_action(cx.listener(Self::on_select_last))
                    .on_action(cx.listener(Self::on_page_down))
                    .on_action(cx.listener(Self::on_page_up))
                    .on_action(cx.listener(Self::on_open_selected))
                    .on_action(cx.listener(Self::on_cycle_status))
                    .on_action(cx.listener(Self::on_filter_kind))
                    .on_action(cx.listener(|this, _: &super::FilterCheck, window, cx| this.pick_check(window, cx)))
                    .on_action(cx.listener(Self::on_toggle_in_scene))
                    .flex_1()
                    .min_h_0()
                    .children(empty)
                    .child(list),
            )
    }
}
