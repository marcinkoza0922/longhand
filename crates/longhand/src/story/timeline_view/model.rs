//! What the timeline view shows, worked out from the project without GPUI:
//! one [`Entry`] per event and scene, and the rows of each layout.

use std::collections::HashMap;

use longhand_core::story::records::{RecordRef, ThreadKind};
use longhand_core::story::time::{Precision, TimeRef};
use longhand_core::story::timeline::thread_members;
use longhand_core::story::{Event, Span, Thread};
use longhand_core::{Project, Slug};

use crate::binder::BinderRef;

/// How rows are ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// By story time.
    #[default]
    Story,
    /// As the manuscript is read.
    Reading,
    /// Scenes in story order beside the same scenes in reading order.
    Both,
}

impl Order {
    pub const ALL: [Order; 3] = [Self::Story, Self::Reading, Self::Both];

    pub fn key(self) -> &'static str {
        match self {
            Self::Story => "story",
            Self::Reading => "reading",
            Self::Both => "both",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Story => "Story",
            Self::Reading => "Reading",
            Self::Both => "Both",
        }
    }

    /// What the order shows, for its control's tooltip.
    pub fn tooltip(self) -> &'static str {
        match self {
            Self::Story => "In the order things happen",
            Self::Reading => "In the order of the manuscript",
            Self::Both => "The scenes in story order beside reading order",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Story => Self::Reading,
            Self::Reading => Self::Both,
            Self::Both => Self::Story,
        }
    }
}

/// What the lane columns stand for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lanes {
    #[default]
    None,
    /// A column per POV character.
    Pov,
    /// A column per thread.
    Thread,
}

impl Lanes {
    pub const ALL: [Lanes; 3] = [Self::None, Self::Pov, Self::Thread];

    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Pov => "pov",
            Self::Thread => "thread",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Pov => "POV",
            Self::Thread => "Threads",
        }
    }

    /// What the lanes show, for their control's tooltip.
    pub fn tooltip(self) -> &'static str {
        match self {
            Self::None => "One column",
            Self::Pov => "A column per point-of-view character",
            Self::Thread => "A column per thread",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::None => Self::Pov,
            Self::Pov => Self::Thread,
            Self::Thread => Self::None,
        }
    }
}

/// A scene told out of story sequence (`docs/design.md` §8, timeline view).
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
    /// 1-based.
    pub chapter: usize,
    /// 1-based, within the chapter.
    pub scene: usize,
    pub chapter_title: String,
}

impl Place {
    /// "Ch 2, sc 1".
    pub fn short(&self) -> String {
        format!("Ch {}, sc {}", self.chapter, self.scene)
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
    pub fn is_scene(&self) -> bool {
        matches!(self.item, TimeRef::Scene(_))
    }

    pub fn binder_ref(&self) -> BinderRef {
        match &self.item {
            TimeRef::Event(id) => BinderRef::Event(id.clone()),
            TimeRef::Scene(id) => BinderRef::Scene(id.clone()),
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
}

impl Data {
    pub fn build(project: &Project) -> Self {
        let timeline = project.timeline();
        let calendars = project.calendars();
        let events = project.records::<Event>();
        let threads = project.records::<Thread>();
        let unresolved: HashMap<&TimeRef, &String> =
            timeline.unresolved.iter().map(|(item, why)| (item, why)).collect();

        // Thread membership: events through `thread_members`, scenes through
        // their own `threads` and those of the events they depict.
        let mut event_threads: HashMap<&Slug, Vec<Slug>> = HashMap::new();
        for thread in threads.values() {
            for member in thread_members(thread, events, &timeline) {
                if let Some((id, _)) = events.get_key_value(&member) {
                    event_threads.entry(id).or_default().push(thread.id.clone());
                }
            }
        }
        let mut depicted_threads: HashMap<&Slug, Vec<Slug>> = HashMap::new();
        for (id, event) in events {
            for scene in &event.depicted_in {
                let list = depicted_threads.entry(scene).or_default();
                list.extend(event_threads.get(id).into_iter().flatten().cloned());
            }
        }
        let thread_order: HashMap<&Slug, usize> = threads.keys().enumerate().map(|(i, id)| (id, i)).collect();
        let sort_threads = |list: &mut Vec<Slug>| {
            list.sort_by_key(|id| thread_order.get(id).copied().unwrap_or(usize::MAX));
            list.dedup();
        };

        let display = |span: &Span, spec: Option<&longhand_core::story::TimeSpec>| -> (String, Option<String>) {
            let mut shown = calendars.format(span, None);
            let own = spec.filter(|s| s.after.is_none() && s.before.is_none()).and_then(|s| s.calendar.as_ref());
            if let Some(own) = own.filter(|c| *c != calendars.default_id() && calendars.get(c).is_some()) {
                shown = format!("{shown} ({})", calendars.format(span, Some(own)));
            }
            match spec.and_then(|s| s.label.as_deref()).map(str::trim).filter(|l| !l.is_empty()) {
                Some(label) => (label.to_owned(), Some(shown)),
                None => (shown, None),
            }
        };

        let mut entries: Vec<Entry> = Vec::with_capacity(timeline.story.len());
        for item in &timeline.story {
            let (title, spec, pov, participants, mut member_of, stale) = match &item.item {
                TimeRef::Event(id) => {
                    let Some(event) = events.get(id) else { continue };
                    let stale = project.staleness(&RecordRef::Event(id.clone())).is_some();
                    let threads = event_threads.get(id).cloned().unwrap_or_default();
                    (event.title.clone(), event.time.as_ref(), None, event.participants.clone(), threads, stale)
                }
                TimeRef::Scene(id) => {
                    let Some(scene) = project.scene(id) else { continue };
                    let meta = scene.meta();
                    let mut threads = meta.threads.clone();
                    threads.extend(depicted_threads.get(id).into_iter().flatten().cloned());
                    threads.retain(|t| thread_order.contains_key(t));
                    (meta.title.clone(), meta.time.as_ref(), meta.pov.clone(), Vec::new(), threads, false)
                }
            };
            sort_threads(&mut member_of);
            let (date, date_detail) = match &item.span {
                Some(span) => {
                    let (date, detail) = display(span, spec);
                    (Some(date), detail)
                }
                None => (None, None),
            };
            let place = match &item.item {
                TimeRef::Scene(id) => project.structure.position(id).map(|(c, s)| Place {
                    chapter: c + 1,
                    scene: s + 1,
                    chapter_title: project.structure.chapters[c].title.clone(),
                }),
                TimeRef::Event(_) => None,
            };
            let fuzzy = item.span.is_some_and(|s| {
                !s.is_instant() && matches!(s.precision, Precision::Year | Precision::Month | Precision::Range)
            });
            entries.push(Entry {
                unresolved: unresolved.get(&item.item).map(|why| (*why).clone()),
                item: item.item.clone(),
                title,
                span: item.span,
                date,
                date_detail,
                reading: item.reading,
                place,
                pov,
                participants,
                threads: member_of,
                stale,
                fuzzy,
                shift: None,
            });
        }
        mark_shifts(&mut entries);

        let index: HashMap<&TimeRef, usize> = entries.iter().enumerate().map(|(i, e)| (&e.item, i)).collect();
        let reading_order: Vec<usize> =
            timeline.reading_order().into_iter().filter_map(|item| index.get(&item.item).copied()).collect();

        // POV lanes in order of first appearance in reading order, then
        // unplaced scenes' POVs by name.
        let mut povs: Vec<Lane> = Vec::new();
        let scenes_read =
            reading_order.iter().map(|&i| &entries[i]).chain(entries.iter().filter(|e| e.reading.is_none()));
        for entry in scenes_read {
            if let Some(pov) = &entry.pov
                && !povs.iter().any(|lane| &lane.id == pov)
            {
                let name = project.entity(pov).map_or_else(|| pov.to_string(), |e| e.meta().name.clone());
                povs.push(Lane { id: pov.clone(), name, color: None, color_index: povs.len() });
            }
        }
        // Thread lanes: main threads first, then subplots, then arcs, each
        // by title; colors by index among all threads (by id).
        let mut thread_lanes: Vec<(ThreadKind, Lane)> = (threads.values().enumerate())
            .map(|(i, t)| {
                let lane = Lane { id: t.id.clone(), name: t.title.clone(), color: t.color.clone(), color_index: i };
                (t.kind, lane)
            })
            .collect();
        let rank = |kind: ThreadKind| match kind {
            ThreadKind::Main => 0,
            ThreadKind::Subplot => 1,
            ThreadKind::Arc => 2,
        };
        thread_lanes.sort_by(|(a, x), (b, y)| rank(*a).cmp(&rank(*b)).then_with(|| x.name.cmp(&y.name)));
        let thread_lanes = thread_lanes.into_iter().map(|(_, lane)| lane).collect();

        let story = story_layout(&entries, calendars);
        let reading = reading_layout(&entries, &reading_order, calendars);
        let both = both_layout(&entries, &reading_order, calendars);
        Self { entries, povs, threads: thread_lanes, story, reading, both }
    }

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
        let entry = &self.entries[entry];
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

/// The gap between two dated entries, by their starts; none if they start
/// together (their dates say so).
fn gap(
    entries: &[Entry],
    from: Option<usize>,
    to: usize,
    calendars: &longhand_core::story::Calendars,
) -> Option<String> {
    let from = entries[from?].span?;
    let to = entries[to].span?;
    (from.start != to.start).then(|| calendars.gap(from.start, to.start))
}

/// Dated entries by story time, then undated, then unresolved.
fn story_layout(entries: &[Entry], calendars: &longhand_core::story::Calendars) -> Layout {
    let mut layout = Layout::default();
    let dated: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].span.is_some()).collect();
    let mut previous = None;
    for &i in &dated {
        layout.rows.push(Row::Item { entry: i, gap: gap(entries, previous, i, calendars) });
        previous = Some(i);
    }
    // Bars: each fuzzy entry from its row to the last row starting before
    // its end, in the first slot free over that stretch.
    let mut slot_ends: Vec<usize> = Vec::new();
    for (row, &i) in dated.iter().enumerate() {
        let Some(span) = entries[i].span.filter(|_| entries[i].fuzzy) else { continue };
        let mut last = row;
        while last + 1 < dated.len() && entries[dated[last + 1]].span.is_some_and(|s| s.start < span.end) {
            last += 1;
        }
        let slot = match slot_ends.iter().position(|&end| end < row) {
            Some(slot) => {
                slot_ends[slot] = last;
                slot
            }
            None => {
                slot_ends.push(last);
                slot_ends.len() - 1
            }
        };
        layout.bars.push(Bar { entry: i, first_row: row, last_row: last, slot });
    }
    layout.slots = slot_ends.len();
    let undated: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].span.is_none()).collect();
    let (unresolved, undated): (Vec<usize>, Vec<usize>) =
        undated.into_iter().partition(|&i| entries[i].unresolved.is_some());
    push_section(&mut layout, "Undated", &undated);
    push_section(&mut layout, "Unresolved", &unresolved);
    layout
}

/// Entries as read, then those not in the manuscript (in story order).
fn reading_layout(entries: &[Entry], reading: &[usize], calendars: &longhand_core::story::Calendars) -> Layout {
    let mut layout = Layout::default();
    let mut previous = None;
    for &i in reading {
        layout.rows.push(Row::Item { entry: i, gap: gap(entries, previous, i, calendars) });
        previous = Some(i);
    }
    let rest: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].reading.is_none()).collect();
    push_section(&mut layout, "Not in reading order", &rest);
    layout
}

/// Dated, placed scenes in story order beside themselves in reading order;
/// then the scenes that can't be paired.
fn both_layout(entries: &[Entry], reading: &[usize], calendars: &longhand_core::story::Calendars) -> Layout {
    let paired = |i: &usize| entries[*i].is_scene() && entries[*i].span.is_some() && entries[*i].reading.is_some();
    let story: Vec<usize> = (0..entries.len()).filter(paired).collect();
    let read: Vec<usize> = reading.iter().copied().filter(paired).collect();
    let mut layout = Layout::default();
    for (k, (&s, &r)) in story.iter().zip(&read).enumerate() {
        let before = |list: &[usize]| k.checked_sub(1).map(|p| list[p]);
        layout.rows.push(Row::Pair {
            story: s,
            reading: r,
            story_gap: gap(entries, before(&story), s, calendars),
            reading_gap: gap(entries, before(&read), r, calendars),
        });
    }
    let scenes = |keep: &dyn Fn(&Entry) -> bool| -> Vec<usize> {
        let in_reading = reading.iter().copied().filter(|&i| entries[i].is_scene() && keep(&entries[i]));
        let unplaced = (0..entries.len()).filter(|&i| entries[i].is_scene() && entries[i].reading.is_none());
        in_reading.chain(unplaced.filter(|&i| keep(&entries[i]))).collect()
    };
    let undated = scenes(&|e| e.span.is_none() && e.unresolved.is_none());
    let unresolved = scenes(&|e| e.unresolved.is_some());
    let unplaced: Vec<usize> = (0..entries.len())
        .filter(|&i| entries[i].is_scene() && entries[i].span.is_some() && entries[i].reading.is_none())
        .collect();
    push_section(&mut layout, "Undated", &undated);
    push_section(&mut layout, "Unresolved", &unresolved);
    push_section(&mut layout, "Not in reading order", &unplaced);
    layout
}

fn push_section(layout: &mut Layout, title: &str, entries: &[usize]) {
    if entries.is_empty() {
        return;
    }
    layout.rows.push(Row::Header { title: title.to_owned(), count: entries.len() });
    layout.rows.extend(entries.iter().map(|&entry| Row::Item { entry, gap: None }));
}

/// Mark dated, placed scenes told out of sequence. Walking scenes in story
/// order, the longest run whose reading positions rise is the main line
/// (preferring, among runs as long, the one that ends earliest in reading
/// order); a scene off it is a flashback if it's read after the next scene
/// on the main line, else a flash-forward.
fn mark_shifts(entries: &mut [Entry]) {
    let scenes: Vec<(usize, usize)> = (entries.iter().enumerate())
        .filter(|(_, e)| e.is_scene() && e.span.is_some())
        .filter_map(|(i, e)| Some((i, e.reading?)))
        .collect();
    let n = scenes.len();
    if n < 2 {
        return;
    }
    // Longest increasing subsequence, O(n²): fine for a novel's scenes.
    let mut length = vec![1usize; n];
    let mut previous: Vec<Option<usize>> = vec![None; n];
    for j in 0..n {
        for i in 0..j {
            let better = length[i] + 1 > length[j]
                || (length[i] + 1 == length[j] && previous[j].is_some_and(|p| scenes[i].1 < scenes[p].1));
            if scenes[i].1 < scenes[j].1 && better {
                length[j] = length[i] + 1;
                previous[j] = Some(i);
            }
        }
    }
    let best = (0..n).max_by(|&a, &b| length[a].cmp(&length[b]).then(scenes[b].1.cmp(&scenes[a].1)));
    let mut main = vec![false; n];
    let mut at = best;
    while let Some(i) = at {
        main[i] = true;
        at = previous[i];
    }
    for k in (0..n).filter(|&k| !main[k]) {
        let next_main = (k + 1..n).find(|&m| main[m]).map(|m| scenes[m].1);
        let reading = scenes[k].1;
        let shift = match next_main {
            Some(next) if reading > next => Shift::Flashback,
            _ => Shift::FlashForward,
        };
        entries[scenes[k].0].shift = Some(shift);
    }
}
