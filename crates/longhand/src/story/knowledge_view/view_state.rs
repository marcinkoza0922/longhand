//! Remembering the knowledge matrix between sessions: its order, the
//! scrubber's step and the selected cell as a table of UI state, and the
//! keys they're saved as.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::knowledge::{Order, Step};

use super::KnowledgeView;

impl KnowledgeView {
    /// Modes to remember between sessions (kept in UI state): the order,
    /// the scrubber's step, the selected fact and character.
    pub fn view_state(&self) -> toml::Table {
        let mut table = toml::Table::new();
        table.insert("order".into(), order_key(self.order).into());
        if let Some(step) = self.current_step() {
            table.insert("step".into(), step_key(step).into());
        }
        if let Some(fact) = self.selected_fact() {
            table.insert("fact".into(), fact.id.to_string().into());
        }
        if let Some(who) = self.selected_character() {
            table.insert("who".into(), who.who.clone().into());
        }
        table
    }

    /// Restore what [`Self::view_state`] saved; unknown or stale values
    /// are ignored.
    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        let text = |key: &str| state.get(key).and_then(toml::Value::as_str);
        if let Some(order) = text("order").and_then(parse_order) {
            self.order = order;
            self.step = self.steps_len().saturating_sub(1);
        }
        if let Some(step) = text("step").and_then(parse_step)
            && let Some(at) = self.matrix.order(self.order).knowledge.step_of(&step)
        {
            self.step = at;
        }
        if let Some(row) = text("fact").and_then(|id| Slug::new(id).ok()).and_then(|id| self.matrix.fact_index(&id)) {
            self.selection.row = row;
        }
        if let Some(col) = text("who").and_then(|who| self.matrix.character_index(who)) {
            self.selection.col = Some(col);
        }
        self.scroll_pending = true;
        cx.notify();
    }
}

pub(super) fn order_key(order: Order) -> &'static str {
    match order {
        Order::Reading => "reading",
        Order::Story => "story",
    }
}

fn parse_order(key: &str) -> Option<Order> {
    match key {
        "reading" => Some(Order::Reading),
        "story" => Some(Order::Story),
        _ => None,
    }
}

/// `start`, `scene:<id>`, `event:<id>`.
fn step_key(step: &Step) -> String {
    match step {
        Step::Start => "start".into(),
        Step::Scene(id) => format!("scene:{id}"),
        Step::Event(id) => format!("event:{id}"),
        Step::Date { at, calendar: Some(cal) } => format!("date:{at}@{cal}"),
        Step::Date { at, calendar: None } => format!("date:{at}"),
    }
}

fn parse_step(key: &str) -> Option<Step> {
    if key == "start" {
        return Some(Step::Start);
    }
    let (kind, rest) = key.split_once(':')?;
    match kind {
        "scene" => Some(Step::Scene(Slug::new(rest).ok()?)),
        "event" => Some(Step::Event(Slug::new(rest).ok()?)),
        "date" => match rest.split_once('@') {
            Some((at, cal)) => Some(Step::Date { at: at.to_owned(), calendar: Some(Slug::new(cal).ok()?) }),
            None => Some(Step::Date { at: rest.to_owned(), calendar: None }),
        },
        _ => None,
    }
}
