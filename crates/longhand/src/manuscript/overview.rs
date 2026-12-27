//! Shared display preferences and text choices for planning views.

mod text;

use gpui_kit::*;
use longhand_core::Slug;

use super::dropdown::{Dropdown, Host, Row};
use super::model::Manuscript;
use crate::story::StoryEvent;
pub use text::Body;

#[derive(Clone, Default)]
pub(crate) struct Overview {
    returning: Option<(Slug, Slug)>,
    text: String,
}

impl Overview {
    pub fn choose_text(&mut self, field: String) {
        self.returning = None;
        self.text = field;
    }

    pub fn load(state: &toml::Table) -> Self {
        let legacy = state.get("contents").and_then(toml::Value::as_table);
        let text = state.get("text").or_else(|| {
            let entries = legacy?;
            entries.get("/contents").or_else(|| entries.get(""))
        });
        Self { returning: None, text: text.and_then(toml::Value::as_str).unwrap_or_default().to_owned() }
    }

    pub fn save(&self, state: &mut toml::Table) {
        if !self.text.is_empty() {
            state.insert("text".into(), self.text.clone().into());
        }
    }
}

#[derive(Clone)]
pub enum Choice {
    Text(String),
    Table,
}

pub trait PlanningView: Host + EventEmitter<StoryEvent> {
    fn follow_link(&mut self, from: Slug, to: Slug, cx: &mut Context<Self>);
    const OUTLINE: bool;
    fn choose(&mut self, choice: Choice, cx: &mut Context<Self>);
}

pub struct Controls<'a> {
    pub overview: &'a Overview,
    pub book: &'a Manuscript,
    pub table: bool,
}

impl Controls<'_> {
    pub fn label(&self) -> String {
        if self.table {
            return "Table".into();
        }
        match self.overview.text.as_str() {
            "titles" => "Titles only",
            "pov" => "POV",
            "status" => "Status",
            "threads" => "Threads",
            _ => "Synopses",
        }.into()
    }

    pub fn menu<V: PlanningView>(&self, menu: &Dropdown, cx: &mut Context<V>) -> AnyElement {
        let mut choices = vec![("synopsis", "Synopses"), ("titles", "Titles only")];
        if V::OUTLINE {
            choices.extend([("pov", "POV"), ("status", "Status")]);
        }
        if V::OUTLINE && !self.book.all_threads.is_empty() {
            choices.push(("threads", "Threads"));
        }
        let current = self.label();
        let mut rows: Vec<_> = choices.into_iter().map(|(key, name)| {
            Row::new(name, Choice::Text(key.into())).checked(current == name)
        }).collect();
        if V::OUTLINE {
            rows.push(Row::new("Table", Choice::Table).checked(self.table));
        }
        menu.render(
            None,
            rows,
            |this, choice, window, cx| {
                this.dismiss(window, cx);
                this.choose(choice, cx);
            },
            cx,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Overview;

    #[test]
    fn legacy_text_survives_without_level_settings() {
        let old = toml::from_str("card_level = 'chapter'\n[levels]\nroot = 'part'\n[contents]\n'/contents' = 'titles'").unwrap();
        let view = Overview::load(&old);
        let mut saved = toml::Table::new();
        view.save(&mut saved);
        assert_eq!(saved.len(), 1);
        assert_eq!(Overview::load(&saved).text, "titles");
    }
}
