//! Show the columns the query will actually return. An empty projection
//! means all available columns, or the group keys for an aggregate.

use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::dataset::MAX_COLUMNS;

use super::Browser;
use crate::manuscript::dropdown::{Dropdown, Host, Kind, Row};

impl Focusable for Browser {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Host for Browser {
    fn dropdown(&mut self) -> &mut Option<Dropdown> {
        &mut self.columns_menu
    }
}

impl Browser {
    /// A running measure keeps individual source rows.
    pub(super) fn aggregate(&self) -> bool {
        self.query.measure.as_deref().is_some_and(|m| {
            !["distance(", "cumulative_sum(", "moving_average("]
                .iter()
                .any(|op| m.starts_with(op))
        })
    }

    fn displayed(&self) -> Vec<String> {
        if !self.query.columns.is_empty() {
            return self.query.columns.clone();
        }
        if self.aggregate() {
            return self.query.group_by.clone();
        }
        self.choices
            .columns
            .iter()
            .take(MAX_COLUMNS)
            .map(|col| col.key.clone())
            .collect()
    }

    fn toggle_column(&mut self, key: Option<String>, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(key) = key {
            let mut shown = self.displayed();
            if shown.contains(&key) {
                // Never turn "hide last" into "show all".
                if shown.len() <= 1 {
                    return;
                }
                shown.retain(|k| *k != key);
            } else {
                if shown.len() >= MAX_COLUMNS
                    || (self.aggregate() && !self.query.group_by.contains(&key))
                {
                    return;
                }
                shown.push(key);
            }
            self.query.columns = shown;
        } else {
            self.query.columns.clear();
        }
        self.changed(cx);
    }

    pub(super) fn columns_button(&self, cx: &mut Context<Self>) -> Div {
        let grouped = self.aggregate();
        let fixed = grouped && self.query.group_by.is_empty();
        let button = Button::new("dataset-cols")
            .small()
            .outline()
            .label("Columns")
            .dropdown_caret(true)
            .disabled(fixed)
            .tooltip(if fixed {
                "Group rows to include more columns"
            } else {
                "Choose columns in display order"
            })
            .on_click(cx.listener(|view, _, w, cx| view.show(Kind::Columns, w, cx)));
        div()
            .flex_none()
            .relative()
            .debug_selector(|| "dataset-columns".into())
            .child(button)
            .when_some(self.columns_menu.as_ref(), |this, menu| {
                let shown = self.displayed();
                let mut rows = Vec::new();
                for col in &self.choices.columns {
                    if grouped && !self.query.group_by.contains(&col.key) {
                        continue;
                    }
                    let checked = shown.contains(&col.key);
                    let mut row =
                        Row::new(col.label.clone(), Some(col.key.clone())).checked(checked);
                    if checked && shown.len() == 1 {
                        row.disabled = true;
                        row.hint = "Keep one".into();
                    } else if !checked && shown.len() >= MAX_COLUMNS {
                        row.disabled = true;
                        row.hint = "At limit".into();
                    }
                    rows.push(row);
                }
                let label = if rows.len() > MAX_COLUMNS {
                    format!("Show first {MAX_COLUMNS} columns")
                } else {
                    "Show all columns".to_owned()
                };
                let mut reset = Row::new(label, None);
                reset.separator = true;
                rows.push(reset);
                let title = if grouped { "Group columns" } else { "Columns" };
                this.child(menu.render(
                    Some(format!("{title} · {} selected", shown.len())),
                    rows,
                    Self::toggle_column,
                    cx,
                ))
            })
    }
}
