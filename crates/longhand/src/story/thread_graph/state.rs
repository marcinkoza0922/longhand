//! Restore selections by stable IDs and follow depictions across the two orders.

use gpui_kit::*;
use longhand_core::num::LossyFrom as _;
use longhand_core::story::Event;
use longhand_core::{Project, Slug};

use super::layout::Selection;
use super::{SelectionKey, ThreadGraph, ThreadMode};

impl ThreadGraph {
    /// Prefer a linked node in the same lane, then any depiction. An event
    /// with no visible depiction goes to its lane title.
    pub(super) fn counterpart(&self, key: &SelectionKey, project: &Project) -> Option<Selection> {
        let graph = &self.model.graph;
        let lane = graph.lane_of(key.thread.as_ref());
        if let Some(id) = &key.event {
            let related = |other: &Slug| {
                let (event, scene) = match self.mode {
                    ThreadMode::Manuscript => (id, other),
                    ThreadMode::Events => (other, id),
                };
                project.record::<Event>(event).is_some_and(|e| e.depicted_in.contains(scene))
            };
            let best = graph
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, node)| related(&node.event))
                .min_by_key(|(_, node)| (Some(node.lane) != lane, node.column));
            if let Some((ix, _)) = best {
                return Some(Selection::Node(ix));
            }
        }
        lane.map(Selection::Lane)
    }

    /// Modes to remember between sessions (kept in UI state): the
    /// selection, the scroll position, the mode, the spacing and the zoom.
    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        if let Ok(display) = toml::Value::try_from(&self.prefs) {
            state.insert("display".into(), display);
        }
        state.insert(
            "mode".into(),
            match self.mode {
                ThreadMode::Events => "events",
                ThreadMode::Manuscript => "manuscript",
            }
            .into(),
        );
        if let Some(key) = self.selection_key() {
            if let Some(event) = key.event {
                state.insert("event".into(), event.to_string().into());
            }
            state.insert("thread".into(), key.thread.map_or(String::new(), |t| t.to_string()).into());
        }
        state.insert("scroll_x".into(), f64::from(self.scroll.x.round()).into());
        state.insert("scroll_y".into(), f64::from(self.scroll.y.round()).into());
        state.insert("spacing".into(), if self.to_scale { "scale" } else { "order" }.into());
        if let Some(scale) = self.scale {
            state.insert("scale".into(), scale.into());
        }
        state
    }

    /// Restore what [`Self::view_state`] saved; unknown or stale values
    /// are ignored.
    pub(super) fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        let number = |key: &str| state.get(key).and_then(|v| v.as_float().or(v.as_integer().map(f64::lossy_from)));
        self.to_scale = state.get("spacing").and_then(|v| v.as_str()) == Some("scale");
        self.scale = number("scale").filter(|s| s.is_finite() && *s > 0.);
        self.relayout();
        let slug = |key: &str| state.get(key).and_then(|v| v.as_str()).and_then(|s| Slug::new(s).ok());
        if state.contains_key("thread") {
            let key = SelectionKey { event: slug("event"), thread: slug("thread"), column: 0 };
            if let Some(selection) = self.find(&key).filter(|_| key.event.is_none() || self.has_event(&key)) {
                self.selected = Some(selection);
            }
        }
        if let Some(x) = number("scroll_x") {
            self.scroll.x = f32::lossy_from(x.max(0.));
        }
        if let Some(y) = number("scroll_y") {
            self.scroll.y = f32::lossy_from(y.max(0.));
        }
        self.reveal_pending = true;
        cx.notify();
    }
}
