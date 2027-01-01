//! What the timeline view shows, worked out from the project without GPUI:
//! one [`Entry`] per event and scene, and the rows of each layout.
//!
//! [`modes`] holds the orders and lanes the view switches between,
//! [`build`] works out the entries and lanes, and [`layouts`] the rows.

mod build;
mod layouts;
mod modes;

use longhand_core::Slug;
use longhand_core::story::Span;
use longhand_core::story::time::TimeRef;

pub use self::modes::{Lanes, Order};
use crate::binder::BinderRef;

/// A scene told out of story sequence (`docs/design/ui/views/timeline.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shift {
    /// Read after scenes that happen later: the story goes back.
    Flashback,
    /// Read before scenes that happen earlier: the story jumps ahead.
    FlashForward,
}

impl Shift {
    pub fn label(self) -> &'static str {
        match self {
            Self::Flashback => "flashback",
            Self::FlashForward => "flash-forward",
        }
    }
}

/// A scene's place in the manuscript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// What its section is called, "Chapter".
    pub level: String,
    /// 1-based.
    pub chapter: usize,
    /// 1-based, within the chapter.
    pub scene: usize,
    pub chapter_title: String,
}

impl Place {
    /// "Ch 2, sc 1"; levels with other names are short enough: "Act 2, sc 1".
    pub fn short(&self) -> String {
        let level = if self.level == "Chapter" { "Ch" } else { &self.level };
        format!("{level} {}, sc {}", self.chapter, self.scene)
    }
}

/// An event or a scene, as the view shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub item: TimeRef,
    pub title: String,
    pub span: Option<Span>,
    /// The date as displayed: the time's label, or the span in the default
    /// calendar (and in the record's own calendar, in brackets, if that's
    /// another one).
    pub date: Option<String>,
    /// With a label: the span it stands for.
    pub date_detail: Option<String>,
    /// Why the time didn't resolve.
    pub unresolved: Option<String>,
    /// Its place in reading order (a scene's index among placed scenes; an
    /// event's first depicting scene's).
    pub reading: Option<usize>,
    /// A scene's chapter and number.
    pub place: Option<Place>,
    /// A scene's POV character.
    pub pov: Option<Slug>,
    /// An event's participants.
    pub participants: Vec<Slug>,
    /// The threads it belongs to.
    pub threads: Vec<Slug>,
    /// An event whose sources changed since it was written.
    pub stale: bool,
    /// Known only to a year, a month or a range: drawn as a bar.
    pub fuzzy: bool,
    /// A dated, placed scene told out of story sequence.
    pub shift: Option<Shift>,
}

impl Entry {
    pub fn is_document(&self) -> bool {
        matches!(self.item, TimeRef::Scene(_))
    }

    pub fn binder_ref(&self) -> BinderRef {
        match &self.item {
            TimeRef::Event(id) => BinderRef::Event(id.clone()),
            TimeRef::Scene(id) => BinderRef::Document(id.clone()),
        }
    }
}

/// A lane column: a POV character or a thread.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub id: Slug,
    pub name: String,
    /// A thread's `color` key.
    pub color: Option<String>,
    /// For the color: the thread's index among the threads (by id), or the
    /// character's among the POV lanes.
    pub color_index: usize,
}

/// How an entry belongs to a lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// The scene's POV, or a member of the thread.
    Member,
    /// An event the POV character takes part in.
    Participant,
}

/// Which column of the Both layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Story,
    Reading,
}

impl Side {
    /// 0 for the story column, 1 for the reading column, for element ids.
    pub fn index(self) -> usize {
        match self {
            Self::Story => 0,
            Self::Reading => 1,
        }
    }
}

/// A row of a layout.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    /// A section's title: undated, unresolved or not in reading order.
    Header { title: String, count: usize },
    /// An entry, with the gap from the row above if both are dated.
    Item { entry: usize, gap: Option<String> },
    /// Both: the `story`-th scene in story order beside the `reading`-th in
    /// reading order, each with its gap.
    Pair { story: usize, reading: usize, story_gap: Option<String>, reading_gap: Option<String> },
}

/// A fuzzy time's bar, from its own row to the last row that starts
/// before it ends, in a slot so bars don't overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub entry: usize,
    pub first_row: usize,
    pub last_row: usize,
    pub slot: usize,
}

/// The rows of one order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    pub rows: Vec<Row>,
    /// Story order only.
    pub bars: Vec<Bar>,
    pub slots: usize,
}

impl Layout {
    /// The row showing an entry (on `side`, in Both).
    pub fn row_of(&self, entry: usize, side: Side) -> Option<usize> {
        self.rows.iter().position(|row| match *row {
            Row::Item { entry: e, .. } => e == entry,
            Row::Pair { story, reading, .. } => match side {
                Side::Story => story == entry,
                Side::Reading => reading == entry,
            },
            Row::Header { .. } => false,
        })
    }

    /// The entry a row shows (on `side`, in Both).
    pub fn entry_at(&self, row: usize, side: Side) -> Option<usize> {
        match *self.rows.get(row)? {
            Row::Item { entry, .. } => Some(entry),
            Row::Pair { story, reading, .. } => Some(if side == Side::Story { story } else { reading }),
            Row::Header { .. } => None,
        }
    }

    /// Selectable rows (all but headers), in order.
    pub fn selectable(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().enumerate().filter(|(_, row)| !matches!(row, Row::Header { .. })).map(|(i, _)| i)
    }
}

/// Everything the view shows, for every layout.
#[derive(Debug, Clone, Default)]
pub struct Data {
    /// In story order.
    pub entries: Vec<Entry>,
    pub povs: Vec<Lane>,
    pub threads: Vec<Lane>,
    pub story: Layout,
    pub reading: Layout,
    pub both: Layout,
    /// What the sections that hold scenes are called, "Chapter".
    pub level: String,
}

impl Data {
    pub fn layout(&self, order: Order) -> &Layout {
        match order {
            Order::Story => &self.story,
            Order::Reading => &self.reading,
            Order::Both => &self.both,
        }
    }

    pub fn lanes(&self, lanes: Lanes) -> &[Lane] {
        match lanes {
            Lanes::None => &[],
            Lanes::Pov => &self.povs,
            Lanes::Thread => &self.threads,
        }
    }

    /// How an entry belongs to a lane, if it does.
    pub fn mark(&self, entry: usize, lanes: Lanes, lane: usize) -> Option<Mark> {
        let entry = self.entries.get(entry)?;
        let lane = self.lanes(lanes).get(lane)?;
        match lanes {
            Lanes::None => None,
            Lanes::Pov if entry.pov.as_ref() == Some(&lane.id) => Some(Mark::Member),
            Lanes::Pov if entry.participants.contains(&lane.id) => Some(Mark::Participant),
            Lanes::Pov => None,
            Lanes::Thread => entry.threads.contains(&lane.id).then_some(Mark::Member),
        }
    }

    pub fn find(&self, item: &TimeRef) -> Option<usize> {
        self.entries.iter().position(|e| &e.item == item)
    }
}
