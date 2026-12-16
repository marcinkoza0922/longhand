//! The outline's columns, and sorting by them.

use std::cmp::Ordering;

use gpui_kit::{App, Context, Window};

use super::super::model::SceneRow;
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
}

#[derive(Clone, Copy)]
enum Choice {
    Toggle(Column),
    Compact,
    All,
}

impl OutlineView {
    pub(super) fn columns(&self) -> impl Iterator<Item = Column> + '_ {
        Column::ALL.into_iter().filter(|c| !self.hidden.contains(c))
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

    pub(super) fn pick_column(&self, window: &mut Window, cx: &mut Context<Self>) {
        let choices: Vec<_> = [Choice::Compact, Choice::All]
            .into_iter()
            .chain(Column::ALL.into_iter().filter(|c| *c != Column::Title).map(Choice::Toggle))
            .collect();
        let items = choices
            .iter()
            .map(|choice| match choice {
                Choice::Toggle(column) => {
                    let action = if self.hidden.contains(column) { "Show" } else { "Hide" };
                    PickerItem::new(column.label()).detail(action)
                }
                Choice::Compact => PickerItem::new("Compact outline").detail("Scene, status, POV, words and threads"),
                Choice::All => PickerItem::new("Show all columns"),
            })
            .collect();
        let view = cx.entity().downgrade();
        let pick = move |ix: usize, _: &mut Window, cx: &mut App| {
            let Some(choice) = choices.get(ix) else { return };
            view.update(cx, |this, cx| {
                match choice {
                    Choice::Toggle(column) if this.hidden.contains(column) => this.hidden.retain(|c| c != column),
                    Choice::Toggle(column) => this.hidden.push(*column),
                    Choice::Compact => this.hidden = vec![Column::Synopsis, Column::Goal, Column::Time],
                    Choice::All => this.hidden.clear(),
                }
                this.check_columns();
                this.relist();
                this.scroll_to_selection();
                cx.emit(StoryEvent::StateChanged);
                cx.notify();
            })
            .ok(); // The window may have closed.
        };
        Picker::open("Show or hide an outline column…", items, pick, window, cx)
            .update(cx, |picker, _| picker.set_help("planning.md#the-outline"));
    }
}

impl Column {
    pub const ALL: [Self; 8] =
        [Self::Title, Self::Status, Self::Pov, Self::Synopsis, Self::Goal, Self::Words, Self::Time, Self::Threads];

    /// Its name in the UI state.
    pub fn key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Status => "status",
            Self::Pov => "pov",
            Self::Synopsis => "synopsis",
            Self::Goal => "goal",
            Self::Words => "words",
            Self::Time => "time",
            Self::Threads => "threads",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|column| column.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Title => "Scene",
            Self::Status => "Status",
            Self::Pov => "POV",
            Self::Synopsis => "Synopsis",
            Self::Goal => "Goal",
            Self::Words => "Words",
            Self::Time => "Time",
            Self::Threads => "Threads",
        }
    }
}

/// The scenes' places in the list, sorted by a column. Equal ones stay in
/// reading order, and those with nothing in the column come last either way.
pub(super) fn sorted(scenes: &[SceneRow], column: Column, descending: bool) -> Vec<usize> {
    let mut rows: Vec<(usize, &SceneRow)> = scenes.iter().enumerate().collect();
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
        let scenes = Manuscript::of(&project, &Pending::new()).scenes;
        let titles = |column, descending| {
            let order = sorted(&scenes, column, descending);
            order.into_iter().map(|ix| scenes[ix].meta.title.clone()).collect::<Vec<_>>()
        };
        assert_eq!(titles(Column::Title, true), ["Coast", "Bells", "Arrival"]);
        assert_eq!(titles(Column::Goal, false), ["Coast", "Arrival", "Bells"]);
        assert_eq!(titles(Column::Goal, true), ["Arrival", "Coast", "Bells"]);
        assert_eq!(titles(Column::Status, true), ["Arrival", "Bells", "Coast"], "equal ones in reading order");
    }
}
