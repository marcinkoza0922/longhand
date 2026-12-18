//! Interactive Date Sync / Converter in the calendar editor's right sidebar:
//! pick any date in this calendar and immediately see its equivalent in every
//! synced calendar (e.g. Gregorian, Julian, Chinese, or alternate fictional
//! calendars with the same day length), plus any holidays falling on that day.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::CalendarSystem;

use super::CalendarEditor;
use super::preview::{self, Conversion, Preview};

pub(super) struct DateConverter {
    pub year: Entity<InputState>,
    pub month: Entity<InputState>,
    pub day: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl DateConverter {
    pub fn new(system: CalendarSystem, window: &mut Window, cx: &mut Context<CalendarEditor>) -> Self {
        let default_year = preview::default_sample_year(system);
        let mk = |value: String, placeholder: &'static str, window: &mut Window, cx: &mut Context<CalendarEditor>| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value));
            let sub = cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.update_preview(cx);
                }
            });
            (input, sub)
        };
        let (year, s1) = mk(default_year.to_string(), "Year", window, cx);
        let (month, s2) = mk("1".into(), "Mo", window, cx);
        let (day, s3) = mk("1".into(), "Day", window, cx);
        Self { year, month, day, _subscriptions: vec![s1, s2, s3] }
    }

    pub fn parsed_year(&self, cx: &App) -> Option<i64> {
        self.year.read(cx).value().trim().parse().ok()
    }

    pub fn parsed_date(&self, cx: &App) -> Result<(i64, u32, u32), String> {
        let y: i64 = self
            .year
            .read(cx)
            .value()
            .trim()
            .parse()
            .map_err(|_| "Enter a year number to convert.".to_owned())?;
        let m: u32 = self
            .month
            .read(cx)
            .value()
            .trim()
            .parse()
            .map_err(|_| "Enter a month number (1 or more).".to_owned())?;
        let d: u32 = self
            .day
            .read(cx)
            .value()
            .trim()
            .parse()
            .map_err(|_| "Enter a day number (1 or more).".to_owned())?;
        Ok((y, m, d))
    }

    pub fn evaluate(&self, id: &Slug, preview: &Preview, cx: &App) -> Result<Conversion, String> {
        let (y, m, d) = self.parsed_date(cx)?;
        preview::convert_date(&preview.calendars, id, y, m, d)
    }

    pub fn render(&self, id: &Slug, preview: &Preview, cx: &App) -> Div {
        let theme = cx.theme();
        let (muted, border, danger, bg) = (theme.muted_foreground, theme.border, theme.danger, theme.secondary);
        let result = self.evaluate(id, preview, cx);
        let field = |label: &'static str, width: f32, input: &Entity<InputState>| {
            v_flex()
                .w(px(width))
                .gap_0p5()
                .child(div().text_xs().text_color(muted).child(label))
                .child(Input::new(input).small().aria_label(label))
        };
        let body = match result {
            Err(err) => v_flex().child(div().text_xs().text_color(danger).child(err)),
            Ok(conv) => {
                let mut rows = v_flex().gap_1();
                let mut header = conv.formatted;
                if let Some(wd) = conv.weekday {
                    header = format!("{header} · {wd}");
                }
                rows = rows.child(div().text_sm().font_semibold().child(header));
                if let Some(sub) = conv.year_subtitle {
                    rows = rows.child(div().text_xs().text_color(muted).child(sub));
                }
                if conv.equivalents.is_empty() {
                    rows = rows.child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("No other synced calendars (synced calendars must share the same day length)."),
                    );
                } else {
                    for (cal_name, eq_date, eq_wd) in conv.equivalents {
                        let value = match eq_wd {
                            Some(wd) => format!("{eq_date} ({wd})"),
                            None => eq_date,
                        };
                        rows = rows.child(
                            h_flex()
                                .gap_2()
                                .items_baseline()
                                .text_xs()
                                .child(div().w(px(110.)).flex_none().truncate().text_color(muted).child(cal_name))
                                .child(div().flex_1().min_w_0().child(value)),
                        );
                    }
                }
                if !conv.holidays.is_empty() {
                    let mut hols = v_flex().mt_1().pt_1().border_t_1().border_color(border).gap_0p5();
                    for h in conv.holidays {
                        let mut label = h.name;
                        if h.days > 1 {
                            label = format!("{label} ({} days)", h.days);
                        }
                        hols = hols
                            .child(div().text_xs().font_medium().child(label))
                            .children((!h.note.is_empty()).then(|| div().text_xs().text_color(muted).child(h.note)));
                    }
                    rows = rows.child(hols);
                }
                rows
            }
        };
        v_flex()
            .gap_2()
            .p_2()
            .rounded_md()
            .bg(bg.opacity(0.45))
            .border_1()
            .border_color(border)
            .child(div().text_xs().font_semibold().text_color(muted).child("DATE CONVERTER & SYNC"))
            .child(
                h_flex()
                    .gap_1p5()
                    .child(field("Year", 84., &self.year))
                    .child(field("Month", 56., &self.month))
                    .child(field("Day", 56., &self.day)),
            )
            .child(body)
    }
}
