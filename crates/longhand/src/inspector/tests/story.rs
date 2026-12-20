//! Story records in the inspector: an event's time field, threads, a
//! record's details and staleness, marking an entity up to date, and the
//! records a scene lists.

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::Slug;
use longhand_core::entity::Provenance;

use super::super::{EntityInfo, Inspector, InspectorEvent, Link, RecordInfo, StaleScene, Subject, TimeShown};
use super::{click, last_event, last_meta, redraw, scene, setup, show, slug};
use crate::binder::BinderRef;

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

/// Focus the time field, type `text` and try to commit it.
fn type_time(inspector: &Entity<Inspector>, text: &str, cx: &mut VisualTestContext) {
    let time = inspector.read_with(cx, |i, _| i.time.clone());
    cx.update(|window, cx| time.update(cx, |t, cx| t.focus(window, cx)));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a backspace");
    if !text.is_empty() {
        cx.simulate_input(text);
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

#[gpui::test]
fn the_time_field_reads_text_and_says_whats_wrong(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Scene(scene("dockside", "Dockside")));
    click(cx, "inspector-more");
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
    assert_eq!(events.borrow().len(), count, "clearing and replacing a time is a single edit");
    inspector.read_with(cx, |i, _| {
        assert!(i.time_error.as_ref().is_some_and(|e| e.contains("isn't a time")), "{:?}", i.time_error);
        assert_eq!(i.scene_meta().unwrap().time, last_meta(&events).time, "the previous time is intact");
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
    other.meta.time = Some(crate::story::time_text::parse("1157-05 to 1157-07 \"the summer\"", &Default::default(), |_| false).unwrap());
    show(&inspector, Subject::Scene(other), cx);
    inspector.read_with(cx, |i, cx| assert_eq!(i.time.read(cx).value().as_ref(), "1157-05 to 1157-07 \"the summer\""));
}

#[gpui::test]
fn threads_are_added_and_removed(cx: &mut TestAppContext) {
    let (_inspector, cx, events) = setup(cx, Subject::Scene(scene("dockside", "Dockside")));
    click(cx, "inspector-more");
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
        provenance: Provenance::Human,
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
    click(cx, "inspector-tab-story");
    click(cx, "depicts-arrives");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Event(slug("arrives"))));
    click(cx, "based-on-fact:owes");
    assert_eq!(last_event(&events), InspectorEvent::Open(BinderRef::Fact(slug("owes"))));
}
