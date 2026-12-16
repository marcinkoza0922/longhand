//! Date fields: typed in numbers or with a month's name, chosen in the
//! panel, and kept with their calendar.

use gpui::{TestAppContext, VisualTestContext};
use longhand_core::story::TimeSpec;
use serde_json::json;

use super::super::Control;
use super::{BORN, changes, character, mara, meta, open, retype, slug};

#[gpui::test]
fn dates_keep_their_calendar(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open(cx, mara(), character());
    sheet.read_with(cx, |s, cx| match &s.fields[BORN].control {
        Control::Line(input) => assert_eq!(input.read(cx).value(), "1158-11-02"),
        _ => panic!(),
    });
    retype(&sheet, BORN, "1160", cx);
    assert_eq!(meta(&sheet, cx).extra.get("born"), Some(&json!({ "at": "1160", "calendar": "calder" })));
    assert!(changes(&log) > 0);
}

/// A date can be typed as the app shows it, and is stored as it always was.
#[gpui::test]
fn dates_are_read_with_the_months_names(cx: &mut TestAppContext) {
    let mut m = mara();
    m.extra.insert("born".into(), json!("1158"));
    let (sheet, log, cx) = open(cx, m, character());
    let shown = |cx: &mut VisualTestContext| sheet.read_with(cx, |s, cx| s.date_shown(&s.fields[BORN], cx));
    assert_eq!(shown(cx), None, "the same words as in the field");
    retype(&sheet, BORN, "2 March 1158", cx);
    assert_eq!(meta(&sheet, cx).extra.get("born"), Some(&json!("1158-03-02")));
    assert_eq!(shown(cx), None);
    retype(&sheet, BORN, "1158-03-02", cx);
    assert_eq!(shown(cx), Some(Ok("2 March 1158".into())));
    retype(&sheet, BORN, "1158-02-30", cx);
    assert!(shown(cx).unwrap().is_err(), "February has no 30th");
    // A field can say something else than a date.
    retype(&sheet, BORN, "after the war", cx);
    assert_eq!(meta(&sheet, cx).extra.get("born"), Some(&json!("after the war")));
    assert_eq!(shown(cx), None);
    assert!(changes(&log) > 0);
}

/// A date from the panel keeps to its calendar.
#[gpui::test]
fn a_chosen_date_is_put_in_the_field(cx: &mut TestAppContext) {
    let (sheet, _log, cx) = open(cx, mara(), character());
    let (name, date) = sheet.read_with(cx, |s, _| s.date_field(BORN).unwrap());
    assert_eq!((name.as_str(), date.unwrap().calendar), ("Born", Some(slug("calder"))));
    let set = |time: TimeSpec, cx: &mut VisualTestContext| {
        sheet.update_in(cx, |s, window, cx| s.set_date(BORN, &time, window, cx));
        cx.run_until_parked();
        meta(&sheet, cx).extra.get("born").cloned().unwrap()
    };
    let calder = TimeSpec { calendar: Some(slug("calder")), ..TimeSpec::at("1160-02") };
    assert_eq!(set(calder, cx), json!({ "at": "1160-02", "calendar": "calder" }));
    assert_eq!(set(TimeSpec::at("1161"), cx), json!("1161"));
}

#[gpui::test]
fn plain_dates_stay_plain(cx: &mut TestAppContext) {
    let mut m = mara();
    m.extra.insert("born".into(), json!("1158"));
    let (sheet, _log, cx) = open(cx, m, character());
    retype(&sheet, BORN, "1159", cx);
    assert_eq!(meta(&sheet, cx).extra.get("born"), Some(&json!("1159")));
}
