//! The timeline view: selecting and opening with the keys and the mouse,
//! switching order and lanes, the view's state, following project changes,
//! and drawing every mode.

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::AppContext as _;
use longhand_core::Project;

use super::super::model::{Lanes, Order};
use super::super::{ROW_H, TimelineView};
use super::{project, scene, slug, write};
use crate::binder::BinderRef;
use crate::config::{Config, Preset};
use crate::story::StoryEvent;

type Events = Rc<RefCell<Vec<StoryEvent>>>;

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
    Some(BinderRef::Document(slug(id)))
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
fn an_order_change_marks_the_retained_scene_until_the_writer_changes_sides(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard);
    s.redraw();
    assert!(s.cx.debug_bounds("arrival-highlight").is_none());
    s.keys("o o");
    s.redraw();
    assert_eq!(s.selected(), scene_ref("childhood"));
    let cue = s.cx.debug_bounds("arrival-highlight").unwrap();
    assert!(s.cx.debug_bounds("timeline-cell-0-0").unwrap().contains(&cue.center()));
    s.keys("right");
    s.redraw();
    assert_eq!(s.selected(), scene_ref("childhood"));
    assert!(s.cx.debug_bounds("arrival-highlight").is_none());
}

#[gpui::test]
fn both_keeps_the_previous_lanes_for_pointer_and_keyboard(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard);
    s.keys("l o o");
    s.take_events();
    let thread = s.cx.debug_bounds("timeline-lanes-thread").unwrap();
    s.cx.simulate_click(thread.center(), Modifiers::none());
    s.cx.run_until_parked();
    s.keys("l");
    assert!(s.take_events().is_empty());
    s.keys("o");
    s.view.read_with(s.cx, |view, _| assert_eq!((view.order(), view.lanes()), (Order::Story, Lanes::Pov)));
}

#[gpui::test]
fn the_modes_round_trip_through_view_state(cx: &mut TestAppContext) {
    let s = setup(cx, Preset::Standard);
    let state = s.view.update(s.cx, |view, cx| {
        view.set_lanes(Lanes::Thread, cx);
        view.set_order(Order::Both, cx);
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
    write(&s.root, "codex/events/dawn.md", "---\nid: dawn\ntype: event\nname: Dawn\ntime: { at: \"1800\" }\n---\n");
    let project = Project::open(&s.root).unwrap();
    s.view.update(s.cx, |view, cx| view.project_changed(&project, cx));
    assert_eq!(s.selected(), scene_ref("opening"));
    assert!(s.take_events().is_empty(), "nothing to tell the inspector");
    let first = s.view.read_with(s.cx, |view, _| view.data.entries[0].title.clone());
    assert_eq!(first, "Dawn");

    // The selected scene's time goes: it moves to Undated, still selected.
    write(&s.root, "manuscript/scenes/opening.html", &scene("opening", "Opening", "pov: alice\n"));
    let project = Project::open(&s.root).unwrap();
    s.view.update(s.cx, |view, cx| view.project_changed(&project, cx));
    assert_eq!(s.selected(), scene_ref("opening"));

    // The selected event is deleted: what's at its place is selected.
    s.keys("end");
    assert_eq!(s.selected(), event_ref("lost"));
    s.take_events();
    fs::remove_file(s.root.join("codex/events/lost.md")).unwrap();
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
        s.take_events().iter().any(|e| matches!(e, StoryEvent::Open(BinderRef::Document(id)) if id.as_str() == "opening"))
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
