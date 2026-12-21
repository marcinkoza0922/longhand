//! Personal display choices, independent of manuscript and thread order on disk.

use longhand_core::Slug;
use longhand_core::story::records::ThreadKind;
use serde::{Deserialize, Serialize};

use super::GUTTER_W;
use super::layout::LaneSpec;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Detail {
    Overview,
    #[default]
    Compact,
    Cards,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub detail: Detail,
    pub words: bool,
    pub gutter: f32,
    pub order: Vec<Slug>,
    pub pins: Vec<Slug>,
    pub only: Option<Slug>,
    pub collapsed: Vec<ThreadKind>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            detail: Detail::default(),
            words: false,
            gutter: GUTTER_W,
            order: Vec::new(),
            pins: Vec::new(),
            only: None,
            collapsed: Vec::new(),
        }
    }
}

impl Preferences {
    pub fn read(state: &toml::Table) -> Self {
        let mut result: Self = state.get("display").cloned().and_then(|v| v.try_into().ok()).unwrap_or_default();
        if !result.gutter.is_finite() {
            result.gutter = GUTTER_W;
        }
        result.gutter = result.gutter.clamp(136., 420.);
        result
    }

    pub fn clean(&mut self, project: &longhand_core::Project) {
        let threads = project.records::<longhand_core::story::Thread>();
        self.order.retain(|t| threads.contains_key(t));
        self.pins.retain(|t| threads.contains_key(t));
        if self.only.as_ref().is_some_and(|id| !threads.contains_key(id)) {
            self.only = None;
        }
    }

    pub fn arrange(&self, lanes: &mut Vec<LaneSpec>, kind: impl Fn(&Slug) -> Option<ThreadKind>) {
        let only = self.only.as_ref().filter(|id| kind(id).is_some());
        lanes.retain(|lane| {
            if let Some(id) = only {
                return lane.thread.as_ref() == Some(id);
            }
            lane.thread
                .as_ref()
                .is_none_or(|id| self.pins.contains(id) || kind(id).is_none_or(|k| !self.collapsed.contains(&k)))
        });
        lanes.sort_by_key(|lane| {
            let Some(id) = &lane.thread else { return (true, true, usize::MAX) };
            (false, !self.pins.contains(id), self.order.iter().position(|t| t == id).unwrap_or(usize::MAX))
        });
    }

    pub fn show_all(&mut self) {
        self.only = None;
        self.collapsed.clear();
    }

    pub fn reorder(&mut self, from: &Slug, to: &Slug) {
        if self.pins.contains(from) != self.pins.contains(to) {
            return;
        }
        if let (Some(a), Some(b)) = (self.order.iter().position(|t| t == from), self.order.iter().position(|t| t == to))
        {
            let id = self.order.remove(a);
            self.order.insert(b, id);
        }
    }
}
