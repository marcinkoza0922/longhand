//! Tests for the timeline view.
use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::AppContext as _;
use longhand_core::{Project, Slug};

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::model::{Data, Lanes, Mark, Order, Row, Shift, Side};
use super::{ROW_H, TimelineView};
use crate::binder::BinderRef;
use crate::config::{Config, Preset};
use crate::story::StoryEvent;

type Events = Rc<RefCell<Vec<StoryEvent>>>;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn scene(id: &str, title: &str, meta: &str) -> String {
    format!("---\nid: {id}\ntitle: {title}\n{meta}---\n\nProse of {title}.\n")
}

/// A small novel in the Gregorian calendar:
///
/// - chapter one: Opening (1 May 1900, 10:00, Alice), Dinner (6 hours
///   after Opening, Bob);
/// - chapter two: Childhood (January to March 1880, Alice: a flashback),
///   Ending (3 May 1900, Alice), No time (undated);
/// - unplaced: Draft (2 May 1900).
///
/// Events: The meeting (as Opening, depicted in it, Alice and Bob), The war
/// (1890, thread Main, Bob), A letter (10 February 1880, inside
/// Childhood's range), Lost (relative to a missing event: unresolved),
/// Someday (no time). Thread Main also holds Opening by its frontmatter.
fn novel(root: &Path) {
    write(
        root,
        "manuscript/structure.toml",
        concat!(
            "[[chapter]]\nid = \"one\"\ntitle = \"One\"\nscenes = [\"opening\", \"dinner\"]\n\n",
            "[[chapter]]\nid = \"two\"\ntitle = \"Two\"\nscenes = [\"childhood\", \"ending\", \"no-time\"]\n",
        ),
    );
    fs::remove_file(root.join("manuscript/scenes/untitled-scene.md")).unwrap();
    let scenes = [
        ("opening", "Opening", "pov: alice\ntime: { at: \"1900-05-01T10:00\" }\nthreads: [main]\n"),
        ("dinner", "Dinner", "pov: bob\ntime: { after: { scene: opening, offset: 6h } }\n"),
        ("childhood", "Childhood", "pov: alice\ntime: { from: \"1880-01\", to: \"1880-03\", label: \"early 1880\" }\n"),
        ("ending", "Ending", "pov: alice\ntime: { at: \"1900-05-03\" }\n"),
        ("no-time", "No time", ""),
        ("draft", "Draft", "time: { at: \"1900-05-02\" }\n"),
    ];
    for (id, title, meta) in scenes {
        write(root, &format!("manuscript/scenes/{id}.md"), &scene(id, title, meta));
    }
    let events = [
        (
            "meeting",
            "The meeting",
            "time = { at = \"1900-05-01T10:00\" }\nparticipants = [\"alice\", \"bob\"]\ndepicted_in = [\"opening\"]\n",
        ),
        ("war", "The war", "time = { at = \"1890\" }\nparticipants = [\"bob\"]\nthreads = [\"main\"]\n"),
        ("letter", "A letter", "time = { at = \"1880-02-10\" }\n"),
        ("lost", "Lost", "time = { after = { event = \"missing\", offset = \"1d\" } }\n"),
        ("someday", "Someday", ""),
    ];
    for (id, title, rest) in events {
        write(root, &format!("timeline/events/{id}.toml"), &format!("id = \"{id}\"\ntitle = \"{title}\"\n{rest}"));
    }
    write(root, "threads/main.toml", "id = \"main\"\ntitle = \"Main\"\nkind = \"main\"\ncolor = \"thread-1\"\n");
    for (id, name) in [("alice", "Alice Ames"), ("bob", "Bob Brand")] {
        write(
            root,
            &format!("bible/characters/{id}.md"),
            &format!("---\nid: {id}\ntype: character\nname: {name}\n---\n"),
        );
    }
}

fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    novel(&root);
    let project = Project::open(&root).unwrap();
    (dir, project)
}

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

fn entry<'a>(data: &'a Data, title: &str) -> (usize, &'a super::Entry) {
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
        "timeline/events/the-war.toml",
        "id = \"the-war\"\ntitle = \"Stale\"\nsource_hashes = { opening = \"b3:0000000000000000\" }\n",
    );
    let data = Data::build(&Project::open(&root).unwrap());
    assert!(entry(&data, "Stale").1.stale);
    assert!(!entry(&data, "The war").1.stale);
}

// ---- The view ---------------------------------------------------------------

struct Setup<'a> {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
    view: Entity<TimelineView>,
    cx: &'a mut VisualTestContext,
    events: Events,
}

fn setup(cx: &mut TestAppContext, preset: Preset) -> Setup<'_> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let mut config = Config::default();
        config.keymap.preset = preset;
        crate::app::init_with(config, None, cx);
    });
    let (dir, project) = project();
    let root = project.root().to_path_buf();
    let (view, cx) = cx.add_window_view(|window, cx| TimelineView::new(&project, window, cx));
    let events = Events::default();
    let sink = events.clone();
    cx.update(|window, cx| {
        cx.subscribe(&view, move |_, event: &StoryEvent, _| sink.borrow_mut().push(event.clone())).detach();
        view.update(cx, |view, cx| view.focus(window, cx));
    });
    cx.run_until_parked();
    Setup { _dir: dir, root, view, cx, events }
}

impl Setup<'_> {
    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn selected(&mut self) -> Option<BinderRef> {
        self.view.read_with(self.cx, |view, _| view.selected())
    }

    fn take_events(&self) -> Vec<StoryEvent> {
        self.events.borrow_mut().drain(..).collect()
    }

    fn redraw(&mut self) {
        self.cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        self.cx.run_until_parked();
    }
}

fn scene_ref(id: &str) -> Option<BinderRef> {
    Some(BinderRef::Scene(slug(id)))
}

fn event_ref(id: &str) -> Option<BinderRef> {
    Some(BinderRef::Event(slug(id)))
}

#[gpui::test]
fn arrows_select_and_enter_opens(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard);
    assert_eq!(s.selected(), scene_ref("childhood"), "the first row is selected");
    s.keys("down down");
    assert_eq!(s.selected(), event_ref("war"));
    let selected: Vec<_> = s
        .take_events()
        .into_iter()
        .filter_map(|e| match e {
            StoryEvent::Selected(item) => Some(item),
            _ => None,
        })
        .collect();
    assert_eq!(selected, [event_ref("letter"), event_ref("war")]);
    s.keys("up");
    assert_eq!(s.selected(), event_ref("letter"));
    s.keys("end");
    assert_eq!(s.selected(), event_ref("lost"), "the last row, past the section headers");
    s.keys("up");
    assert_eq!(s.selected(), event_ref("someday"), "headers are skipped");
    s.keys("home");
    assert_eq!(s.selected(), scene_ref("childhood"));
    s.keys("pagedown");
    assert_ne!(s.selected(), scene_ref("childhood"));
    s.keys("pageup");
    assert_eq!(s.selected(), scene_ref("childhood"));
    s.take_events();
    s.keys("down enter");
    assert!(matches!(s.take_events().last(), Some(StoryEvent::Open(BinderRef::Event(id))) if id.as_str() == "letter"));
}

#[gpui::test]
fn j_and_k_move_in_the_modal_keymaps(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Helix);
    s.keys("j j k");
    assert_eq!(s.selected(), event_ref("letter"));
    s.keys("g e");
    assert_eq!(s.selected(), event_ref("lost"));
    s.keys("g g");
    assert_eq!(s.selected(), scene_ref("childhood"));
}

#[gpui::test]
fn o_switches_the_order_and_l_the_lanes_keeping_the_selection(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Vim);
    s.keys("j j j"); // Opening
    assert_eq!(s.selected(), scene_ref("opening"));
    s.take_events();
    s.keys("o");
    s.view.read_with(s.cx, |view, _| assert_eq!(view.order(), Order::Reading));
    assert!(matches!(s.take_events()[..], [StoryEvent::StateChanged]), "the selection stays");
    assert_eq!(s.selected(), scene_ref("opening"));
    s.keys("j");
    assert_eq!(s.selected(), event_ref("meeting"), "the next row in reading order");

    // Both has no events: the meeting's scene is selected instead.
    s.keys("o");
    s.view.read_with(s.cx, |view, _| assert_eq!(view.order(), Order::Both));
    assert_eq!(s.selected(), scene_ref("opening"));
    s.keys("o");
    s.view.read_with(s.cx, |view, _| assert_eq!(view.order(), Order::Story));

    s.take_events();
    s.keys("l");
    s.view.read_with(s.cx, |view, _| assert_eq!(view.lanes(), Lanes::Pov));
    s.keys("l l");
    s.view.read_with(s.cx, |view, _| assert_eq!(view.lanes(), Lanes::None));
    assert_eq!(s.take_events().len(), 3, "each change is state to keep");
}

#[gpui::test]
fn in_both_left_and_right_choose_the_column_to_move_in(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard);
    s.view.update(s.cx, |view, cx| view.set_order(Order::Both, cx));
    s.cx.run_until_parked();
    // Row 0: Childhood | Opening. Childhood is selected, in story order.
    assert_eq!(s.selected(), scene_ref("childhood"));
    s.keys("down");
    assert_eq!(s.selected(), scene_ref("opening"), "story order: Opening after Childhood");
    s.keys("right down");
    assert_eq!(s.selected(), scene_ref("dinner"), "reading order: Dinner after Opening");
    s.keys("down");
    assert_eq!(s.selected(), scene_ref("childhood"));
    s.keys("down");
    assert_eq!(s.selected(), scene_ref("ending"));
    s.keys("left up");
    assert_eq!(s.selected(), scene_ref("dinner"), "story order again");
}

#[gpui::test]
fn the_modes_round_trip_through_view_state(cx: &mut TestAppContext) {
    let s = setup(cx, Preset::Standard);
    let state = s.view.update(s.cx, |view, cx| {
        view.set_order(Order::Both, cx);
        view.set_lanes(Lanes::Thread, cx);
        view.view_state()
    });
    assert_eq!(state.get("order").and_then(|v| v.as_str()), Some("both"));
    assert_eq!(state.get("lanes").and_then(|v| v.as_str()), Some("thread"));
    let (_dir, project) = project();
    let restored = s.cx.update(|window, cx| {
        cx.new(|cx| {
            let mut view = TimelineView::new(&project, window, cx);
            view.restore_view_state(&state, cx);
            view
        })
    });
    restored.read_with(s.cx, |view, _| {
        assert_eq!((view.order(), view.lanes()), (Order::Both, Lanes::Thread));
    });
}

#[gpui::test]
fn unknown_view_state_is_ignored(cx: &mut TestAppContext) {
    let s = setup(cx, Preset::Standard);
    let mut state = toml::Table::new();
    state.insert("order".into(), "sideways".into());
    state.insert("lanes".into(), 3.into());
    s.view.update(s.cx, |view, cx| view.restore_view_state(&state, cx));
    s.view.read_with(s.cx, |view, _| {
        assert_eq!((view.order(), view.lanes()), (Order::Story, Lanes::None));
    });
}

#[gpui::test]
fn following_a_project_change_keeps_the_selection(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard);
    s.keys("down down down"); // Opening
    assert_eq!(s.selected(), scene_ref("opening"));
    s.take_events();

    // A new event before everything: rows move, the selection stays.
    write(&s.root, "timeline/events/dawn.toml", "id = \"dawn\"\ntitle = \"Dawn\"\ntime = { at = \"1800\" }\n");
    let project = Project::open(&s.root).unwrap();
    s.view.update(s.cx, |view, cx| view.project_changed(&project, cx));
    assert_eq!(s.selected(), scene_ref("opening"));
    assert!(s.take_events().is_empty(), "nothing to tell the inspector");
    let first = s.view.read_with(s.cx, |view, _| view.data.entries[0].title.clone());
    assert_eq!(first, "Dawn");

    // The selected scene's time goes: it moves to Undated, still selected.
    write(&s.root, "manuscript/scenes/opening.md", &scene("opening", "Opening", "pov: alice\n"));
    let project = Project::open(&s.root).unwrap();
    s.view.update(s.cx, |view, cx| view.project_changed(&project, cx));
    assert_eq!(s.selected(), scene_ref("opening"));

    // The selected event is deleted: what's at its place is selected.
    s.keys("end");
    assert_eq!(s.selected(), event_ref("lost"));
    s.take_events();
    fs::remove_file(s.root.join("timeline/events/lost.toml")).unwrap();
    let project = Project::open(&s.root).unwrap();
    s.view.update(s.cx, |view, cx| view.project_changed(&project, cx));
    assert_eq!(s.selected(), event_ref("someday"));
    assert!(matches!(&s.take_events()[..], [StoryEvent::Selected(item)] if *item == event_ref("someday")));
}

#[gpui::test]
fn a_click_selects_and_a_double_click_opens(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard);
    s.redraw();
    let row = s.cx.debug_bounds("timeline-row-2").expect("row 2 drawn");
    assert!((f32::from(row.size.height) - ROW_H).abs() < 0.5);
    s.cx.simulate_click(row.center(), Modifiers::none());
    s.cx.run_until_parked();
    assert_eq!(s.selected(), event_ref("war"));
    assert!(!s.take_events().iter().any(|e| matches!(e, StoryEvent::Open(_))));

    let row = s.cx.debug_bounds("timeline-row-3").expect("row 3 drawn");
    s.cx.simulate_event(gpui::MouseDownEvent {
        position: row.center(),
        button: gpui::MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: 2,
        first_mouse: false,
    });
    s.cx.simulate_event(gpui::MouseUpEvent {
        position: row.center(),
        button: gpui::MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: 2,
    });
    s.cx.run_until_parked();
    assert_eq!(s.selected(), scene_ref("opening"));
    assert!(
        s.take_events().iter().any(|e| matches!(e, StoryEvent::Open(BinderRef::Scene(id)) if id.as_str() == "opening"))
    );
}

#[gpui::test]
fn every_mode_draws(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard);
    for order in Order::ALL {
        for lanes in Lanes::ALL {
            s.view.update(s.cx, |view, cx| {
                view.set_order(order, cx);
                view.set_lanes(lanes, cx);
            });
            s.redraw();
            let first = if order == Order::Both { "timeline-cell-0-0" } else { "timeline-row-0" };
            assert!(s.cx.debug_bounds(first).is_some(), "{order:?} {lanes:?} draws its rows");
        }
    }
}
