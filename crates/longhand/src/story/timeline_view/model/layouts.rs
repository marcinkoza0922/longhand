//! The rows of each order: story order (with the fuzzy times' bars),
//! reading order, and Both, each followed by the sections of what it can't
//! place.

use super::{Bar, Entry, Layout, Row};

/// The gap between two dated entries, by their starts; none if they start
/// together (their dates say so).
fn gap(
    entries: &[Entry],
    from: Option<usize>,
    to: usize,
    calendars: &longhand_core::story::Calendars,
) -> Option<String> {
    let from = entries.get(from?)?.span?;
    let to = entries.get(to)?.span?;
    (from.start != to.start).then(|| calendars.gap(from.start, to.start))
}

/// Dated entries by story time, then undated, then unresolved.
pub(super) fn story_layout(entries: &[Entry], calendars: &longhand_core::story::Calendars) -> Layout {
    let mut layout = Layout::default();
    let dated: Vec<usize> = indices(entries, |e| e.span.is_some()).collect();
    let mut previous = None;
    for &i in &dated {
        layout.rows.push(Row::Item { entry: i, gap: gap(entries, previous, i, calendars) });
        previous = Some(i);
    }
    // Bars: each fuzzy entry from its row to the last row starting before
    // its end, in the first slot free over that stretch.
    let mut slot_ends: Vec<usize> = Vec::new();
    for (row, &i) in dated.iter().enumerate() {
        let Some(span) = entries.get(i).filter(|e| e.fuzzy).and_then(|e| e.span) else { continue };
        let starts_before_end = |j: &&usize| entries.get(**j).and_then(|e| e.span).is_some_and(|s| s.start < span.end);
        let last = row + dated.iter().skip(row + 1).take_while(starts_before_end).count();
        let slot = match slot_ends.iter_mut().enumerate().find(|(_, end)| **end < row) {
            Some((slot, end)) => {
                *end = last;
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
    let undated: Vec<usize> = indices(entries, |e| e.span.is_none() && e.unresolved.is_none()).collect();
    let unresolved: Vec<usize> = indices(entries, |e| e.span.is_none() && e.unresolved.is_some()).collect();
    push_section(&mut layout, "Undated", &undated);
    push_section(&mut layout, "Unresolved", &unresolved);
    layout
}

/// Entries as read, then those not in the manuscript (in story order).
pub(super) fn reading_layout(
    entries: &[Entry],
    reading: &[usize],
    calendars: &longhand_core::story::Calendars,
) -> Layout {
    let mut layout = Layout::default();
    let mut previous = None;
    for &i in reading {
        layout.rows.push(Row::Item { entry: i, gap: gap(entries, previous, i, calendars) });
        previous = Some(i);
    }
    let rest: Vec<usize> = indices(entries, |e| e.reading.is_none()).collect();
    push_section(&mut layout, "Not in reading order", &rest);
    layout
}

/// Dated, placed scenes in story order beside themselves in reading order;
/// then the scenes that can't be paired.
pub(super) fn both_layout(entries: &[Entry], reading: &[usize], calendars: &longhand_core::story::Calendars) -> Layout {
    let is_paired = |e: &Entry| e.is_document() && e.span.is_some() && e.reading.is_some();
    let paired = |i: &usize| entries.get(*i).is_some_and(is_paired);
    let story: Vec<usize> = indices(entries, is_paired).collect();
    let read: Vec<usize> = reading.iter().copied().filter(paired).collect();
    let mut layout = Layout::default();
    for (k, (&s, &r)) in story.iter().zip(&read).enumerate() {
        let before = |list: &[usize]| k.checked_sub(1).and_then(|p| list.get(p).copied());
        layout.rows.push(Row::Pair {
            story: s,
            reading: r,
            story_gap: gap(entries, before(&story), s, calendars),
            reading_gap: gap(entries, before(&read), r, calendars),
        });
    }
    let scenes = |keep: &dyn Fn(&Entry) -> bool| -> Vec<usize> {
        let kept = |i: &usize| entries.get(*i).is_some_and(|e| e.is_document() && keep(e));
        let in_reading = reading.iter().copied().filter(kept);
        let unplaced = indices(entries, |e| e.reading.is_none()).filter(kept);
        in_reading.chain(unplaced).collect()
    };
    let undated = scenes(&|e| e.span.is_none() && e.unresolved.is_none());
    let unresolved = scenes(&|e| e.unresolved.is_some());
    let unplaced: Vec<usize> =
        indices(entries, |e| e.is_document() && e.span.is_some() && e.reading.is_none()).collect();
    push_section(&mut layout, "Undated", &undated);
    push_section(&mut layout, "Unresolved", &unresolved);
    push_section(&mut layout, "Not in reading order", &unplaced);
    layout
}

/// The indices of the entries `keep` holds for, in order.
fn indices(entries: &[Entry], keep: impl Fn(&Entry) -> bool) -> impl Iterator<Item = usize> {
    entries.iter().enumerate().filter(move |(_, e)| keep(e)).map(|(i, _)| i)
}

fn push_section(layout: &mut Layout, title: &str, entries: &[usize]) {
    if entries.is_empty() {
        return;
    }
    layout.rows.push(Row::Header { title: title.to_owned(), count: entries.len() });
    layout.rows.extend(entries.iter().map(|&entry| Row::Item { entry, gap: None }));
}
