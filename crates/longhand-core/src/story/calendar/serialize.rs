//! Writing a [`Calendar`] back to clean, human-readable TOML (used by the
//! graphical calendar editor), keeping any unknown `extra` keys intact.

use std::fmt::Write as _;

use super::{Calendar, CalendarSystem};

impl Calendar {
    /// Serialize this calendar to clean, hand-editable TOML.
    pub fn to_toml_string(&self) -> String {
        let mut out = String::new();
        writeln!(out, "name = {}", toml::Value::String(self.name.clone())).ok();
        if self.system != CalendarSystem::Custom {
            let sys = toml::Value::try_from(self.system)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_else(|| "custom".to_owned());
            writeln!(out, "system = \"{sys}\"").ok();
        }
        if !self.epoch_label.is_empty() {
            writeln!(out, "epoch_label = {}", toml::Value::String(self.epoch_label.clone())).ok();
        }
        writeln!(out, "hours_per_day = {}", self.hours_per_day).ok();
        if self.hide_builtin_holidays {
            writeln!(out, "hide_builtin_holidays = true").ok();
        }
        if self.system == CalendarSystem::Custom && !self.weekdays.is_empty() {
            let list: Vec<String> = self.weekdays.iter().map(|w| toml::Value::String(w.clone()).to_string()).collect();
            writeln!(out, "weekdays = [{}]", list.join(", ")).ok();
            if let Some(first) = &self.first_weekday {
                writeln!(out, "first_weekday = {}", toml::Value::String(first.clone())).ok();
            }
        }
        if let Some(epoch) = &self.epoch {
            match &epoch.date {
                Some(date) => {
                    writeln!(
                        out,
                        "epoch = {{ date = {}, at = {}, calendar = {} }}",
                        toml::Value::String(date.clone()),
                        toml::Value::String(epoch.at.clone()),
                        toml::Value::String(epoch.calendar.to_string()),
                    )
                    .ok();
                }
                None => {
                    writeln!(
                        out,
                        "epoch = {{ at = {}, calendar = {} }}",
                        toml::Value::String(epoch.at.clone()),
                        toml::Value::String(epoch.calendar.to_string()),
                    )
                    .ok();
                }
            }
        }
        if !self.extra.is_empty()
            && let Ok(extra) = toml::to_string(&self.extra)
        {
            out.push_str(&extra);
        }
        if self.system == CalendarSystem::Custom {
            for month in &self.months {
                out.push_str("\n[[month]]\n");
                writeln!(out, "name = {}", toml::Value::String(month.name.clone())).ok();
                writeln!(out, "days = {}", month.days).ok();
                if !month.extra.is_empty()
                    && let Ok(extra) = toml::to_string(&month.extra)
                {
                    out.push_str(&extra);
                }
            }
            if let Some(leap) = &self.leap {
                out.push_str("\n[leap]\n");
                writeln!(out, "every = {}", leap.every).ok();
                if let Some(except) = leap.except_every {
                    writeln!(out, "except_every = {except}").ok();
                }
                if let Some(but) = leap.but_every {
                    writeln!(out, "but_every = {but}").ok();
                }
                writeln!(out, "month = {}", toml::Value::String(leap.month.clone())).ok();
                if leap.extra_days != 1 {
                    writeln!(out, "extra_days = {}", leap.extra_days).ok();
                }
                if !leap.extra.is_empty()
                    && let Ok(extra) = toml::to_string(&leap.extra)
                {
                    out.push_str(&extra);
                }
            }
        }
        for holiday in &self.holidays {
            out.push_str("\n[[holiday]]\n");
            writeln!(out, "name = {}", toml::Value::String(holiday.name.clone())).ok();
            if let Some(year) = holiday.year {
                writeln!(out, "year = {year}").ok();
            }
            writeln!(out, "month = {}", holiday.month).ok();
            writeln!(out, "day = {}", holiday.day).ok();
            if holiday.days != 1 {
                writeln!(out, "days = {}", holiday.days).ok();
            }
            if !holiday.note.is_empty() {
                writeln!(out, "note = {}", toml::Value::String(holiday.note.clone())).ok();
            }
        }
        out
    }
}
