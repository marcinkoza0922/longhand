//! The chart of words a day for the last [`CHART_DAYS`] days, against the
//! daily goal, with a tooltip for each day.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::civil::Date;
use longhand_core::num::{LossyFrom as _, LossyInto as _};
use longhand_core::stats::{self, DayTotal};

use super::render::{Colors, section};
use super::text::{format_u64, short_date, signed};
use super::{CHART_DAYS, CHART_H, ProgressView};
use crate::workspace::format_count;

impl ProgressView {
    pub(super) fn render_chart(&self, c: Colors) -> Div {
        let p = &self.data.progress;
        let days = stats::last_days(&p.days, p.today, CHART_DAYS);
        let max_day = f64::lossy_from(days.iter().map(|(_, d)| d.net()).max().unwrap_or(0).max(0));
        let goal = p.daily.map(f64::lossy_from);
        let top = nice_max(max_day.max(goal.unwrap_or(0.) * 1.15));
        let daily = p.daily;
        let bars = days.iter().enumerate().map(|(ix, (date, day))| {
            let net = day.net();
            let met = daily.is_some_and(|g| net >= i64::lossy_from(g)) || (daily.is_none() && net > 0);
            let height = if top > 0. { f32::lossy_from(f64::lossy_from(net.max(0)) / top) } else { 0. };
            let tip = day_tooltip(*date, day, daily);
            let bar = div().w_full().h(relative(height)).min_h(px(if net != 0 { 2. } else { 0. })).rounded_t(px(2.));
            let bar = match net {
                n if n < 0 => bar.bg(c.danger),
                _ if met => bar.bg(c.met.opacity(0.8)),
                _ => bar.bg(c.bar),
            };
            div()
                .id(("progress-day", ix))
                .flex_1()
                .h_full()
                .flex()
                .items_end()
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .child(bar)
        });
        // The goal: a line across the bars, its number on the axis.
        let goal_at = goal.filter(|_| top > 0.).map(|g| (g, f32::lossy_from(g / top)));
        let goal_line = goal_at.map(|(_, at)| {
            div().absolute().left_0().right_0().bottom(relative(at)).h(px(0.)).border_t_1().border_color(c.goal)
        });
        let goal_label = goal_at.map(|(g, at)| {
            div()
                .absolute()
                .right_0()
                .bottom(relative(at))
                .mb(px(-7.))
                .text_xs()
                .font_semibold()
                .text_color(c.fg)
                .child(format_count(g.lossy_into()))
        });
        let labels = days.iter().enumerate().map(|(ix, (date, _))| {
            // Every week back from today.
            let shown = (days.len() - 1 - ix).is_multiple_of(7);
            div().flex_1().flex().justify_center().whitespace_nowrap().when(shown, |this| {
                this.child(if ix + 1 == days.len() { "Today".to_owned() } else { short_date(*date) })
            })
        });
        let axis = |text: String| div().text_xs().text_color(c.muted).child(text);
        let swatch = |color: Hsla| div().size(px(8.)).rounded_sm().bg(color);
        let legend = h_flex()
            .gap_4()
            .text_xs()
            .text_color(c.muted)
            .child(h_flex().gap_1().child(swatch(c.met.opacity(0.8))).child(match daily {
                Some(_) => "met the daily goal",
                None => "words written",
            }))
            .when(daily.is_some(), |this| {
                this.child(h_flex().gap_1().child(swatch(c.bar)).child("below it")).child(
                    h_flex()
                        .gap_1()
                        .child(div().w(px(12.)).h(px(0.)).border_t_1().border_color(c.goal))
                        .child(format!("daily goal, {} words", format_u64(daily.unwrap_or(0)))),
                )
            })
            .child(h_flex().gap_1().child(swatch(c.danger)).child("more removed than added"));
        section("Words a day, last 30 days", c).child(
            h_flex()
                .gap_2()
                .items_start()
                .child(
                    div()
                        .relative()
                        .h(px(CHART_H))
                        .w(px(44.))
                        // Unless the goal's number would sit on it.
                        .when(goal_at.is_none_or(|(_, at)| at < 0.8), |this| {
                            this.child(div().absolute().top_0().right_0().child(axis(format_count(top.lossy_into()))))
                        })
                        .child(div().absolute().bottom_0().right_0().child(axis("0".into())))
                        .children(goal_label),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .gap_1()
                        .child(
                            div()
                                .relative()
                                .h(px(CHART_H))
                                .border_b_1()
                                .border_color(c.border)
                                .child(h_flex().size_full().items_end().gap(px(3.)).children(bars))
                                .children(goal_line),
                        )
                        .child(h_flex().gap(px(3.)).text_xs().text_color(c.muted).children(labels))
                        .child(legend.pt_1()),
                ),
        )
    }
}

/// A round number at or above `n` for the top of the chart.
pub(super) fn nice_max(n: f64) -> f64 {
    if n <= 0. {
        return 0.;
    }
    // At most five steps of 1, 2, 2.5 or 5 times a power of ten.
    let least = n / 5.;
    let magnitude = 10f64.powf(least.log10().floor());
    let step = [1., 2., 2.5, 5., 10.].into_iter().map(|m| m * magnitude).find(|s| *s >= least).unwrap_or(least);
    (n / step).ceil() * step
}

fn day_tooltip(date: Date, day: &DayTotal, daily: Option<u64>) -> SharedString {
    let mut text = format!("{}: {} words", short_date(date), signed(day.net()));
    if day.sessions > 0 {
        let sessions = if day.sessions == 1 { "session".to_owned() } else { format!("{} sessions", day.sessions) };
        text.push_str(&format!(
            " (+{} / −{}, {sessions})",
            format_u64(day.added),
            format_u64(day.removed)
        ));
    }
    if let Some(goal) = daily {
        text.push_str(if day.net() >= i64::lossy_from(goal) { ", goal met" } else { "" });
    }
    text.into()
}
