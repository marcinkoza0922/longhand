//! For tests: what the open picker lists.

use gpui::{AppContext as _, VisualTestContext};
use gpui_kit::{App, Global, WeakEntity};

use super::{Match, Picker};

/// The picker opened last.
struct Opened(WeakEntity<Picker>);

impl Global for Opened {}

pub(super) fn opened(picker: WeakEntity<Picker>, cx: &mut App) {
    cx.set_global(Opened(picker));
}

/// Each group the open picker lists: its heading, and its rows as they
/// read, a dimmed one in brackets. Empty if no picker is open.
pub fn listed(cx: &mut VisualTestContext) -> Vec<(Option<String>, Vec<String>)> {
    cx.update(|_, cx| {
        let picker = cx.try_global::<Opened>().and_then(|opened| opened.0.upgrade());
        picker.map(|picker| cx.read_entity(&picker, |picker, _| picker.listed())).unwrap_or_default()
    })
}

/// The rows of every group the open picker lists, in order.
pub fn rows(cx: &mut VisualTestContext) -> Vec<String> {
    listed(cx).into_iter().flat_map(|(_, rows)| rows).collect()
}

/// The icon paths of every row the open picker lists, in order.
pub fn icons(cx: &mut VisualTestContext) -> Vec<Option<String>> {
    cx.update(|_, cx| {
        let picker = cx.try_global::<Opened>().and_then(|opened| opened.0.upgrade());
        picker
            .map(|picker| {
                cx.read_entity(&picker, |picker, _| {
                    picker
                        .groups
                        .iter()
                        .flat_map(|g| g.rows.iter())
                        .map(|m| picker.items.get(m.item).and_then(|i| i.icon.as_ref()).map(ToString::to_string))
                        .collect()
                })
            })
            .unwrap_or_default()
    })
}

impl Picker {
    fn listed(&self) -> Vec<(Option<String>, Vec<String>)> {
        let row = |m: &Match| match (self.items.get(m.item), &self.create) {
            (Some(item), _) if item.dimmed => format!("({})", item.label),
            (Some(item), _) => item.label.to_string(),
            (None, Some(create)) => create.row(&self.query),
            (None, None) => String::new(),
        };
        let groups = self.groups.iter();
        groups.map(|g| (g.heading.as_ref().map(ToString::to_string), g.rows.iter().map(row).collect())).collect()
    }
}
