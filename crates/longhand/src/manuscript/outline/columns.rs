//! The outline's columns, and sorting by them.

use std::cmp::Ordering;

use gpui_kit::{AnyElement, Context, Window};
use longhand_core::num::LossyFrom as _;

use super::super::dropdown::{Dropdown, Host, Row};
use super::super::model::Manuscript;
use super::{ItemRef, Line, OutlineView, Sort};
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
    Location,
    Author,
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
        Column::ALL.into_iter()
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

    /// The document title is pinned. Move past any hidden columns in one step.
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
                self.hidden = self.order.iter().copied().filter(|c| !Column::COMPACT.contains(c)).collect();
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
    pub(super) const COMPACT: [Self; 5] = [Self::Title, Self::Status, Self::Pov, Self::Words, Self::Threads];

    pub const ALL: [Self; 10] = [
        Self::Title,
        Self::Status,
        Self::Pov,
        Self::Synopsis,
        Self::Goal,
        Self::Words,
        Self::Time,
        Self::Threads,
        Self::Location,
        Self::Author,
    ];

    /// Its name in the UI state.
    pub fn key(self, _book: &Manuscript) -> &str {
        match self {
            Self::Title => "title",
            Self::Status => "status",
            Self::Pov => "pov",
            Self::Synopsis => "synopsis",
            Self::Goal => "goal",
            Self::Words => "words",
            Self::Time => "time",
            Self::Threads => "threads",
            Self::Location => "location",
            Self::Author => "author",
        }
    }

    pub fn from_key(key: &str, book: &Manuscript) -> Option<Self> {
        Self::ALL.into_iter().find(|column| column.key(book) == key)
    }

    pub fn label(self, _book: &Manuscript) -> &str {
        match self {
            Self::Title => "Title",
            Self::Status => "Status",
            Self::Pov => "POV",
            Self::Synopsis => "Synopsis",
            Self::Goal => "Goal",
            Self::Words => "Words",
            Self::Time => "Time",
            Self::Threads => "Threads",
            Self::Location => "Location",
            Self::Author => "Author",
        }
    }

    pub(super) fn initial_width(self) -> u16 {
        match self {
            Self::Title => 220,
            Self::Synopsis => 184,
            Self::Status => 82,
            Self::Pov | Self::Location | Self::Author => 112,
            Self::Goal | Self::Words => 78,
            Self::Time => 160,
            Self::Threads => 94,
        }
    }
}

/// Sort siblings independently, then visit each folder before its children.
/// Keep ties in Binder order and put missing values last in both directions.
pub(super) fn sorted(
    book: &Manuscript,
    rows: Vec<Line>,
    sort: Sort,
    editing: Option<&ItemRef>,
    previous: &[Line],
) -> Vec<Line> {
    let parent = |line: &Line| match line {
        Line::Document(ix) => book.scenes.get(*ix).and_then(|s| s.parent.as_ref()),
        Line::Section(ix) => book.sections.get(*ix).and_then(|s| s.parent.as_ref()),
        Line::Unplaced(_) | Line::Gap(_) => None,
    };
    let mut siblings = std::collections::BTreeMap::<_, Vec<Line>>::new();
    for line in rows {
        if matches!(line, Line::Document(_) | Line::Section(_)) {
            siblings.entry(parent(&line)).or_default().push(line);
        }
    }
    for (folder, group) in &mut siblings {
        sort_group(book, group, sort);
        if let Some(edit) = editing
            && let Some(new) = group.iter().position(|line| book.line_item(line).as_ref() == Some(edit))
            && let Some(old) = previous.iter().filter(|line| parent(line) == *folder)
                .position(|line| book.line_item(line).as_ref() == Some(edit))
        {
            let edited = group.remove(new);
            group.insert(old.min(group.len()), edited);
        }
        group.reverse();
    }
    let mut stack = siblings.remove(&book.scope_id.as_ref()).unwrap_or_default();
    let mut result = Vec::new();
    while let Some(line) = stack.pop() {
        if let Line::Section(ix) = line
            && let Some(folder) = book.sections.get(ix)
            && let Some(children) = siblings.remove(&Some(&folder.id))
        {
            stack.extend(children);
        }
        result.push(line);
    }
    result
}

fn sort_group(book: &Manuscript, rows: &mut [Line], sort: Sort) {
    let way = |order: Ordering| if sort.descending { order.reverse() } else { order };
    let text = |text: &str| Some(text.trim().to_lowercase()).filter(|text| !text.is_empty());
    let scene = |line: &Line| match line {
        Line::Document(ix) => book.scenes.get(*ix),
        Line::Section(_) | Line::Gap(_) | Line::Unplaced(_) => None,
    };
    let folder = |line: &Line| match line {
        Line::Section(ix) => book.sections.get(*ix),
        Line::Document(_) | Line::Gap(_) | Line::Unplaced(_) => None,
    };
    match sort.column {
        Column::Title => by(rows, |l| scene(l).and_then(|s| text(&s.label)).or_else(|| text(&folder(l)?.title)), way),
        Column::Status => by(rows, |l| Some(scene(l)?.meta.status), way),
        Column::Pov => by(rows, |l| text(scene(l)?.pov.as_deref()?), way),
        Column::Synopsis => by(rows, |l| {
            scene(l).and_then(|s| text(&s.meta.synopsis)).or_else(|| text(&folder(l)?.synopsis))
        }, way),
        Column::Goal => by(rows, |l| scene(l)?.meta.goal_words, way),
        Column::Words => by(rows, |l| scene(l).map(|s| s.words).or_else(|| Some(folder(l)?.draft_words)), way),
        Column::Time => by(rows, |l| scene(l)?.when.span().map(|span| (span.start, span.end)), way),
        Column::Threads => by(rows, |l| {
            let threads = scene(l).map(|s| &s.threads).or_else(|| Some(&folder(l)?.threads))?;
            text(&threads.iter().map(|t| t.title.as_str()).collect::<Vec<_>>().join(", "))
        }, way),
        Column::Location => by(rows, |l| text(scene(l)?.location.as_deref()?), way),
        Column::Author => by(rows, |l| text(&scene(l)?.author), way),
    }
}

fn by<K: Ord>(
    rows: &mut [Line],
    key: impl Fn(&Line) -> Option<K>,
    way: impl Fn(Ordering) -> Ordering,
) {
    rows.sort_by(|a, b| match (key(a), key(b)) {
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
    fn outline_includes_location_and_author_columns() {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let book = Manuscript::of(&project, &Pending::new());
        assert_eq!(Column::from_key("location", &book), Some(Column::Location));
        assert_eq!(Column::from_key("author", &book), Some(Column::Author));
    }

    #[test]
    fn sorts_with_nothing_last_either_way() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let chapter = project.structure.sections[0].id.clone();
        for (title, goal) in [("Arrival", Some(900)), ("Bells", None), ("Coast", Some(400))] {
            let id = project.append_document(&chapter, title).unwrap();
            let mut meta = project.document(&id).unwrap().meta().clone();
            meta.goal_words = goal;
            project.set_document_meta(meta).unwrap();
        }
        project.delete_document(&Slug::new("untitled-scene").unwrap()).unwrap();
        let book = Manuscript::of(&project, &Pending::new());
        let titles = |column, descending| {
            let order = sorted(&book, book.lines.clone(), Sort { column, descending }, None, &[]);
            order.into_iter()
                .filter_map(|line| match line {
                    Line::Document(ix) => Some(book.scenes[ix].meta.title.clone()),
                    Line::Section(_) | Line::Gap(_) | Line::Unplaced(_) => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(titles(Column::Title, true), ["Coast", "Bells", "Arrival"]);
        assert_eq!(titles(Column::Goal, false), ["Coast", "Arrival", "Bells"]);
        assert_eq!(titles(Column::Goal, true), ["Arrival", "Coast", "Bells"]);
        assert_eq!(titles(Column::Status, true), ["Arrival", "Bells", "Coast"], "equal ones in reading order");
    }
}
