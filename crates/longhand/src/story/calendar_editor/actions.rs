//! Editing actions for the graphical calendar editor: updating TOML from
//! visual fields, adding/removing/reordering months and weekdays, quick year
//! helpers, and adding/removing holidays.

use gpui_kit::*;

use super::CalendarEditor;
use super::visual::VisualState;
use crate::story::StoryEvent;

impl CalendarEditor {
    pub(super) fn visual_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only || self.syncing {
            return;
        }
        self.visual.refresh_selects(&self.others, &self.id, window, cx);
        match self.visual.build_calendar(&self.id, cx) {
            Ok(cal) => {
                self.visual.form_error = None;
                let toml = cal.to_toml_string();
                self.syncing = true;
                self.state.update(cx, |s, cx| s.set_value(toml, window, cx));
                self.syncing = false;
                self.update_preview(cx);
                cx.emit(StoryEvent::Changed);
            }
            Err(err) => {
                self.visual.form_error = Some(err);
                cx.notify();
            }
        }
    }

    pub(super) fn add_weekday(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.visual.weekdays.len() + 1;
        let (inp, sub) = VisualState::make_weekday_input(format!("Day {n}"), window, cx);
        self.visual.weekdays.push(inp);
        self.visual._subscriptions.push(sub);
        self.visual_changed(window, cx);
    }

    pub(super) fn remove_last_weekday(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.visual.weekdays.pop().is_some() {
            self.visual_changed(window, cx);
        }
    }

    pub(super) fn add_month(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.visual.months.len() + 1;
        let (row, subs) = VisualState::make_month_row(format!("Month {n}"), 30, window, cx);
        self.visual.months.push(row);
        self.visual._subscriptions.extend(subs);
        self.visual_changed(window, cx);
    }

    pub(super) fn remove_month(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.visual.months.len() > 1 && ix < self.visual.months.len() {
            self.visual.months.remove(ix);
            self.visual_changed(window, cx);
        }
    }

    pub(super) fn move_month(&mut self, from: usize, to: usize, window: &mut Window, cx: &mut Context<Self>) {
        if from < self.visual.months.len() && to < self.visual.months.len() && from != to {
            self.visual.months.swap(from, to);
            self.visual_changed(window, cx);
        }
    }

    pub(super) fn apply_uniform_months(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(count) = self.visual.quick_months.read(cx).value().trim().parse::<usize>() else { return };
        let Ok(days) = self.visual.quick_days.read(cx).value().trim().parse::<u32>() else { return };
        if count == 0 || count > 200 || days == 0 {
            return;
        }
        let existing_names: Vec<String> =
            self.visual.months.iter().map(|m| m.name.read(cx).value().trim().to_owned()).collect();
        self.visual.months.clear();
        for i in 0..count {
            let name = existing_names
                .get(i)
                .filter(|n| !n.is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Month {}", i + 1));
            let (row, subs) = VisualState::make_month_row(name, days, window, cx);
            self.visual.months.push(row);
            self.visual._subscriptions.extend(subs);
        }
        self.visual_changed(window, cx);
    }

    pub(super) fn split_year_days(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(count) = self.visual.quick_months.read(cx).value().trim().parse::<usize>() else { return };
        let Ok(total_days) = self.visual.quick_days.read(cx).value().trim().parse::<u32>() else { return };
        let Ok(count_u32) = u32::try_from(count) else { return };
        if count == 0 || count > 200 || total_days < count_u32 {
            return;
        }
        let base = total_days / count_u32;
        let extra = usize::try_from(total_days % count_u32).unwrap_or(0);
        let existing_names: Vec<String> =
            self.visual.months.iter().map(|m| m.name.read(cx).value().trim().to_owned()).collect();
        self.visual.months.clear();
        for i in 0..count {
            let days = base + u32::from(i < extra);
            let name = existing_names
                .get(i)
                .filter(|n| !n.is_empty())
                .cloned()
                .unwrap_or_else(|| format!("Month {}", i + 1));
            let (row, subs) = VisualState::make_month_row(name, days, window, cx);
            self.visual.months.push(row);
            self.visual._subscriptions.extend(subs);
        }
        self.visual_changed(window, cx);
    }

    pub(super) fn add_holiday(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.visual.try_add_holiday(window, cx) {
            Ok(()) => self.visual_changed(window, cx),
            Err(err) => {
                self.visual.holiday_error = Some(err);
                cx.notify();
            }
        }
    }

    pub(super) fn remove_holiday(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.visual.holidays.len() {
            self.visual.holidays.remove(ix);
            self.visual_changed(window, cx);
        }
    }
}
