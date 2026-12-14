//! Tests for the inspector.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{Entity, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::component::Root;
use gpui_kit::{AppContext as _, Focusable as _};
use longhand_core::Slug;
use longhand_core::scene::{SceneMeta, SceneStatus};

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use longhand_core::entity::Provenance;

use super::{
    EntityInfo, Inspector, InspectorEvent, Link, RecordInfo, SceneInfo, StaleScene, Subject, TimeShown, parse_goal,
    thousands,
};
use crate::bible::{Cards, EntityCard};
use crate::binder::BinderRef;

type Events = Rc<RefCell<Vec<InspectorEvent>>>;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn cards() -> Cards {
    let card = |id: &str, name: &str, ty: &str, ty_name: &str| EntityCard {
        id: slug(id),
        name: name.into(),
        type_id: slug(ty),
        type_name: ty_name.into(),
        aliases: Vec::new(),
        summary: String::new(),
    };
    let all = [
        card("mara-voss", "Mara Voss", "character", "Character"),
        card("tom-hale", "Tom Hale", "character", "Character"),
        card("hale-and-sons", "Hale & Sons", "organization", "Organization"),
        card("brass-key", "The Brass Key", "item", "Item"),
    ];
    Rc::new(all.into_iter().map(|c| (c.id.clone(), c)).collect::<BTreeMap<_, _>>())
}

fn scene(id: &str, title: &str) -> SceneInfo {
    let mut meta = SceneMeta::new(slug(id), title);
    meta.pov = Some(slug("mara-voss"));
    meta.threads = vec![slug("the-inheritance")];
    meta.extra.insert("mood".into(), serde_json::json!("grim"));
    SceneInfo {
        meta,
        chapter: Some("Arrival".into()),
        words: 1200,
        mentions: vec![(slug("mara-voss"), 3), (slug("brass-key"), 1)],
        ambiguous: vec![("Hale".into(), vec![slug("tom-hale"), slug("hale-and-sons")], 2)],
        time: TimeShown::Undated,
        threads: vec![(slug("the-inheritance"), "The Inheritance".into()), (slug("smuggling"), "Smuggling".into())],
        event_threads: Vec::new(),
        depicted: Vec::new(),
        based_on: Vec::new(),
        scenes: Rc::new([slug(id), slug("night-market")].into_iter().collect()),
    }
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
}

/// An inspector in a window with GPUI Kit's root, as in the app, so Tab
/// moves focus.
fn setup(cx: &mut TestAppContext, subject: Subject) -> (Entity<Inspector>, &mut VisualTestContext, Events) {
    init(cx);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let inspector = cx.new(|cx| Inspector::new(cards(), window, cx));
        Root::new(inspector, window, cx)
    });
    let inspector = root.read_with(cx, |root, _| root.view().clone().downcast::<Inspector>().ok().unwrap());
    // Focus events (an input's blur) only happen in the active window.
    cx.update(|window, _| window.activate_window());
    let events = Events::default();
    let sink = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(&inspector, move |_, event: &InspectorEvent, _| sink.borrow_mut().push(event.clone())).detach();
    });
    show(&inspector, subject, cx);
    (inspector, cx, events)
}

fn show(inspector: &Entity<Inspector>, subject: Subject, cx: &mut VisualTestContext) {
    cx.update(|window, cx| inspector.update(cx, |i, cx| i.set_subject(subject, cards(), window, cx)));
    cx.run_until_parked();
}

fn focus_inspector(inspector: &Entity<Inspector>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| inspector.update(cx, |i, cx| i.focus(window, cx)));
    cx.run_until_parked();
}

/// The metadata of the last change event.
fn last_meta(events: &Events) -> SceneMeta {
    events
        .borrow()
        .iter()
        .rev()
        .find_map(|e| match e {
            InspectorEvent::SceneMetaChanged(meta) => Some(meta.clone()),
            _ => None,
        })
        .expect("no SceneMetaChanged event")
}

fn last_event(events: &Events) -> InspectorEvent {
    events.borrow().last().cloned().expect("no event")
}

fn texts(inspector: &Entity<Inspector>, cx: &mut VisualTestContext) -> (String, String, String) {
    inspector.read_with(cx, |i, cx| {
        (
            i.title.read(cx).value().to_string(),
            i.synopsis.read(cx).value().to_string(),
            i.goal.read(cx).value().to_string(),
        )
    })
}

/// A key press and release, as a keyboard does; a row activates on release.
fn press(cx: &mut VisualTestContext, key: &str) {
    let os = cx.update(|_, cx| cx.platform_info().os);
    let keystroke = Keystroke::parse_with_os(key, os).unwrap();
    cx.simulate_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false });
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.run_until_parked();
}

/// Draw a frame; focus listeners (an input's blur) run then.
fn redraw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    redraw(cx);
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} not drawn"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn editing_fields_emits_the_whole_meta(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Scene(scene("dockside", "Dockside")));
    assert!(events.borrow().is_empty(), "showing a scene changes nothing");
    assert_eq!(texts(&inspector, cx).0, "Dockside");

    // Title.
    focus_inspector(&inspector, cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Dockside at dusk");
    let meta = last_meta(&events);
    assert_eq!(meta.title, "Dockside at dusk");
    assert_eq!(meta.extra["mood"], serde_json::json!("grim"), "unknown fields survive");
    assert_eq!(meta.pov, Some(slug("mara-voss")));
    assert_eq!(meta.threads, vec![slug("the-inheritance")]);

    // An empty title isn't applied.
    let before = events.borrow().len();
    cx.simulate_keystrokes("ctrl-a backspace");
    assert_eq!(events.borrow().len(), before);
    inspector.read_with(cx, |i, _| {
        assert!(i.title_empty);
        assert_eq!(i.scene_meta().unwrap().title, "Dockside at dusk");
    });
    cx.simulate_input("Dusk");
    assert_eq!(last_meta(&events).title, "Dusk");
    inspector.read_with(cx, |i, _| assert!(!i.title_empty));

    // Leaving the field empty puts the kept title back.
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.simulate_keystrokes("tab");
    redraw(cx);
    assert_eq!(texts(&inspector, cx).0, "Dusk");
    inspector.read_with(cx, |i, _| assert!(!i.title_empty));
    focus_inspector(&inspector, cx);

    // Status, from the keyboard: Tab to the select, open it, pick the next.
    cx.simulate_keystrokes("tab");
    let status = inspector.read_with(cx, |i, _| i.status.clone());
    cx.update(|window, cx| assert!(status.read(cx).focus_handle(cx).is_focused(window), "tab reaches the status"));
    press(cx, "enter");
    cx.simulate_keystrokes("down enter");
    let meta = last_meta(&events);
    assert_eq!(meta.status, SceneStatus::Revised);
    assert_eq!(meta.title, "Dusk", "earlier edits are kept");
    assert_eq!(meta.extra["mood"], serde_json::json!("grim"));

    // Synopsis.
    let synopsis = inspector.read_with(cx, |i, _| i.synopsis.clone());
    cx.update(|window, cx| synopsis.update(cx, |s, cx| s.focus(window, cx)));
    cx.run_until_parked();
    cx.simulate_input("Mara arrives.");
    let meta = last_meta(&events);
    assert_eq!(meta.synopsis, "Mara arrives.");
    assert_eq!(meta.status, SceneStatus::Revised);

    // Tab leaves the synopsis rather than typing a tab.
    cx.simulate_keystrokes("tab");
    assert_eq!(texts(&inspector, cx).1, "Mara arrives.");
    let goal = inspector.read_with(cx, |i, _| i.goal.clone());
    cx.update(|window, cx| assert!(goal.read(cx).focus_handle(cx).is_focused(window), "tab moves on to the goal"));

    // Goal: a number, with a separator.
    cx.simulate_input("2,500");
    assert_eq!(last_meta(&events).goal_words, Some(2500));

    // Not a number: shown, not applied.
    let before = events.borrow().len();
    cx.simulate_input("x");
    assert_eq!(events.borrow().len(), before);
    inspector.read_with(cx, |i, _| {
        assert!(i.goal_error.is_some());
        assert_eq!(i.scene_meta().unwrap().goal_words, Some(2500));
    });

    // Empty: no goal.
    cx.simulate_keystrokes("ctrl-a backspace");
    let meta = last_meta(&events);
    assert_eq!(meta.goal_words, None);
    assert_eq!(meta.synopsis, "Mara arrives.");
    assert_eq!(meta.extra["mood"], serde_json::json!("grim"));
    inspector.read_with(cx, |i, _| assert!(i.goal_error.is_none()));
}

#[gpui::test]
fn same_scene_keeps_what_the_writer_is_typing(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Scene(scene("dockside", "Dockside")));
    focus_inspector(&inspector, cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Harbour");
    assert_eq!(last_meta(&events).title, "Harbour");
    let count = events.borrow().len();

    // A save from before the edit arrives while the title has focus; the
    // synopsis changed elsewhere and isn't being edited.
    let mut stale = scene("dockside", "Dockside");
    stale.meta.synopsis = "Changed elsewhere.".into();
    stale.meta.goal_words = Some(900);
    show(&inspector, Subject::Scene(stale), cx);
    let (title, synopsis, goal) = texts(&inspector, cx);
    assert_eq!(title, "Harbour", "the focused field keeps its text");
    assert_eq!(synopsis, "Changed elsewhere.");
    assert_eq!(goal, "900");
    assert_eq!(events.borrow().len(), count, "set_subject never reports a change");

    // An unfocused field whose text means the same is left alone.
    cx.update(|window, cx| inspector.update(cx, |i, cx| i.goal.update(cx, |g, cx| g.set_value("9,00", window, cx))));
    let mut same = scene("dockside", "Harbour");
    same.meta.synopsis = "Changed elsewhere.".into();
    same.meta.goal_words = Some(900);
    show(&inspector, Subject::Scene(same), cx);
    assert_eq!(texts(&inspector, cx).2, "9,00");

    // Another scene replaces everything, even the focused field.
    let mut other = scene("night-market", "Night market");
    other.meta.status = SceneStatus::Idea;
    show(&inspector, Subject::Scene(other), cx);
    let (title, synopsis, goal) = texts(&inspector, cx);
    assert_eq!((title.as_str(), synopsis.as_str(), goal.as_str()), ("Night market", "", ""));
    inspector.read_with(cx, |i, cx| assert_eq!(i.status.read(cx).selected_value(), Some(&SceneStatus::Idea)));
    assert_eq!(events.borrow().len(), count);

    // Typing now edits the new scene.
    cx.simulate_input("!");
    let meta = last_meta(&events);
    assert_eq!(meta.id, slug("night-market"));
    assert_eq!(meta.status, SceneStatus::Idea);
}

#[gpui::test]
fn mention_rows_open_entities(cx: &mut TestAppContext) {
    let (_inspector, cx, events) = setup(cx, Subject::Scene(scene("dockside", "Dockside")));

    click(cx, "mention-mara-voss");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Entity(slug("mara-voss"))));

    click(cx, "mention-brass-key");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Entity(slug("brass-key"))));

    // An ambiguous name's candidates.
    click(cx, "ambiguous-Hale-hale-and-sons");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Entity(slug("hale-and-sons"))));

    // The focused row opens with Enter and with Space.
    events.borrow_mut().clear();
    press(cx, "enter");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Entity(slug("hale-and-sons"))));
    press(cx, "shift-tab");
    press(cx, "space");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Entity(slug("tom-hale"))));
}

#[gpui::test]
fn entity_rows_are_reachable_from_the_keyboard(cx: &mut TestAppContext) {
    let info = EntityInfo {
        id: slug("mara-voss"),
        mentioned_in: vec![(slug("dockside"), "Dockside".into(), 3), (slug("night-market"), "Night market".into(), 1)],
        referenced_by: vec![(BinderRef::Entity(slug("brass-key")), "owner of The Brass Key".into(), String::new())],
        stale: Vec::new(),
    };
    let (inspector, cx, events) = setup(cx, Subject::Entity(info));

    // `focus` lands on the first section's header; Tab goes to its rows.
    focus_inspector(&inspector, cx);
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Scene(slug("night-market"))));

    click(cx, "reference-0");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Entity(slug("brass-key"))));

    // A header collapses its section from the keyboard.
    focus_inspector(&inspector, cx);
    press(cx, "space");
    redraw(cx);
    assert!(cx.debug_bounds("scene-dockside").is_none(), "collapsed");
    assert!(cx.debug_bounds("reference-0").is_some());
}

#[test]
fn goals_parse_as_whole_numbers() {
    assert_eq!(parse_goal(""), Ok(None));
    assert_eq!(parse_goal("  "), Ok(None));
    assert_eq!(parse_goal("2500"), Ok(Some(2500)));
    assert_eq!(parse_goal("2,500"), Ok(Some(2500)));
    assert!(parse_goal("0").is_err());
    assert!(parse_goal("-5").is_err());
    assert!(parse_goal("12.5").is_err());
    assert!(parse_goal("lots").is_err());
    assert_eq!(thousands(0), "0");
    assert_eq!(thousands(999), "999");
    assert_eq!(thousands(1234567), "1,234,567");
}

fn record() -> RecordInfo {
    RecordInfo {
        target: BinderRef::Event(slug("arrives")),
        kind: "Event",
        title: "Mara arrives".into(),
        provenance: Provenance::Agent,
        details: vec![
            ("When", vec![Link::text("14 Thaw 1182 AC")]),
            (
                "Participants",
                vec![Link::to(BinderRef::Entity(slug("mara-voss")), "Mara Voss"), Link::text("ghost (missing)")],
            ),
        ],
        summary: "The Kestrel comes in.".into(),
        stale: vec![
            StaleScene { id: slug("dockside"), title: "Dockside".into(), missing: false },
            StaleScene { id: slug("gone"), title: "gone".into(), missing: true },
        ],
        referenced_by: vec![(
            BinderRef::Thread(slug("the-inheritance")),
            "The Inheritance".into(),
            "thread · events".into(),
        )],
    }
}

/// Focus the time field and put `text` in it, as typed.
fn type_time(inspector: &Entity<Inspector>, text: &str, cx: &mut VisualTestContext) {
    let time = inspector.read_with(cx, |i, _| i.time.clone());
    cx.update(|window, cx| time.update(cx, |t, cx| t.focus(window, cx)));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a backspace");
    if !text.is_empty() {
        cx.simulate_input(text);
    }
    cx.run_until_parked();
}

#[gpui::test]
fn the_time_field_reads_text_and_says_whats_wrong(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Scene(scene("dockside", "Dockside")));
    type_time(&inspector, "1182-01-14T18:00", cx);
    let time = last_meta(&events).time.unwrap();
    assert_eq!(time.at.unwrap().as_str(), "1182-01-14T18:00");
    assert_eq!(last_meta(&events).extra["mood"], serde_json::json!("grim"), "the rest is kept");

    // A bare id is a scene's if a scene has it, else an event's.
    type_time(&inspector, "after night-market + 2h", cx);
    let after = last_meta(&events).time.unwrap().after.unwrap();
    assert_eq!((after.scene.as_ref().map(|s| s.as_str()), after.offset.as_deref()), (Some("night-market"), Some("2h")));
    type_time(&inspector, "before the-wedding in calder \"that week\"", cx);
    let time = last_meta(&events).time.unwrap();
    assert_eq!(time.before.unwrap().event.unwrap().as_str(), "the-wedding");
    assert_eq!((time.calendar.unwrap().as_str(), time.label.as_deref()), ("calder", Some("that week")));

    // Not a time: shown, not applied.
    let count = events.borrow().len();
    type_time(&inspector, "next tuesday", cx);
    assert!(events.borrow().len() <= count + 1, "at most the empty field on the way");
    inspector.read_with(cx, |i, _| {
        assert!(i.time_error.as_ref().is_some_and(|e| e.contains("isn't a time")), "{:?}", i.time_error);
        assert!(i.scene_meta().unwrap().time.is_none(), "emptied on the way, then not applied");
    });

    // Empty: undated, no error.
    type_time(&inspector, "", cx);
    assert_eq!(last_meta(&events).time, None);
    inspector.read_with(cx, |i, _| assert!(i.time_error.is_none()));

    // The same scene again from the project: the field keeps what's typed
    // while it means the same; another scene replaces it.
    type_time(&inspector, "1182", cx);
    let mut saved = scene("dockside", "Dockside");
    saved.meta.time = Some(longhand_core::story::TimeSpec::at("1182"));
    saved.time = TimeShown::Own("1182 AC".into());
    show(&inspector, Subject::Scene(saved), cx);
    inspector.read_with(cx, |i, cx| assert_eq!(i.time.read(cx).value().as_ref(), "1182"));
    redraw(cx);
    assert!(cx.debug_bounds("scene-time-shown").is_some(), "the resolved date is shown");
    let mut other = scene("night-market", "Night market");
    other.meta.time = Some(crate::story::time_text::parse("1157-05 to 1157-07 \"the summer\"", |_| false).unwrap());
    show(&inspector, Subject::Scene(other), cx);
    inspector.read_with(cx, |i, cx| assert_eq!(i.time.read(cx).value().as_ref(), "1157-05 to 1157-07 \"the summer\""));
}

#[gpui::test]
fn threads_are_added_and_removed(cx: &mut TestAppContext) {
    let (_inspector, cx, events) = setup(cx, Subject::Scene(scene("dockside", "Dockside")));
    click(cx, "scene-thread-remove-0");
    assert_eq!(last_meta(&events).threads, Vec::<Slug>::new());

    click(cx, "scene-thread-add");
    cx.simulate_input("Smug");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(last_meta(&events).threads, vec![slug("smuggling")]);

    // A chip opens its thread.
    click(cx, "scene-thread-smuggling");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Thread(slug("smuggling"))));
}

#[gpui::test]
fn a_record_shows_its_details_staleness_and_references(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Record(record()));
    redraw(cx);
    for selector in ["section-stale", "section-details", "section-referenced-by", "stale-dockside"] {
        assert!(cx.debug_bounds(selector).is_some(), "{selector} drawn");
    }
    assert!(cx.debug_bounds("stale-gone").is_none(), "a deleted scene isn't a link");
    click(cx, "detail-1-0");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Entity(slug("mara-voss"))));
    click(cx, "stale-dockside");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Scene(slug("dockside"))));
    click(cx, "reference-0");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Thread(slug("the-inheritance"))));
    click(cx, "inspector-mark-up-to-date");
    assert_eq!(last_event(&events), InspectorEvent::MarkUpToDate(BinderRef::Event(slug("arrives"))));

    // Not stale: no section.
    let fresh = RecordInfo { stale: Vec::new(), ..record() };
    show(&inspector, Subject::Record(fresh), cx);
    redraw(cx);
    assert!(cx.debug_bounds("section-stale").is_none());
}

#[gpui::test]
fn a_stale_entity_can_be_marked_up_to_date(cx: &mut TestAppContext) {
    let info = EntityInfo {
        id: slug("mara-voss"),
        mentioned_in: Vec::new(),
        referenced_by: vec![(BinderRef::Event(slug("arrives")), "Mara arrives".into(), "event · participants".into())],
        stale: vec![StaleScene { id: slug("dockside"), title: "Dockside".into(), missing: false }],
    };
    let (_inspector, cx, events) = setup(cx, Subject::Entity(info));
    click(cx, "inspector-mark-up-to-date");
    assert_eq!(last_event(&events), InspectorEvent::MarkUpToDate(BinderRef::Entity(slug("mara-voss"))));
    click(cx, "reference-0");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Event(slug("arrives"))));
}

#[gpui::test]
fn a_scene_lists_its_events_and_the_records_based_on_it(cx: &mut TestAppContext) {
    let mut info = scene("dockside", "Dockside");
    info.depicted = vec![(slug("arrives"), "Mara arrives".into())];
    info.based_on = vec![
        (BinderRef::Fact(slug("owes")), "Tobin owes".into(), "Fact".into(), true),
        (BinderRef::Entity(slug("mara-voss")), "Mara Voss".into(), "Character".into(), false),
    ];
    let (_inspector, cx, events) = setup(cx, Subject::Scene(info));
    click(cx, "depicts-arrives");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Event(slug("arrives"))));
    click(cx, "based-on-fact:owes");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Fact(slug("owes"))));
}
