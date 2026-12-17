//! The outline's columns, and sorting by them.

use std::cmp::Ordering;

use gpui_kit::{App, Context, Window};

use super::super::model::{Manuscript, SceneRow};
use super::OutlineView;
use crate::picker::{Picker, PickerItem};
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
    Move(Column, isize),
    Resize(Column, i16),
    Wrap(Column),
}

impl OutlineView {
    pub(super) fn columns(&self) -> impl Iterator<Item = Column> + '_ {
        self.order.iter().copied()
    }

    fn all_columns(&self) -> impl Iterator<Item = Column> + '_ {
        Column::ALL.into_iter().chain(
            self.manuscript.fields.iter().enumerate().filter_map(|(ix, f)| f.scene.then_some(Column::Custom(ix))),
        )
    }

    /// The current cell and the sorted column must both be visible.
    pub(super) fn check_columns(&mut self) {
        if !self.order.contains(&Column::Title) {
            self.order.insert(0, Column::Title);
        }
        if !self.order.contains(&self.column) {
            self.column = Column::Title;
        }
        if self.sort.is_some_and(|sort| !self.order.contains(&sort.column)) {
            self.sort = None;
        }
    }

    pub(super) fn pick_column(&self, window: &mut Window, cx: &mut Context<Self>) {
        let book = &self.manuscript;
        let mut choices = vec![Choice::Compact, Choice::All];
        choices.extend(self.all_columns().filter(|c| *c != Column::Title).map(Choice::Toggle));
        for (i, column) in self.columns().enumerate() {
            if i > 0 {
                choices.push(Choice::Move(column, -1));
            }
            if i + 1 < self.order.len() {
                choices.push(Choice::Move(column, 1));
            }
            choices.extend([Choice::Resize(column, 40), Choice::Resize(column, -40), Choice::Wrap(column)]);
        }
        let items = choices
            .iter()
            .map(|choice| match choice {
                Choice::Toggle(column) => {
                    let action = if self.order.contains(column) { "Hide" } else { "Show" };
                    PickerItem::new(column.label(book).to_owned()).detail(action)
                }
                Choice::Compact => PickerItem::new("Compact outline").detail("Scene, status, POV, words and threads"),
                Choice::All => PickerItem::new("Show all columns"),
                Choice::Move(column, delta) => {
                    let side = if *delta > 0 { "right" } else { "left" };
                    PickerItem::new(format!("Move {} {side}", column.label(book)))
                }
                Choice::Resize(column, delta) => {
                    let verb = if *delta > 0 { "Widen" } else { "Narrow" };
                    PickerItem::new(format!("{verb} {}", column.label(book))).detail("40 px")
                }
                Choice::Wrap(column) => {
                    let wrap = self.wrapped.iter().any(|key| key == column.key(book));
                    let verb = if wrap { "Keep on one line" } else { "Wrap" };
                    PickerItem::new(format!("{verb} · {}", column.label(book)))
                }
            })
            .collect();
        let view = cx.entity().downgrade();
        let pick = move |ix: usize, _: &mut Window, cx: &mut App| {
            let Some(choice) = choices.get(ix) else { return };
            view.update(cx, |this, cx| {
                match choice {
                    Choice::Toggle(column) if this.order.contains(column) => this.order.retain(|c| c != column),
                    Choice::Toggle(column) => this.order.push(*column),
                    Choice::Compact => {
                        this.order = vec![Column::Title, Column::Status, Column::Pov, Column::Words, Column::Threads]
                    }
                    Choice::All => this.order = this.all_columns().collect(),
                    Choice::Move(column, delta) => {
                        if let Some(at) = this.order.iter().position(|c| c == column) {
                            let to = at.saturating_add_signed(*delta).min(this.order.len() - 1);
                            this.order.swap(at, to);
                        }
                    }
                    Choice::Resize(column, delta) => {
                        let key = column.key(&this.manuscript).to_owned();
                        let width = this.widths.entry(key).or_insert_with(|| column.initial_width());
                        *width = width.saturating_add_signed(*delta).clamp(56, 960);
                    }
                    Choice::Wrap(column) => {
                        let key = column.key(&this.manuscript);
                        if this.wrapped.iter().any(|k| k == key) {
                            this.wrapped.retain(|k| k != key);
                        } else {
                            this.wrapped.push(key.to_owned());
                        }
                    }
                }
                this.check_columns();
                this.relist();
                this.scroll_to_selection();
                cx.emit(StoryEvent::StateChanged);
                cx.notify();
            })
            .ok(); // The window may have closed.
        };
        Picker::open("Show, hide, move, resize or wrap a column…", items, pick, window, cx)
            .update(cx, |picker, _| picker.set_help("planning.md#the-outline"));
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
            Self::Title => 176,
            Self::Synopsis => 288,
            Self::Status => 72,
            Self::Pov => 112,
            Self::Goal | Self::Words => 62,
            Self::Time | Self::Custom(_) => 160,
            Self::Threads => 84,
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
