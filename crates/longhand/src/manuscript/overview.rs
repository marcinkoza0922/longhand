//! Reading a single level of the manuscript. Both planning views use the same
//! choices, including a separate choice of text for each structural level.

mod text;

use std::collections::{BTreeMap, HashSet};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::ItemRef;
use super::dropdown::{Dropdown, Host, Row};
use super::model::{Line, Manuscript};
use crate::story::StoryEvent;
pub use text::Body;

#[derive(Clone, Default)]
pub(crate) struct Overview {
    /// Transient source and destination of a scene reference jump.
    returning: Option<(Slug, Slug)>,
    levels: BTreeMap<String, String>,
    contents: BTreeMap<String, String>,
}

fn key(level: Option<&Slug>) -> String {
    level.map_or_else(String::new, ToString::to_string)
}

impl Overview {
    pub fn follow_text(&mut self, other: Self) {
        self.contents.extend(other.contents);
        self.returning = other.returning;
    }

    pub fn choose_contents_text(&mut self, field: String) {
        self.returning = None;
        self.contents.insert("/contents".into(), field);
    }

    fn contents_text(&self) -> (String, String) {
        if self.contents.get("/contents").is_some_and(|s| s == "titles") {
            ("titles".into(), "Titles only".into())
        } else {
            ("synopsis".into(), "Synopses".into())
        }
    }

    pub fn contents_body(&self) -> Body {
        if self.contents_text().0 == "titles" { Body::Titles } else { Body::Synopsis }
    }

    pub fn load(state: &toml::Table) -> Self {
        let map = |name: &str| {
            state
                .get(name)
                .and_then(toml::Value::as_table)
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        };
        let mut result = Self { returning: None, levels: map("levels"), contents: map("contents") };
        if let Some(level) = state.get("card_level").and_then(toml::Value::as_str) {
            result.levels.insert(String::new(), level.to_owned());
        }
        result
    }

    pub fn save(&self, state: &mut toml::Table) {
        for (name, entries) in [("levels", &self.levels), ("contents", &self.contents)] {
            if !entries.is_empty() {
                state.insert(
                    name.into(),
                    toml::Value::Table(entries.iter().map(|(k, v)| (k.clone(), v.clone().into())).collect()),
                );
            }
        }
    }

    /// Remember the initial choice so the level cannot jump as notes are typed.
    /// Opening a section from its own card or row starts one level deeper.
    pub fn enter(&mut self, previous: &Manuscript, book: &Manuscript) {
        if !self.levels.contains_key(&key(book.scope_id.as_ref())) && !book.planning.filters.active() {
            let drill = previous.scope_id != book.scope_id && book.scope_id.as_ref()
                .and_then(|id| previous.section(id))
                .is_some_and(|s| Some(&s.level) == self.level(previous));
            let level = if drill { book.board_levels.first().and_then(|l| l.level.as_ref()) } else { self.level(book) };
            self.choose_level(book, level);
        }
    }

    pub fn choose_level(&mut self, book: &Manuscript, level: Option<&Slug>) {
        self.levels.insert(key(book.scope_id.as_ref()), key(level));
    }

    pub fn level<'a>(&self, book: &'a Manuscript) -> Option<&'a Slug> {
        if book.planning.filters.active() {
            return None;
        }
        if let Some(wanted) = self.levels.get(&key(book.scope_id.as_ref()))
            && let Some(found) = book.board_levels.iter().find(|b| key(b.level.as_ref()) == *wanted)
        {
            return found.level.as_ref();
        }
        // A draft with only scene notes should open where those notes are.
        book.board_levels
            .iter()
            .filter_map(|b| b.level.as_ref())
            .find(|level| book.sections.iter().any(|s| s.level == **level && !s.synopsis.trim().is_empty()))
    }

    fn choices(book: &Manuscript, level: Option<&Slug>) -> Vec<(String, String)> {
        let mut rows = vec![("synopsis".into(), "Synopses".into()), ("titles".into(), "Titles only".into())];
        if level.is_none() {
            rows.push(("pov".into(), "POV".into()));
            rows.push(("status".into(), "Status".into()));
        }
        if !book.all_threads.is_empty() {
            rows.push(("threads".into(), "Threads".into()));
        }
        rows
    }

    fn content(&self, book: &Manuscript, level: Option<&Slug>) -> (String, String) {
        if let Some(saved) = self.contents.get(&key(level))
            && let Some(entry) = Self::choices(book, level).into_iter().find(|(k, _)| k == saved)
        {
            return entry;
        }
        ("synopsis".into(), "Synopses".into())
    }

    pub fn choose_text(&mut self, level: Option<&Slug>, field: String) {
        self.returning = None;
        self.contents.insert(key(level), field);
    }
}

impl Manuscript {
    /// Visit every ancestor, including when multiple levels were folded.
    pub fn unfold(&self, target: &ItemRef, collapsed: &mut HashSet<Slug>) -> bool {
        let mut changed = false;
        for id in self.ancestors_of(target) {
            changed |= collapsed.remove(&id);
        }
        changed
    }

    pub fn overview_lines(&self, level: Option<&Slug>, editing: Option<&Slug>, collapsed: &HashSet<Slug>) -> Vec<Line> {
        let Some(level) = level else {
            return self.visible_lines(editing, collapsed);
        };
        let mut folds = collapsed.clone();
        folds.extend(self.sections.iter().filter(|s| &s.level == level).map(|s| s.id.clone()));
        let mut lines = self.visible_lines(editing, &folds);
        lines.retain(|l| matches!(l, Line::Section(_)));
        lines
    }

    /// Keep the same part of the story in view across changes of scale.
    pub fn at_level(&self, item: &ItemRef, level: Option<&Slug>) -> Option<ItemRef> {
        if let Some(level) = level {
            if let ItemRef::Section(id) = item
                && self.section(id).is_some_and(|s| &s.level == level)
            {
                return Some(item.clone());
            }
            if let Some(parent) =
                self.ancestors_of(item).into_iter().find(|id| self.section(id).is_some_and(|s| &s.level == level))
            {
                return Some(ItemRef::Section(parent));
            }
        } else if matches!(item, ItemRef::Scene(_)) {
            return Some(item.clone());
        }
        let ItemRef::Section(id) = item else {
            return None;
        };
        let depth = self.section(id)?.depth;
        let children = self
            .lines
            .iter()
            .skip_while(|l| !matches!(l, Line::Section(i) if self.sections.get(*i).is_some_and(|s| &s.id == id)))
            .skip(1);
        for line in children {
            match line {
                Line::Section(ix) => {
                    let sec = self.sections.get(*ix)?;
                    if sec.depth <= depth {
                        break;
                    }
                    if level == Some(&sec.level) {
                        return Some(ItemRef::Section(sec.id.clone()));
                    }
                }
                Line::Scene(ix) if level.is_none() => {
                    return Some(ItemRef::Scene(self.scenes.get(*ix)?.id().clone()));
                }
                Line::Scene(_) | Line::Gap(_) => {}
                Line::Unplaced(_) => break,
            }
        }
        None
    }
}

#[derive(Clone)]
pub enum Choice {
    Contents,
    Level(Option<Slug>),
    Text(String),
    Table,
    Jump(Slug),
}

pub trait PlanningView: Host + EventEmitter<StoryEvent> {
    fn follow_link(&mut self, from: Slug, to: Slug, cx: &mut Context<Self>);
    const OUTLINE: bool;
    fn choose(&mut self, choice: Choice, cx: &mut Context<Self>);
}

pub struct Controls<'a> {
    pub contents: bool,
    pub overview: &'a Overview,
    pub book: &'a Manuscript,
    pub level: Option<&'a Slug>,
    pub table: bool,
    pub grouped: bool,
}

impl Controls<'_> {
    fn text(&self) -> (String, String) {
        if self.contents { self.overview.contents_text() } else { self.overview.content(self.book, self.level) }
    }

    pub fn label(&self) -> String {
        if self.table { "Table".into() } else { self.text().1 }
    }

    pub fn menu<V: PlanningView>(&self, menu: &Dropdown, cx: &mut Context<V>) -> AnyElement {
        let current = self.text().0;
        let mut rows: Vec<_> = Overview::choices(self.book, self.level)
            .into_iter()
            .filter(|(key, _)| !self.contents || matches!(key.as_str(), "synopsis" | "titles"))
            .map(|(key, name)| {
                let selected = !self.table && current == key;
                Row::new(name, Choice::Text(key)).checked(selected)
            })
            .collect();
        if V::OUTLINE {
            rows.push(Row::new("Table", Choice::Table).checked(self.table));
        }
        if self.can_choose_level::<V>() {
            if !V::OUTLINE {
                let mut row = Row::new("Show Contents", Choice::Contents).checked(self.contents);
                row.separator = true;
                rows.push(row);
            }
            for (i, b) in self.book.board_levels.iter().enumerate() {
                let mut row = Row::new(format!("Show {}", b.plural), Choice::Level(b.level.clone()))
                    .checked(!self.table && !self.contents && self.level == b.level.as_ref());
                row.separator = V::OUTLINE && i == 0;
                rows.push(row);
            }
        }
        if !self.grouped && !self.book.planning.filters.active() && !self.table {
            for (ix, section) in self.book.sections.iter().filter(|s| s.depth == 0).enumerate() {
                let mut row = Row::new(section.title.clone(), Choice::Jump(section.id.clone()));
                row.detail = format!("{} {}", section.level_name, section.number);
                row.separator = ix == 0;
                rows.push(row);
            }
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

    fn can_choose_level<V: PlanningView>(&self) -> bool {
        !self.grouped && !self.book.planning.filters.active() && (!V::OUTLINE || self.book.board_levels.len() > 1)
    }

    pub fn switcher<V: PlanningView>(&self, cx: &mut Context<V>) -> Option<AnyElement> {
        if self.table || !self.can_choose_level::<V>() {
            return None;
        }
        let theme = cx.theme();
        let name = if V::OUTLINE { "outline" } else { "board" };
        Some(
            h_flex()
                .debug_selector(
                    || {
                        if V::OUTLINE { "outline-level-switcher".into() } else { "corkboard-level-switcher".into() }
                    },
                )
                .flex_none()
                .flex_wrap()
                .p(px(1.))
                .gap(px(1.))
                .rounded(theme.radius)
                .bg(theme.muted.opacity(0.5))
                .children((!V::OUTLINE).then_some(("contents", "Contents", Choice::Contents, self.contents))
                    .into_iter().chain(self.book.board_levels.iter().map(|entry| {
                        let key = entry.level.as_ref().map_or("scenes", Slug::as_str);
                        (key, entry.plural.as_str(), Choice::Level(entry.level.clone()), !self.contents && self.level == entry.level.as_ref())
                    })).map(|(key, label, choice, active)| {
                    let selector = format!("{name}-level-{key}");
                    let btn = Button::new(SharedString::from(selector.clone()))
                        .xsmall()
                        .compact()
                        .ghost()
                        .label(label.to_owned())
                        .selected(active)
                        .when(active, |b| b.bg(theme.list_active).text_color(theme.foreground).font_semibold())
                        .when(!active, |b| b.text_color(theme.muted_foreground))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.focus_handle(cx).focus(window, cx);
                            this.choose(choice.clone(), cx);
                        }));
                    div().debug_selector(move || selector.clone()).flex_none().child(btn)
                }))
                .into_any_element(),
        )
    }
}
