use longhand_core::Slug;
use longhand_core::story::time::{DateText, Relative, TimeSpec};

use super::{format, parse, parse_with};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn after(event: &str, offset: Option<&str>) -> Relative {
    Relative { event: Some(slug(event)), scene: None, offset: offset.map(str::to_owned) }
}

#[test]
fn dates_of_every_precision() {
    for text in ["1182", "1182-01", "1182-01-14", "1182-01-14T18:00", "1182-01-14T18:00:30", "-12-3-4"] {
        assert_eq!(parse(text).unwrap(), TimeSpec::at(text), "{text}");
        assert_eq!(format(&TimeSpec::at(text)), text);
    }
    assert_eq!(parse("  1182-01  ").unwrap(), TimeSpec::at("1182-01"), "trimmed");
}

#[test]
fn ranges_calendars_and_labels() {
    let spec = parse("1157-05 to 1157-07 \"the summer of 1157\"").unwrap();
    let want = TimeSpec {
        from: Some(DateText("1157-05".into())),
        to: Some(DateText("1157-07".into())),
        label: Some("the summer of 1157".into()),
        ..TimeSpec::default()
    };
    assert_eq!(spec, want);
    assert_eq!(format(&spec), "1157-05 to 1157-07 \"the summer of 1157\"");

    let spec = parse("1182-03 IN calder").unwrap();
    assert_eq!(spec, TimeSpec { calendar: Some(slug("calder")), ..TimeSpec::at("1182-03") });
    assert_eq!(format(&spec), "1182-03 in calder");

    // A label may hold quotes and the keywords.
    let spec = parse("1182 in calder \"after the \"war\" to come\"").unwrap();
    assert_eq!(spec.label.as_deref(), Some("after the \"war\" to come"));
    assert_eq!(spec.calendar, Some(slug("calder")));
    assert_eq!(parse(&format(&spec)).unwrap(), spec);
}

#[test]
fn relative_times() {
    let spec = parse("after the-wedding + 2d").unwrap();
    assert_eq!(spec, TimeSpec { after: Some(after("the-wedding", Some("2d"))), ..TimeSpec::default() });
    assert_eq!(format(&spec), "after the-wedding + 2d");

    // Sign joined or apart, several amounts, no offset.
    assert_eq!(parse("after the-wedding +1d 6h").unwrap().after, Some(after("the-wedding", Some("1d 6h"))));
    assert_eq!(parse("After the-wedding").unwrap().after, Some(after("the-wedding", None)));
    assert_eq!(parse("after the-wedding 3h").unwrap().after, Some(after("the-wedding", Some("3h"))));

    let spec = parse("before scene:the-letter - 1d").unwrap();
    let relative = Relative { event: None, scene: Some(slug("the-letter")), offset: Some("1d".into()) };
    assert_eq!(spec.before, Some(relative));
    assert_eq!(format(&spec), "before scene:the-letter - 1d");
    assert_eq!(parse("after event:the-letter").unwrap().after, Some(after("the-letter", None)));

    // A bare id is a scene only if the caller says so.
    let scene = parse_with("after the-letter", |id| id.as_str() == "the-letter").unwrap();
    assert_eq!(scene.after.unwrap().scene, Some(slug("the-letter")));
    let event = parse_with("after event:the-letter", |_| true).unwrap();
    assert_eq!(event.after.unwrap().event, Some(slug("the-letter")));

    // With a calendar (to size days) and a label.
    let spec = parse("after the-wedding + 2d in calder \"two days on\"").unwrap();
    assert_eq!(spec.calendar, Some(slug("calder")));
    assert_eq!(format(&spec), "after the-wedding + 2d in calder \"two days on\"");
}

#[test]
fn what_is_wrong_is_said() {
    let error = |text: &str| parse(text).unwrap_err();
    assert!(error("").contains("empty"));
    assert!(error("1182-13-01x").contains("isn't a date"), "{}", error("1182-13-01x"));
    assert!(error("1182-00").contains("no month 0"));
    assert!(error("spring 1182").contains("isn't a time"));
    assert!(error("1157-05 to").contains("no date after to"));
    assert!(error("to 1157-07").contains("no date before to"));
    assert!(error("after").contains("needs the event"));
    assert!(error("after the-wedding - 2d").contains("after takes +"));
    assert!(error("before the-wedding + 2d").contains("before takes -"));
    assert!(error("after the-wedding + 2 days").contains("isn't an offset"));
    assert!(error("after The Wedding").contains("can't be an event's or scene's id"));
    assert!(error("after place:x").contains("isn't event: or scene:"));
    assert!(error("1182 in Calder Reckoning").contains("isn't a time"));
    assert!(error("1182 \"open").contains("double quotes"));
    assert!(error("\"just a label\"").contains("needs a date"));
    assert!(error("in calder").contains("needs a date"));
}

#[test]
fn stored_times_format_and_parse_back() {
    // As an event file might hold them, including odd ones.
    let times = [
        TimeSpec::at("1182-3-4T6:05"),
        TimeSpec { calendar: Some(slug("gregorian")), ..TimeSpec::at("1985") },
        TimeSpec { before: Some(after("the-audience", Some("1w 2d"))), ..TimeSpec::default() },
        TimeSpec {
            after: Some(Relative { event: None, scene: Some(slug("arrival")), offset: None }),
            label: Some("that night".into()),
            ..TimeSpec::default()
        },
    ];
    for spec in times {
        let text = format(&spec);
        assert_eq!(parse(&text).unwrap(), spec, "{text}");
    }
}
