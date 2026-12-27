//! Remember table layout independently of the level and text being read.
use super::{Choice, Column, Controls, Line, OutlineView, Overview, PlanningView, Sort, StoryEvent};
use gpui_kit::*;
use longhand_core::Slug;

impl OutlineView {
    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        self.overview.save(&mut state);
        state.insert("table".into(), self.table.into());
        state.insert("column".into(), self.column.key(&self.manuscript).into());
        state.insert("legend".into(), self.legend.into());
        let order = self.columns().map(|c| c.key(&self.manuscript).into()).collect();
        state.insert("columns".into(), toml::Value::Array(order));
        let all = self.order.iter().map(|c| c.key(&self.manuscript).into()).collect();
        state.insert("order".into(), toml::Value::Array(all));
        let widths = self.widths.iter().map(|(k, v)| (k.clone(), i64::from(*v).into())).collect();
        state.insert("widths".into(), toml::Value::Table(widths));
        state.insert("wrap".into(), toml::Value::Array(self.wrapped.iter().cloned().map(Into::into).collect()));
        if !self.collapsed.is_empty() {
            let mut ids: Vec<String> = self.collapsed.iter().map(ToString::to_string).collect();
            ids.sort();
            state.insert("collapsed".into(), toml::Value::Array(ids.into_iter().map(Into::into).collect()));
        }
        if let Some(sort) = self.sort {
            state.insert("sort".into(), sort.column.key(&self.manuscript).into());
            state.insert("descending".into(), sort.descending.into());
        }
        state
    }

    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        self.overview = Overview::load(state);
        self.table = state.get("table").and_then(toml::Value::as_bool).unwrap_or(false);
        let from_key = |key: &str| Column::from_key(key, &self.manuscript);
        let column = |key: &str| state.get(key).and_then(|v| v.as_str()).and_then(from_key);
        self.column = column("column").unwrap_or(Column::Title);
        let descending = state.get("descending").and_then(toml::Value::as_bool).unwrap_or(false);
        self.sort = column("sort").map(|column| Sort { column, descending });
        self.legend = state.get("legend").and_then(toml::Value::as_bool).unwrap_or_default();
        self.collapsed = state
            .get("collapsed")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| Slug::new(v.as_str()?).ok())
            .collect();
        let mut visible = Vec::new();
        if let Some(columns) = state.get("columns").and_then(toml::Value::as_array) {
            visible.extend(columns.iter().filter_map(|key| from_key(key.as_str()?)));
        } else {
            let hidden = state.get("hidden").and_then(toml::Value::as_array);
            visible.extend(Column::ALL.into_iter().filter(|c| {
                !hidden.is_some_and(|keys| keys.iter().any(|key| key.as_str() == Some(c.key(&self.manuscript))))
            }));
        }
        let stored = state.get("order").and_then(toml::Value::as_array);
        let mut order = vec![Column::Title];
        let known = stored.into_iter().flatten().filter_map(|key| from_key(key.as_str()?));
        for column in known.chain(visible.iter().copied()).chain(self.all_columns()) {
            if !order.contains(&column) {
                order.push(column);
            }
        }
        self.hidden = order.iter().copied().filter(|c| *c != Column::Title && !visible.contains(c)).collect();
        self.order = order;
        self.widths = state
            .get("widths")
            .and_then(toml::Value::as_table)
            .into_iter()
            .flatten()
            .filter_map(|(key, width)| Some((key.clone(), u16::try_from(width.as_integer()?).ok()?.clamp(56, 960))))
            .collect();
        self.wrapped = state
            .get("wrap")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        self.check_columns();
        if !self.table {
            self.column = Column::Title;
        }
        self.relist();
        self.ensure_selection();
        self.reveal_column();
        cx.notify();
    }

    pub(super) fn ensure_selection(&mut self) {
        if self.selected_row().is_none() {
            self.selected = self.rows.iter().find_map(|l| self.item_on(l));
        }
    }

    pub(super) fn controls(&self) -> Controls<'_> {
        Controls {
            contents: false,
            overview: &self.overview,
            book: &self.manuscript,
            level: self.overview.level(&self.manuscript),
            table: self.table,
            grouped: false,
        }
    }

    pub(in crate::manuscript) fn follow(&mut self, overview: Overview, cx: &mut Context<Self>) {
        self.overview = overview;
        self.rebuild(None, true, cx);
    }

    pub(super) fn enter_table(&mut self, cx: &mut Context<Self>) {
        if !self.table {
            self.choose(Choice::Table, cx);
        }
    }

    pub(super) fn foldable(&self) -> Vec<Slug> {
        if (self.table && self.sort.is_some()) || self.manuscript.planning.filters.active() {
            return Vec::new();
        }
        let level = self.overview.level(&self.manuscript);
        self.rows
            .iter()
            .filter_map(|l| {
                let Line::Section(ix) = l else { return None };
                let s = self.manuscript.sections.get(*ix)?;
                (self.table || level != Some(&s.level)).then(|| s.id.clone())
            })
            .collect()
    }
}

impl PlanningView for OutlineView {
    const OUTLINE: bool = true;
    fn follow_link(&mut self, from: Slug, to: Slug, cx: &mut Context<Self>) {
        if self.overview.visit(&self.manuscript, from, &to) {
            self.list.remeasure();
            self.reveal(&to, cx);
        } else {
            cx.emit(StoryEvent::Open(crate::binder::BinderRef::Scene(to)));
        }
    }
    fn choose(&mut self, choice: Choice, cx: &mut Context<Self>) {
        self.finish(cx);
        let was_table = self.table;
        self.table = matches!(choice, Choice::Table);
        let mut map_selection = was_table && !self.table;
        match choice {
            Choice::Contents => return,
            Choice::Jump(id) => {
                self.reveal_section(&id, cx);
                return;
            }
            Choice::Table => self.check_columns(),
            Choice::Text(field) => self.overview.choose_text(self.overview.level(&self.manuscript), field),
            Choice::Level(level) => {
                self.overview.choose_level(&self.manuscript, level.as_ref());
                map_selection = true;
            }
        }
        if !self.table {
            self.column = Column::Title;
        }
        let next = if map_selection {
            self.selected.as_ref().and_then(|s| self.manuscript.at_level(s, self.overview.level(&self.manuscript)))
        } else {
            self.selected.clone()
        };
        if let Some(ref item) = next {
            for ancestor in self.manuscript.ancestors_of(item) {
                self.collapsed.remove(&ancestor);
            }
        }
        self.relist();
        let next = next
            .filter(|n| self.rows.iter().any(|l| self.item_on(l).as_ref() == Some(n)))
            .or_else(|| self.rows.iter().find_map(|l| self.item_on(l)));
        self.select(next, cx);
        cx.emit(StoryEvent::StateChanged);
    }
}
