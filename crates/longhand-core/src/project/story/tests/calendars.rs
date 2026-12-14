//! Calendars: saved as typed, new ones, the default, deleting.

use super::*;

#[test]
fn calendars_are_saved_as_typed_and_checked_first() {
    let (_dir, mut project) = project();
    let id = slug("calder");
    project.save_calendar_text(&id, CALDER).unwrap();
    assert_eq!(file(&project, "timeline/calendars/calder.toml"), CALDER);
    assert_eq!(project.calendar_text(&id), Some(CALDER));
    assert!(project.calendars().get(&id).is_some());

    let error = project.save_calendar_text(&id, "name = \"Calder\"\n").unwrap_err();
    assert!(matches!(&error, Error::Invalid(m) if m.contains("month")), "{error}");
    assert_eq!(file(&project, "timeline/calendars/calder.toml"), CALDER, "nothing written");
    assert!(project.save_calendar_text(&slug("other"), "not toml = = 1").is_err());
    assert!(!project.calendar_path(&slug("other")).exists());

    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.calendar_text(&id), Some(CALDER));
}

#[test]
fn a_new_calendar_has_twelve_months_of_thirty_days() {
    let (_dir, mut project) = project();
    let id = project.create_calendar("Calder \"Old\" Reckoning").unwrap();
    assert_eq!(id, slug("calder-old-reckoning"));
    let calendar = Calendar::parse(project.calendar_text(&id).unwrap()).unwrap();
    assert_eq!(calendar.name, "Calder \"Old\" Reckoning");
    assert_eq!(calendar.months.len(), 12);
    assert!(calendar.months.iter().all(|m| m.days == 30));
    assert_eq!(calendar.months[0].name, "Month 1");
    assert_eq!(calendar.months[11].name, "Month 12");
    assert_eq!(project.create_calendar("Calder \"Old\" Reckoning").unwrap(), slug("calder-old-reckoning-2"));
    assert_eq!(project.create_calendar("Gregorian").unwrap(), slug("gregorian-2"), "the built-in's id is taken");
    assert!(project.create_calendar("  ").is_err());
}

#[test]
fn the_default_calendar_is_in_the_manifest() {
    let (_dir, mut project) = project();
    let id = slug("calder");
    assert!(project.set_default_calendar(Some(&id)).is_err(), "no such calendar yet");
    project.save_calendar_text(&id, CALDER).unwrap();
    project.set_default_calendar(Some(&id)).unwrap();
    assert_eq!(project.calendars().default_id(), &id);
    assert!(file(&project, "longhand.toml").contains("[timeline]\ncalendar = \"calder\""));
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.calendars().default_id(), &id);

    project.set_default_calendar(None).unwrap();
    assert_eq!(project.calendars().default_id().as_str(), "gregorian");
    assert!(!file(&project, "longhand.toml").contains("[timeline]"));
}

#[test]
fn deleting_a_calendar() {
    let (_dir, mut project) = project();
    let id = slug("calder");
    project.save_calendar_text(&id, CALDER).unwrap();
    project.delete_calendar(&id).unwrap();
    assert!(project.calendars().get(&id).is_none());
    assert!(project.calendar_text(&id).is_none());
    assert!(!project.calendar_path(&id).exists());
    assert!(project.delete_calendar(&id).is_err());
    assert!(project.delete_calendar(&slug("gregorian")).is_err(), "the built-in has no file");

    // A project's own `gregorian` replaces the built-in; deleting it brings
    // the built-in back.
    let gregorian = slug("gregorian");
    project.save_calendar_text(&gregorian, CALDER).unwrap();
    assert_eq!(project.calendars().get(&gregorian).unwrap().name, "Calder Reckoning");
    project.delete_calendar(&gregorian).unwrap();
    assert_eq!(project.calendars().get(&gregorian).unwrap().name, "Gregorian");
}
