//! The date panel alone: what it starts from, what its fields say, and what
//! it shows for them.

use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_kit::component::input::InputState;
use gpui_kit::component::select::SelectEvent;
use longhand_core::story::Event;
use longhand_core::story::time::{TimeRef, TimeSpec};
use longhand_core::{Project, Slug};

use super::{DatePanel, DatePanelInit, Problem, Way, places};
use crate::sheet::ChoiceState;
use crate::story::record_sheet::Lookup;
use crate::story::time_text;

const CALDER: &str = "name = \"Calder\"\nepoch_label = \"AC\"\n[[month]]\nname = \"Thaw\"\ndays = 30\n\
                      [[month]]\nname = \"Harvest\"\ndays = 33\n[leap]\nevery = 4\nmonth = \"Thaw\"\n";

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

/// A novel in Calder's calendar with a scene and two events: the wedding,
/// on 14 Thaw 1182, and a trial with no time.
fn lookup() -> Lookup {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    project.save_calendar_text(&slug("calder"), CALDER).unwrap();
    project.set_default_calendar(Some(&slug("calder"))).unwrap();
    let wedding = project.create_record::<Event>("The wedding").unwrap();
    let mut wedding = project.record::<Event>(&wedding).unwrap().clone();
    wedding.time = Some(TimeSpec::at("1182-01-14"));
    project.save_record(wedding).unwrap();
    project.create_record::<Event>("The trial").unwrap();
    Lookup::new(&project, None)
}

fn open<'a>(cx: &'a mut TestAppContext, time: &str) -> (Entity<DatePanel>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let lookup = lookup();
    let time =
        (!time.is_empty()).then(|| time_text::parse(time, lookup.calendars(), |id| lookup.is_document(id)).unwrap());
    let init = DatePanelInit { time, own: Some(TimeRef::Event(slug("the-trial"))), only_date: false, lookup };
    cx.add_window_view(|window, cx| DatePanel::new(init, window, cx))
}

/// The time the panel would give, as the field would have it.
fn says(panel: &Entity<DatePanel>, cx: &mut VisualTestContext) -> String {
    panel.read_with(cx, |panel, cx| match panel.time(cx) {
        Ok(time) => time_text::format(&time, |id| panel.lookup.is_document(id)),
        Err(problem) => format!("{problem:?}"),
    })
}

fn shows(panel: &Entity<DatePanel>, cx: &mut VisualTestContext) -> Result<String, Problem> {
    panel.read_with(cx, |panel, cx| panel.shown(cx))
}

fn type_in(input: &Entity<InputState>, text: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| input.update(cx, |input, cx| input.replace_all(text.to_owned(), window, cx)));
    cx.run_until_parked();
}

fn choose(select: &Entity<ChoiceState>, value: Option<&str>, cx: &mut VisualTestContext) {
    let value = value.map(str::to_owned);
    cx.update(|window, cx| {
        select.update(cx, |select, cx| {
            select.set_selected_value(&value, window, cx);
            cx.emit(SelectEvent::Confirm(Some(value)));
        })
    });
    cx.run_until_parked();
}

/// What it opens with is what it gives back, with what it doesn't show.
#[gpui::test]
fn it_starts_from_the_time_there_is(cx: &mut TestAppContext) {
    for time in [
        "1182",
        "1182-02",
        "1182-01-14T18:00",
        "1182-01-14T18:00:30 \"the wedding feast\"",
        "1181 to 1182-01-03",
        "after the-wedding + 1w 2d 6h 5m 3s",
        "before the-wedding",
        "before scene:untitled-scene - 2d",
        "1182-03-14 in gregorian",
        "1182-01 in calder",
    ] {
        let (panel, cx) = open(cx, time);
        let lookup_says = says(&panel, cx);
        assert_eq!(lookup_says.replace("scene:", ""), time.replace("scene:", ""));
    }
}

#[gpui::test]
fn a_date_is_filled_in_from_the_year_on(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx, "");
    let missing = |text| Err(Problem::Missing(text));
    assert_eq!(shows(&panel, cx), missing("Year is required."));
    assert!(!panel.read_with(cx, |panel, _| panel.tried), "no missing error before save");
    assert_eq!(panel.update(cx, |panel, cx| panel.confirm(cx)), None);
    assert!(panel.read_with(cx, |panel, _| panel.tried), "save attempt triggers validation error");
    let (year, month, day, hour) = panel.read_with(cx, |panel, _| {
        let from = &panel.from;
        (from.year.clone(), from.month.clone(), from.day.clone(), from.hour.clone())
    });
    type_in(&year, "1182", cx);
    assert_eq!(shows(&panel, cx), Ok("1182 AC".into()));
    type_in(&hour, "18", cx);
    assert_eq!(shows(&panel, cx), missing("An hour needs a month and a day."));
    choose(&month, Some("2"), cx);
    choose(&day, Some("33"), cx);
    assert_eq!(shows(&panel, cx), Ok("33 Harvest 1182 AC, 18:00".into()));
    assert_eq!(says(&panel, cx), "1182-02-33T18:00");
    type_in(&hour, "late", cx);
    assert!(matches!(shows(&panel, cx), Err(Problem::Wrong(why)) if why.contains("late")));
    type_in(&hour, "", cx);
    // Thaw has 30 days, so the 33rd can't be set; it stays to be changed.
    choose(&month, Some("1"), cx);
    assert!(matches!(shows(&panel, cx), Err(Problem::Wrong(_))));
    assert_eq!(panel.update(cx, |panel, cx| panel.confirm(cx)), None);
    choose(&month, None, cx);
    assert_eq!(says(&panel, cx), "1182", "no day without a month");
    type_in(&year, "long ago", cx);
    assert!(matches!(shows(&panel, cx), Err(Problem::Wrong(why)) if why.contains("long ago")));
}

/// The 31st of a leap year's Thaw isn't lost while the year is retyped.
#[gpui::test]
fn the_days_are_the_months_in_that_year(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx, "1184-01-31");
    assert_eq!(shows(&panel, cx), Ok("31 Thaw 1184 AC".into()));
    let year = panel.read_with(cx, |panel, _| panel.from.year.clone());
    for text in ["1", "11", "118", "1188"] {
        type_in(&year, text, cx);
    }
    assert_eq!(shows(&panel, cx), Ok("31 Thaw 1188 AC".into()));
}

#[gpui::test]
fn another_calendar_has_its_own_months(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    project.save_calendar_text(&slug("calder"), CALDER).unwrap();
    project.create_calendar_with_system("Gregorian", longhand_core::story::CalendarSystem::Gregorian).unwrap();
    project.set_default_calendar(Some(&slug("calder"))).unwrap();
    let lookup = Lookup::new(&project, None);
    let time = Some(time_text::parse("1182-02-03", lookup.calendars(), |_| false).unwrap());
    let init = DatePanelInit { time, own: None, only_date: false, lookup };
    let (panel, cx) = cx.add_window_view(|window, cx| DatePanel::new(init, window, cx));
    let calendar = panel.read_with(cx, |panel, _| panel.calendar.clone().unwrap());
    choose(&calendar, Some("gregorian"), cx);
    assert_eq!(says(&panel, cx), "1182-02-03 in gregorian");
    let month = panel.read_with(cx, |panel, _| panel.from.month.clone());
    choose(&month, Some("12"), cx);
    assert_eq!(says(&panel, cx), "1182-12-03 in gregorian");
    // Calder has two months.
    choose(&calendar, Some("calder"), cx);
    assert_eq!(says(&panel, cx), "1182");
}

#[gpui::test]
fn a_range_keeps_the_date_as_its_start(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx, "1182-01-14");
    panel.update(cx, |panel, cx| panel.set_way(Way::Between, cx));
    let year = panel.read_with(cx, |panel, _| panel.to.year.clone());
    assert!(matches!(shows(&panel, cx), Err(Problem::Missing(_))));
    type_in(&year, "1183", cx);
    assert_eq!(says(&panel, cx), "1182-01-14 to 1183");
    type_in(&year, "1100", cx);
    assert!(matches!(shows(&panel, cx), Err(Problem::Wrong(_))), "it ends before it starts");
}

#[gpui::test]
fn after_or_before_something_picked_by_name(cx: &mut TestAppContext) {
    let (panel, cx) = open(cx, "");
    panel.update(cx, |panel, cx| panel.set_way(Way::Relative, cx));
    assert_eq!(shows(&panel, cx), Err(Problem::Missing("Choose the event or the scene.")));
    let names = panel.read_with(cx, |panel, _| places(&panel.lookup, panel.own.as_ref()));
    let names: Vec<(&str, &str)> = names.iter().map(|place| (place.name.as_ref(), place.detail.as_ref())).collect();
    assert_eq!(names.first(), Some(&("The wedding", "Event · 14 Thaw 1182 AC")));
    assert!(!names.iter().any(|(name, _)| *name == "The trial"), "not itself");
    assert!(names.iter().any(|(_, detail)| detail.starts_with("Scene")));

    let pick = |item: TimeRef, cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            panel.update(cx, |panel, cx| {
                panel.place.update(cx, |place, cx| place.set_selected_value(&item, window, cx));
            })
        });
    };
    pick(TimeRef::Event(slug("the-wedding")), cx);
    assert_eq!(says(&panel, cx), "after the-wedding");
    let days = panel.read_with(cx, |panel, _| panel.offset.fields().nth(1).unwrap().1.clone());
    type_in(&days, "2", cx);
    assert_eq!(says(&panel, cx), "after the-wedding + 2d");
    panel.update(cx, |panel, _| panel.after = false);
    assert_eq!(says(&panel, cx), "before the-wedding - 2d");
    type_in(&days, "two", cx);
    assert!(matches!(shows(&panel, cx), Err(Problem::Wrong(why)) if why.contains("two")));
    type_in(&days, "", cx);

    // A scene without a date can get one later.
    pick(TimeRef::Scene(slug("untitled-scene")), cx);
    assert!(matches!(shows(&panel, cx), Err(Problem::Wrong(_))));
    assert!(panel.update(cx, |panel, cx| panel.confirm(cx)).is_some());
}

#[gpui::test]
fn without_multiple_calendars_panel_hides_chooser_and_defaults_appropriately(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    // Zero project calendars: hides selector, defaults to Gregorian.
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let lookup = Lookup::new(&project, None);
    let init = DatePanelInit { time: None, own: None, only_date: true, lookup };
    let (panel, cx) = cx.add_window_view(|window, cx| DatePanel::new(init, window, cx));
    assert!(panel.read_with(cx, |panel, _| panel.calendar.is_none()));
    assert_eq!(panel.read_with(cx, |panel, cx| panel.calendar_id(cx).as_str().to_owned()), "gregorian");

    // One project calendar: still hides selector, defaults to that calendar.
    project.save_calendar_text(&slug("calder"), CALDER).unwrap();
    let lookup = Lookup::new(&project, None);
    let init = DatePanelInit { time: None, own: None, only_date: true, lookup };
    let (panel, cx) = cx.add_window_view(|window, cx| DatePanel::new(init, window, cx));
    assert!(panel.read_with(cx, |panel, _| panel.calendar.is_none()));
    assert_eq!(panel.read_with(cx, |panel, cx| panel.calendar_id(cx).as_str().to_owned()), "calder");
}
