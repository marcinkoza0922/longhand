//! An event's sheet: the time typed as text and resolved, also as the
//! project changes; the title and summary; and its lists of references.

use gpui::TestAppContext;
use longhand_core::story::Event;
use longhand_core::story::time::TimeSpec;

use super::super::{Form, ListField, Target};
use super::{open, slug};
use crate::binder::BinderRef;

#[gpui::test]
fn the_time_is_typed_as_text_and_resolved(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-letter")));
    // As stored, and resolved through the event it follows.
    let text = f.sheet.read_with(f.cx, |s, cx| match &s.form {
        Form::Event(form) => form.time.read(cx).value().to_string(),
        _ => panic!(),
    });
    assert_eq!(text, "after the-wedding + 2d");
    assert_eq!(f.time_status(), Ok("3 September 1181".into()));

    f.type_time("1182-03-14T18:00");
    assert_eq!(f.event().time, Some(TimeSpec::at("1182-03-14T18:00")));
    assert_eq!(f.time_status(), Ok("14 March 1182, 18:00".into()));
    assert!(f.changes() > 0);

    // A range, in another calendar, with a label.
    f.type_time("2 to 3 in calder \"early days\"");
    let time = f.event().time.unwrap();
    assert_eq!((time.from.unwrap().0, time.to.unwrap().0), ("2".into(), "3".into()));
    assert_eq!(time.label.as_deref(), Some("early days"));
    assert_eq!(f.time_status(), Ok("2 – 3 (2 – 3 AC)".into()));

    // What parses but doesn't resolve is applied, and says why.
    f.type_time("1182-13");
    assert_eq!(f.event().time, Some(TimeSpec::at("1182-13")));
    assert!(f.time_status().unwrap_err().contains("no month 13"), "{:?}", f.time_status());

    // What doesn't parse isn't applied, and says why.
    f.changes();
    f.cx.simulate_input("x");
    f.cx.run_until_parked();
    assert!(f.time_status().unwrap_err().contains("isn't a date"));
    assert_eq!(f.event().time, Some(TimeSpec::at("1182-13")));
    assert_eq!(f.changes(), 0);
    f.type_time("after the-letter");
    assert!(f.time_status().unwrap_err().contains("relative to itself"));
    f.type_time("after nowhere");
    assert!(f.time_status().unwrap_err().contains("There's no event nowhere"));
    f.type_time("1182 in nowhere");
    assert!(f.time_status().unwrap_err().contains("no calendar nowhere"));

    // A bare id that only a scene has is the scene.
    f.type_time("before untitled-scene - 1d");
    let before = f.event().time.unwrap().before.unwrap();
    assert_eq!((before.event, before.scene), (None, Some(slug("untitled-scene"))));
    assert!(f.time_status().unwrap_err().contains("scene untitled-scene has no time"));

    // Clearing it makes the event undated.
    f.type_time("");
    assert_eq!(f.event().time, None);
    assert_eq!(f.time_status(), Ok("undated".into()));
}

#[gpui::test]
fn title_and_summary(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("tobin-leaves")));
    f.sheet.update_in(f.cx, |s, window, cx| s.focus_title(window, cx));
    f.retype("");
    assert_eq!(f.event().title, "Tobin leaves", "an empty title keeps the last one");
    assert_eq!(f.changes(), 0);
    f.cx.simulate_input("Tobin sails");
    f.cx.run_until_parked();
    assert_eq!(f.event().title, "Tobin sails");
    assert!(f.changes() > 0);

    // Tab goes on to the time, the button that chooses one, then the summary.
    f.cx.simulate_keystrokes("tab tab tab");
    f.cx.simulate_input("He goes south. ");
    f.cx.run_until_parked();
    assert_eq!(f.event().summary, "He goes south.");
    assert_eq!(f.event().time, None);
}

#[gpui::test]
fn references_are_picked_removed_and_opened(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-letter")));
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Participants, window, cx));
    f.pick("tobin");
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Participants, window, cx));
    f.pick("mara");
    assert_eq!(f.event().participants, [slug("tobin"), slug("mara-voss")]);
    assert_eq!(f.changes(), 2);

    // Already there: not offered again (so "tobin" finds nothing to pick).
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Participants, window, cx));
    f.pick("tobin");
    f.cx.simulate_keystrokes("escape");
    f.cx.run_until_parked();
    assert_eq!(f.event().participants.len(), 2);

    f.sheet.update(f.cx, |s, cx| s.remove_id(ListField::Participants, &slug("tobin"), cx));
    assert_eq!(f.event().participants, [slug("mara-voss")]);

    // One location; None clears it.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Location, window, cx));
    f.pick("dockside");
    assert_eq!(f.event().location, Some(slug("dockside")));
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Location, window, cx));
    f.pick("none");
    assert_eq!(f.event().location, None);

    // Scenes, threads, events; an event can't lead to itself.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::DepictedIn, window, cx));
    f.pick("untitled");
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::LeadsTo, window, cx));
    f.pick("the letter");
    f.cx.simulate_keystrokes("escape");
    f.cx.run_until_parked();
    assert!(f.event().leads_to.is_empty());
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::LeadsTo, window, cx));
    f.pick("tobin leaves");
    let event = f.event();
    assert_eq!(event.depicted_in, [slug("untitled-scene")]);
    assert_eq!(event.leads_to, [slug("tobin-leaves")]);

    // Names come from the project; what's missing says so.
    let label = f.sheet.read_with(f.cx, |s, _| s.lookup.label(Target::Event, "gone"));
    assert_eq!(label, ("gone (missing)".into(), false));
    f.log.borrow_mut().clear();
    f.sheet.update(f.cx, |s, cx| s.open(Target::Scene, &slug("untitled-scene"), cx));
    assert_eq!(*f.log.borrow(), ["open scene:untitled-scene"]);
}

#[gpui::test]
fn the_resolved_time_follows_the_project(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-letter")));
    assert_eq!(f.time_status(), Ok("3 September 1181".into()));
    let mut wedding = f.project.record::<Event>(&slug("the-wedding")).unwrap().clone();
    wedding.time = Some(TimeSpec::at("1185"));
    f.project.save_record(wedding).unwrap();
    let project = &f.project;
    f.sheet.update(f.cx, |s, cx| s.project_changed(project, cx));
    assert_eq!(f.time_status(), Ok("3 January 1185 – 2 January 1186".into()));
}
