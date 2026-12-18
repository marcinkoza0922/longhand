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

#[gpui::test]
fn date_fields_select_a_calendar_defaulting_to_gregorian(cx: &mut TestAppContext) {
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use gpui_kit::component::select::SelectEvent;
    use longhand_core::story::{Calendar, Calendars};

    // With no calendars added to the Codex, the date field defaults to Gregorian.
    let mut m = mara();
    m.extra.remove("born");
    let (sheet, _log, cx) = open(cx, m, character());
    let cal_select = sheet.read_with(cx, |s, _| s.fields[BORN].date_calendar.clone().expect("calendar select"));
    let selected = cal_select.read_with(cx, |s, _| s.selected_value().cloned().flatten());
    assert_eq!(selected.as_deref(), Some("gregorian"));

    // Adding another calendar to the project makes it selectable on the date field.
    let calder = Calendar::parse("name = \"Calder\"\nepoch_label = \"AC\"\n[[month]]\nname = \"Thaw\"\ndays = 30\n").unwrap();
    let (calendars, _) = Calendars::new(None, BTreeMap::from([(slug("calder"), calder)]));
    sheet.update(cx, |s, cx| {
        let mut cards = s.cards.clone();
        cards.calendars = Rc::new(calendars);
        s.set_cards(cards, cx);
    });
    cx.run_until_parked();

    // Selecting Calder before typing remembers it for both the date panel and typing.
    cx.update(|window, cx| {
        cal_select.update(cx, |s, cx| {
            let val = Some("calder".to_owned());
            s.set_selected_value(&val, window, cx);
            cx.emit(SelectEvent::Confirm(Some(val)));
        });
    });
    cx.run_until_parked();
    let (_, panel_init) = sheet.read_with(cx, |s, _| s.date_field(BORN).unwrap());
    assert_eq!(panel_init.and_then(|t| t.calendar), Some(slug("calder")));

    retype(&sheet, BORN, "1158-01-14", cx);
    assert_eq!(meta(&sheet, cx).extra.get("born"), Some(&json!({ "at": "1158-01-14", "calendar": "calder" })));
    assert_eq!(sheet.read_with(cx, |s, cx| s.date_shown(&s.fields[BORN], cx)), Some(Ok("14 Thaw 1158 AC".into())));

    // Switching back to Gregorian (the default) stores a plain date string.
    cx.update(|window, cx| {
        cal_select.update(cx, |s, cx| {
            let val = Some("gregorian".to_owned());
            s.set_selected_value(&val, window, cx);
            cx.emit(SelectEvent::Confirm(Some(val)));
        });
    });
    cx.run_until_parked();
    assert_eq!(meta(&sheet, cx).extra.get("born"), Some(&json!("1158-01-14")));
    assert_eq!(sheet.read_with(cx, |s, cx| s.date_shown(&s.fields[BORN], cx)), Some(Ok("14 January 1158".into())));
}
