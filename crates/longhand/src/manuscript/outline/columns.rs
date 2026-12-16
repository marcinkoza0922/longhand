//! The outline's columns, and sorting by them.

use std::cmp::Ordering;

use super::super::model::SceneRow;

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
        Column::Title => by(&mut rows, |scene| text(&scene.meta.title), way),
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
