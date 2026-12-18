//! The timeline's model, without GPUI: the rows of each order, dates,
//! places and gaps, scenes told out of sequence, fuzzy times' bars, lanes,
//! the Both layout's pairs, and stale events.

use longhand_core::Project;

use super::super::model::{Data, Entry, Lanes, Mark, Order, Row, Shift, Side};
use super::{project, write};

/// The titles a layout's rows show: section headers as `# Title`, pairs as
/// `story | reading`.
fn titles(data: &Data, order: Order) -> Vec<String> {
    let title = |entry: usize| data.entries[entry].title.clone();
    (data.layout(order).rows.iter())
        .map(|row| match row {
            Row::Header { title, .. } => format!("# {title}"),
            Row::Item { entry, .. } => title(*entry),
            Row::Pair { story, reading, .. } => format!("{} | {}", title(*story), title(*reading)),
        })
        .collect()
}

fn entry<'a>(data: &'a Data, title: &str) -> (usize, &'a Entry) {
    data.entries.iter().enumerate().find(|(_, e)| e.title == title).unwrap_or_else(|| panic!("no entry {title}"))
}

/// The gap shown above an entry's row in an order.
fn gap_before(data: &Data, order: Order, title: &str) -> Option<String> {
    let (index, _) = entry(data, title);
    data.layout(order).rows.iter().find_map(|row| match row {
        Row::Item { entry, gap } if *entry == index => Some(gap.clone()),
        _ => None,
    })?
}

// ---- The model --------------------------------------------------------------

#[test]
fn story_order_lists_dated_items_then_undated_then_unresolved() {
    let (_dir, project) = project();
    let data = Data::build(&project);
    assert_eq!(
        titles(&data, Order::Story),
        [
            "Childhood",
            "A letter",
            "The war",
            "Opening",
            "The meeting",
            "Dinner",
            "Draft",
            "Ending",
            "# Undated",
            "No time",
            "Someday",
            "# Unresolved",
            "Lost",
        ]
    );
    let (_, lost) = entry(&data, "Lost");
    assert!(lost.unresolved.as_deref().is_some_and(|why| why.contains("missing")), "{lost:?}");
    assert_eq!(lost.date, None);
}

#[test]
fn reading_order_follows_the_manuscript_then_lists_the_rest() {
    let (_dir, project) = project();
    let data = Data::build(&project);
    let rows = titles(&data, Order::Reading);
    assert_eq!(
        rows[..7],
        ["Opening", "The meeting", "Dinner", "Childhood", "Ending", "No time", "# Not in reading order"]
    );
    let mut rest = rows[7..].to_vec();
    rest.sort();
    assert_eq!(rest, ["A letter", "Draft", "Lost", "Someday", "The war"]);
}

#[test]
fn dates_show_labels_and_places_show_chapter_and_number() {
    let (_dir, project) = project();
    let data = Data::build(&project);
    let (_, childhood) = entry(&data, "Childhood");
    assert_eq!(childhood.date.as_deref(), Some("early 1880"));
    assert!(childhood.date_detail.as_deref().is_some_and(|d| d.contains("1880")), "{childhood:?}");
    assert!(childhood.fuzzy);
    assert_eq!(childhood.place.as_ref().map(|p| p.short()), Some("Ch 2, sc 1".to_owned()));
    let (_, opening) = entry(&data, "Opening");
    assert!(opening.date.as_deref().is_some_and(|d| d.contains("1900") && d.contains("10:00")), "{opening:?}");
    assert!(!opening.fuzzy);
    let (_, draft) = entry(&data, "Draft");
    assert_eq!(draft.place, None, "unplaced");
}

#[test]
fn gaps_are_between_dated_rows_and_not_between_rows_that_start_together() {
    let (_dir, project) = project();
    let data = Data::build(&project);
    assert_eq!(gap_before(&data, Order::Story, "Childhood"), None, "the first row");
    assert_eq!(gap_before(&data, Order::Story, "The meeting"), None, "the same start as Opening");
    assert_eq!(gap_before(&data, Order::Story, "Dinner").as_deref(), Some("6 hours later"));
    assert_eq!(gap_before(&data, Order::Story, "Someday"), None, "undated");
    // In reading order a gap can go back.
    assert!(gap_before(&data, Order::Reading, "Childhood").is_some_and(|g| g.ends_with("years earlier")));
    assert_eq!(gap_before(&data, Order::Reading, "No time"), None);
}

#[test]
fn a_scene_told_out_of_sequence_is_marked() {
    let (_dir, project) = project();
    let data = Data::build(&project);
    let shifts: Vec<(&str, Shift)> = data.entries.iter().filter_map(|e| Some((e.title.as_str(), e.shift?))).collect();
    assert_eq!(shifts, [("Childhood", Shift::Flashback)]);
}

#[test]
fn fuzzy_times_are_bars_down_to_the_last_row_they_cover() {
    let (_dir, project) = project();
    let data = Data::build(&project);
    let bars: Vec<(String, usize, usize)> = (data.story.bars.iter())
        .map(|bar| (data.entries[bar.entry].title.clone(), bar.first_row, bar.last_row))
        .collect();
    // Childhood (January to March 1880) covers A letter's row; the war is a
    // year on its own row.
    assert_eq!(bars, [("Childhood".to_owned(), 0, 1), ("The war".to_owned(), 2, 2)]);
    assert_eq!(data.story.slots, 1, "the bars don't overlap");
    assert!(data.reading.bars.is_empty() && data.both.bars.is_empty());
}

#[test]
fn lanes_by_pov_and_by_thread() {
    let (_dir, project) = project();
    let data = Data::build(&project);
    let names: Vec<&str> = data.povs.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Alice Ames", "Bob Brand"], "in order of first appearance in reading order");
    let threads: Vec<&str> = data.threads.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(threads, ["Main"]);
    let mark = |title: &str, lanes: Lanes, lane: usize| data.mark(entry(&data, title).0, lanes, lane);
    assert_eq!(mark("Opening", Lanes::Pov, 0), Some(Mark::Member));
    assert_eq!(mark("Opening", Lanes::Pov, 1), None);
    assert_eq!(mark("The meeting", Lanes::Pov, 0), Some(Mark::Participant));
    assert_eq!(mark("The meeting", Lanes::Pov, 1), Some(Mark::Participant));
    assert_eq!(mark("Dinner", Lanes::Pov, 1), Some(Mark::Member));
    assert_eq!(mark("The war", Lanes::Thread, 0), Some(Mark::Member), "names the thread");
    assert_eq!(mark("Opening", Lanes::Thread, 0), Some(Mark::Member), "by its frontmatter");
    assert_eq!(mark("Dinner", Lanes::Thread, 0), None);
    assert_eq!(mark("Opening", Lanes::None, 0), None);
}

#[test]
fn both_pairs_scenes_in_story_order_with_the_same_scenes_in_reading_order() {
    let (_dir, project) = project();
    let data = Data::build(&project);
    assert_eq!(
        titles(&data, Order::Both),
        [
            "Childhood | Opening",
            "Opening | Dinner",
            "Dinner | Childhood",
            "Ending | Ending",
            "# Undated",
            "No time",
            "# Not in reading order",
            "Draft",
        ]
    );
    let layout = data.layout(Order::Both);
    let (childhood, _) = entry(&data, "Childhood");
    assert_eq!(layout.row_of(childhood, Side::Story), Some(0));
    assert_eq!(layout.row_of(childhood, Side::Reading), Some(2));
}

#[test]
fn stale_events_are_marked() {
    let (_dir, project) = project();
    let root = project.root().to_path_buf();
    drop(project);
    // An event based on Opening as it was before an edit.
    write(
        &root,
        "codex/events/the-war.md",
        "---\nid: the-war\ntype: event\nname: Stale\nsource_hashes: { opening: \"b3:0000000000000000\" }\n---\n",
    );
    let data = Data::build(&Project::open(&root).unwrap());
    assert!(entry(&data, "Stale").1.stale);
    assert!(!entry(&data, "The war").1.stale);
}
