//! What every sheet does: opening without changing the record, the
//! header's staleness and Mark up to date, and the keys that move in and
//! out of fields.

use gpui::{Focusable as _, TestAppContext};
use longhand_core::entity::Provenance;
use longhand_core::story::time::DateText;
use longhand_core::story::{Event, RecordRef};

use super::super::{FocusForm, Form, LeaveField};
use super::{Fixture, open, slug};
use crate::binder::BinderRef;
use crate::story::AnyRecord;

#[gpui::test]
fn opening_changes_nothing_and_keeps_unknown_keys(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-wedding")));
    let loaded = f.project.record::<Event>(&slug("the-wedding")).unwrap().clone();
    assert_eq!(f.record(), AnyRecord::Event(loaded.clone()));
    assert_eq!(loaded.extra.get("weather").and_then(|v| v.as_str()), Some("rain"));

    // An edit elsewhere keeps the event's and the time's unknown keys.
    f.type_time("1181-09-02");
    let event = f.event();
    assert_eq!(event.extra.get("weather").and_then(|v| v.as_str()), Some("rain"));
    assert_eq!(event.time.as_ref().unwrap().extra.get("mood"), Some(&serde_json::json!("grim")));
    assert_eq!(event.time.unwrap().at, Some(DateText("1181-09-02".into())));
}

#[gpui::test]
fn the_header_shows_staleness_and_marks_up_to_date(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-wedding")));
    let stale = f.sheet.read_with(f.cx, |s, _| s.lookup.stale.clone());
    assert_eq!(stale.len(), 1);
    assert_eq!((stale[0].0.as_str(), stale[0].1.as_str()), ("untitled-scene", "Untitled scene"));
    f.sheet.update(f.cx, |s, cx| s.mark_up_to_date(cx));
    assert_eq!(*f.log.borrow(), ["up to date the-wedding"]);

    // Once the project has done it (and the agent's record is reviewed),
    // the sheet follows.
    f.project.mark_up_to_date(&RecordRef::Event(slug("the-wedding"))).unwrap();
    f.project.set_record_provenance::<Event>(&slug("the-wedding"), Provenance::Confirmed).unwrap();
    let project = &f.project;
    f.sheet.update(f.cx, |s, cx| s.project_changed(project, cx));
    assert!(f.sheet.read_with(f.cx, |s, _| s.lookup.stale.is_empty()));
    let event = f.event();
    assert_eq!(event.provenance, Provenance::Confirmed);
    assert_eq!(&event.source_hashes, &f.project.record::<Event>(&slug("the-wedding")).unwrap().source_hashes);
}

#[gpui::test]
fn keys_move_in_and_out_of_fields(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-wedding")));
    let in_time = |f: &mut Fixture| {
        f.sheet.update_in(f.cx, |s, window, cx| match &s.form {
            Form::Event(e) => e.time.read(cx).focus_handle(cx).is_focused(window),
            _ => false,
        })
    };
    f.sheet.update_in(f.cx, |s, window, cx| s.focus_title(window, cx));
    f.cx.dispatch_action(FocusForm);
    f.cx.run_until_parked();
    assert!(in_time(&mut f));

    // Escape leaves the field for the sheet (still focused, so its keys work).
    f.cx.simulate_keystrokes("escape");
    f.cx.run_until_parked();
    assert!(!in_time(&mut f));
    assert!(f.sheet.update_in(f.cx, |s, window, cx| s.is_focused(window, cx) && s.focus.is_focused(window)));
    f.cx.dispatch_action(FocusForm);
    f.cx.dispatch_action(LeaveField);
    assert!(!in_time(&mut f));
}
