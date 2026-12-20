//! The outline's columns, and sorting by them.

use std::cmp::Ordering;

use gpui_kit::{AnyElement, Context, Window};
use longhand_core::num::LossyFrom as _;

use super::super::dropdown::{Dropdown, Host, Row};
use super::super::model::{Manuscript, SceneRow};
use super::OutlineView;
use crate::story::StoryEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Title,
    Status,
    Pov,
    Synopsis,
    Goal,
    Words,
    Time,
    Threads,
    Custom(usize),
}

#[derive(Clone, Copy)]
enum Choice {
    Toggle(Column),
    Compact,
    All,
    Legend,
    Move(Column, isize),
    Resize(Column, i16),
    Wrap(Column),
}

impl OutlineView {
    pub(super) fn columns(&self) -> impl Iterator<Item = Column> + '_ {
        self.order.iter().copied().filter(|c| !self.hidden.contains(c))
    }

    pub(super) fn all_columns(&self) -> impl Iterator<Item = Column> + '_ {
        Column::ALL.into_iter().chain(
            self.manuscript.fields.iter().enumerate().filter_map(|(ix, f)| f.scene.then_some(Column::Custom(ix))),
        )
    }

    /// The current cell and the sorted column must both be visible.
    pub(super) fn check_columns(&mut self) {
        if self.hidden.contains(&self.column) {
            self.column = Column::Title;
        }
        if self.sort.is_some_and(|sort| self.hidden.contains(&sort.column)) {
            self.sort = None;
        }
    }

    pub(super) fn column_menu(&self, menu: &Dropdown, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        for &column in &self.order {
            let mut row = Row::new(column.label(&self.manuscript), Choice::Toggle(column))
                .checked(!self.hidden.contains(&column));
            if column == Column::Title {
                row.disabled = true;
                row.hint = "Always shown".into();
            }
            rows.push(row);
        }
        let mut compact = Row::new("Compact outline", Choice::Compact);
        compact.separator = true;
        rows.push(compact);
        rows.push(Row::new("Show all columns", Choice::All));
        let mut legend = Row::new("Show thread legend", Choice::Legend).checked(self.legend);
        legend.separator = true;
        rows.push(legend);
        menu.render(None, rows, Self::apply_choice, cx)
    }

    pub(super) fn heading_menu(&self, column: Column, menu: &Dropdown, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        if self.neighbor(column, -1).is_some() {
            rows.push(Row::new("Move left", Choice::Move(column, -1)));
        }
        if self.neighbor(column, 1).is_some() {
            rows.push(Row::new("Move right", Choice::Move(column, 1)));
        }
        rows.push(Row::new("Widen", Choice::Resize(column, 40)));
        rows.push(Row::new("Narrow", Choice::Resize(column, -40)));
        let wrapped = self.wrapped.iter().any(|k| k == column.key(&self.manuscript));
        rows.push(Row::new("Wrap text", Choice::Wrap(column)).checked(wrapped));
        if column != Column::Title {
            rows.push(Row::new("Hide column", Choice::Toggle(column)));
        }
        menu.render(Some(column.label(&self.manuscript).into()), rows, Self::apply_choice, cx)
    }

    /// The scene title is pinned. Move past any hidden columns in one step.
    fn neighbor(&self, column: Column, delta: isize) -> Option<Column> {
        let shown: Vec<_> = self.columns().skip(1).collect();
        let at = shown.iter().position(|c| *c == column)?;
        shown.get(at.checked_add_signed(delta)?).copied()
    }

    fn apply_choice(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        match choice {
            Choice::Toggle(Column::Title) => return,
            Choice::Toggle(column) if self.hidden.contains(&column) => self.hidden.retain(|c| *c != column),
            Choice::Toggle(column) => {
                self.hidden.push(column);
                if self.dropdown.as_ref().is_some_and(|menu| matches!(menu.kind, super::Kind::Heading(_))) {
                    self.dismiss(window, cx);
                }
            }
            Choice::Compact => {
                let keep = [Column::Title, Column::Status, Column::Pov, Column::Words, Column::Threads];
                self.hidden = self.order.iter().copied().filter(|c| !keep.contains(c)).collect();
            }
            Choice::All => self.hidden.clear(),
            Choice::Legend => {
                self.legend = !self.legend;
            }
            Choice::Move(column, delta) => {
                let index = |col| self.order.iter().position(|c| *c == col);
                if let Some(other) = self.neighbor(column, delta)
                    && let (Some(from), Some(to)) = (index(column), index(other))
                {
                    self.order.swap(from, to);
                    self.dismiss(window, cx);
                }
            }
            Choice::Resize(column, delta) => {
                let key = column.key(&self.manuscript).to_owned();
                // Start from the rendered width. Title and Synopsis can have
                // expanded to fill extra space in a wide or compact table.
                let width = u16::lossy_from(self.width(column).as_f32().round());
                self.widths.insert(key, width.saturating_add_signed(delta).clamp(56, 960));
            }
            Choice::Wrap(column) => {
                let key = column.key(&self.manuscript);
                if self.wrapped.iter().any(|k| k == key) {
                    self.wrapped.retain(|k| k != key);
                } else {
                    self.wrapped.push(key.to_owned());
                }
            }
        }
        self.check_columns();
        self.relist();
        self.scroll_to_selection();
        cx.emit(StoryEvent::StateChanged);
        cx.notify();
    }
}

impl Column {
    pub const ALL: [Self; 8] =
        [Self::Title, Self::Status, Self::Pov, Self::Synopsis, Self::Goal, Self::Words, Self::Time, Self::Threads];

    /// Its name in the UI state.
    pub fn key(self, book: &Manuscript) -> &str {
        match self {
            Self::Title => "title",
            Self::Status => "status",
            Self::Pov => "pov",
            Self::Synopsis => "synopsis",
            Self::Goal => "goal",
            Self::Words => "words",
            Self::Time => "time",
            Self::Threads => "threads",
            Self::Custom(ix) => book.fields.get(ix).map_or("", |q| q.id.as_str()),
        }
    }

    pub fn from_key(key: &str, book: &Manuscript) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|column| column.key(book) == key)
            .or_else(|| book.fields.iter().position(|q| q.scene && q.id == key).map(Self::Custom))
    }

    pub fn label(self, book: &Manuscript) -> &str {
        match self {
            Self::Title => "Scene",
            Self::Status => "Status",
            Self::Pov => "POV",
            Self::Synopsis => "Synopsis",
            Self::Goal => "Goal",
            Self::Words => "Words",
            Self::Time => "Time",
            Self::Threads => "Threads",
            Self::Custom(ix) => book.fields.get(ix).map_or("Unknown field", |q| q.name.as_str()),
        }
    }

    pub(super) fn initial_width(self) -> u16 {
        match self {
            Self::Title => 220,
            Self::Synopsis => 184,
            Self::Status => 82,
            Self::Pov => 112,
            Self::Goal | Self::Words => 78,
            Self::Time | Self::Custom(_) => 160,
            Self::Threads => 94,
        }
    }
}

/// The scenes' places in the list, sorted by a column. Equal ones stay in
/// reading order, and those with nothing in the column come last either way.
pub(super) fn sorted(book: &Manuscript, column: Column, descending: bool) -> Vec<usize> {
    let mut rows: Vec<(usize, &SceneRow)> = book.scenes.iter().enumerate().collect();
    let way = |order: Ordering| if descending { order.reverse() } else { order };
    let text = |text: &str| Some(text.trim().to_lowercase()).filter(|text| !text.is_empty());
    match column {
        Column::Title => by(&mut rows, |scene| text(&scene.label), way),
        Column::Status => by(&mut rows, |scene| Some(scene.meta.status), way),
        Column::Pov => by(&mut rows, |scene| text(scene.pov.as_deref().unwrap_or_default()), way),
        Column::Synopsis => by(&mut rows, |scene| text(&scene.meta.synopsis), way),
        Column::Goal => by(&mut rows, |scene| scene.meta.goal_words, way),
        Column::Words => by(&mut rows, |scene| Some(scene.words), way),
        Column::Time => by(&mut rows, |scene| scene.when.span().map(|span| (span.start, span.end)), way),
        Column::Threads => by(&mut rows, |scene| text(&thread_names(scene)), way),
        Column::Custom(_) => {
            let key = column.key(book);
            by(&mut rows, |scene| scene.answers.get(key)?.as_ref()?.order.clone(), way);
        }
    }
    rows.into_iter().map(|(ix, _)| ix).collect()
}

pub(super) fn thread_names(scene: &SceneRow) -> String {
    scene.threads.iter().map(|thread| thread.title.as_str()).collect::<Vec<_>>().join(", ")
}

fn by<K: Ord>(
    rows: &mut [(usize, &SceneRow)],
    key: impl Fn(&SceneRow) -> Option<K>,
    way: impl Fn(Ordering) -> Ordering,
) {
    rows.sort_by(|(_, a), (_, b)| match (key(a), key(b)) {
        (Some(a), Some(b)) => way(a.cmp(&b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    });
}

#[cfg(test)]
mod tests {
    use longhand_core::{Project, Slug};

    use super::super::super::model::{Manuscript, Pending};
    use super::*;

    #[test]
    fn field_order_uses_the_schema_and_breaks_ties_in_reading_order() {
        use longhand_core::fields::{Field, FieldKind};
        use serde_json::json;
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let chapter = project.structure.sections[0].id.clone();
        let mut purpose = Field::new("scene", "purpose", "Purpose", FieldKind::Enum);
        purpose.options = vec!["Twist".into(), "Clue".into()];
        project
            .set_fields(vec![
                purpose,
                Field::new("scene", "tension", "Tension", FieldKind::Number),
                Field::new("scene", "date", "Date", FieldKind::Date),
                Field::new("scene", "echo", "Echo", FieldKind::Scene),
            ])
            .unwrap();
        for (name, purpose, tension, date) in
            [("A", "Clue", 2, "1182-02-14"), ("B", "Twist", 10, "1182-02-12"), ("C", "Clue", 2, "1182-02-13")]
        {
            let id = project.create_scene(&chapter, name).unwrap();
            for (key, value) in [("purpose", json!(purpose)), ("tension", json!(tension)), ("date", json!({"at":date}))]
            {
                project.set_scene_field(&id, key, Some(value)).unwrap();
            }
        }
        for (key, title) in [("a", "Zigzag"), ("b", "Arrival")] {
            let id = Slug::new(key).unwrap();
            let mut meta = project.scene(&id).unwrap().meta().clone();
            meta.title = title.into();
            project.set_scene_meta(meta).unwrap();
            project.set_scene_field(&id, "echo", Some(json!(key))).unwrap();
        }
        let book = Manuscript::of(&project, &Pending::new());
        assert_eq!(sorted(&book, Column::Custom(0), false), [2, 1, 3, 0]);
        assert_eq!(sorted(&book, Column::Custom(1), false), [1, 3, 2, 0]);
        assert_eq!(sorted(&book, Column::Custom(1), true), [2, 1, 3, 0]);
        assert_eq!(sorted(&book, Column::Custom(2), true), [1, 3, 2, 0]);
        assert_eq!(sorted(&book, Column::Custom(3), false), [2, 1, 0, 3]);
    }

    #[test]
    fn sorts_with_nothing_last_either_way() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let chapter = project.structure.sections[0].id.clone();
        for (title, goal) in [("Arrival", Some(900)), ("Bells", None), ("Coast", Some(400))] {
            let id = project.create_scene(&chapter, title).unwrap();
            let mut meta = project.scene(&id).unwrap().meta().clone();
            meta.goal_words = goal;
            project.set_scene_meta(meta).unwrap();
        }
        project.delete_scene(&Slug::new("untitled-scene").unwrap()).unwrap();
        let book = Manuscript::of(&project, &Pending::new());
        let titles = |column, descending| {
            let order = sorted(&book, column, descending);
            order.into_iter().map(|ix| book.scenes[ix].meta.title.clone()).collect::<Vec<_>>()
        };
        assert_eq!(titles(Column::Title, true), ["Coast", "Bells", "Arrival"]);
        assert_eq!(titles(Column::Goal, false), ["Coast", "Arrival", "Bells"]);
        assert_eq!(titles(Column::Goal, true), ["Arrival", "Coast", "Bells"]);
        assert_eq!(titles(Column::Status, true), ["Arrival", "Bells", "Coast"], "equal ones in reading order");
    }
}
