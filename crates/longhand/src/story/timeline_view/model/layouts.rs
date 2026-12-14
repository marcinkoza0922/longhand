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
    let from = entries[from?].span?;
    let to = entries[to].span?;
    (from.start != to.start).then(|| calendars.gap(from.start, to.start))
}

/// Dated entries by story time, then undated, then unresolved.
pub(super) fn story_layout(entries: &[Entry], calendars: &longhand_core::story::Calendars) -> Layout {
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
    let rest: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].reading.is_none()).collect();
    push_section(&mut layout, "Not in reading order", &rest);
    layout
}

/// Dated, placed scenes in story order beside themselves in reading order;
/// then the scenes that can't be paired.
pub(super) fn both_layout(entries: &[Entry], reading: &[usize], calendars: &longhand_core::story::Calendars) -> Layout {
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
