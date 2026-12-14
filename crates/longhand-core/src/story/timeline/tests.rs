//! Tests for story order, reading order and thread membership.
use super::*;
use crate::story::time::Precision;

const DAY: i64 = 86_400;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// An event from the body of its file (`id` and `title` are added).
fn event(id: &str, body: &str) -> (Slug, Event) {
    let text = format!("id = \"{id}\"\ntitle = \"{}\"\n{body}", title_of(id));
    (slug(id), toml::from_str(&text).unwrap())
}

/// "the-wedding" → "The wedding".
fn title_of(id: &str) -> String {
    let text = id.replace('-', " ");
    text[..1].to_uppercase() + &text[1..]
}

/// A scene as the timeline sees it, owned.
struct Scene {
    id: Slug,
    title: String,
    time: Option<TimeSpec>,
    threads: Vec<Slug>,
}

fn scene(id: &str, time: Option<&str>) -> Scene {
    Scene { id: slug(id), title: title_of(id), time: time.map(|t| toml::from_str(t).unwrap()), threads: Vec::new() }
}

fn timeline(events: Vec<(Slug, Event)>, scenes: &[Scene], reading: &[&str]) -> Timeline {
    let events: BTreeMap<Slug, Event> = events.into_iter().collect();
    let scenes: Vec<SceneTime<'_>> = scenes
        .iter()
        .map(|s| SceneTime { id: &s.id, title: &s.title, time: s.time.as_ref(), threads: &s.threads, pov: None })
        .collect();
    let reading: Vec<Slug> = reading.iter().map(|s| slug(s)).collect();
    Timeline::build(&Calendars::default(), &events, &scenes, &reading)
}

/// The story order as `e:id` and `s:id`.
fn order<'a>(items: impl IntoIterator<Item = &'a Item>) -> Vec<String> {
    items
        .into_iter()
        .map(|item| match &item.item {
            TimeRef::Event(id) => format!("e:{id}"),
            TimeRef::Scene(id) => format!("s:{id}"),
        })
        .collect()
}

fn ev(id: &str) -> TimeRef {
    TimeRef::Event(slug(id))
}

fn sc(id: &str) -> TimeRef {
    TimeRef::Scene(slug(id))
}

fn day(date: &str) -> Span {
    Calendars::default().span(date, None).unwrap()
}

fn message(timeline: &Timeline, item: &TimeRef) -> String {
    timeline.unresolved.iter().find(|(i, _)| i == item).map(|(_, m)| m.clone()).unwrap_or_default()
}

// ---- Resolving ------------------------------------------------------------

#[test]
fn relative_times_chain() {
    let t = timeline(
        vec![
            event("wedding", "time = { at = \"1181-09-01\" }"),
            event("feast", "time = { after = { event = \"wedding\", offset = \"2d\" } }"),
            event("eve", "time = { before = { event = \"feast\", offset = \"1d 6h\" } }"),
            event("leaving", "time = { after = { scene = \"the-letter\", offset = \"1w\" } }"),
        ],
        &[scene("the-letter", Some("after = { event = \"feast\" }"))],
        &["the-letter"],
    );
    assert_eq!(t.unresolved, []);
    assert_eq!(t.span(&ev("feast")), Some(day("1181-09-03")));
    assert_eq!(t.span(&ev("eve")), Some(day("1181-09-03").shifted(-DAY - 6 * 3600)));
    assert_eq!(t.span(&sc("the-letter")), Some(day("1181-09-03")));
    assert_eq!(t.span(&ev("leaving")), Some(day("1181-09-10")));
    assert_eq!(order(&t.story), ["e:wedding", "e:eve", "s:the-letter", "e:feast", "e:leaving"]);
}

#[test]
fn a_cycle_leaves_every_time_in_it_unresolved() {
    let t = timeline(
        vec![
            event("a", "time = { after = { event = \"b\" } }"),
            event("b", "time = { after = { scene = \"s\", offset = \"1d\" } }"),
            event("c", "time = { after = { event = \"a\" } }"),
            event("d", "time = { after = { event = \"d\" } }"),
            event("fine", "time = { at = \"1181\" }"),
        ],
        &[scene("s", Some("before = { event = \"a\" }"))],
        &["s"],
    );
    let cycle =
        "Its time goes round in a circle: the event \"a\" → the event \"b\" → the scene \"s\" → the event \"a\".";
    assert_eq!(message(&t, &ev("a")), cycle);
    assert_eq!(message(&t, &ev("b")), cycle);
    assert_eq!(message(&t, &sc("s")), cycle);
    assert_eq!(message(&t, &ev("c")), "It's relative to the event \"a\", whose time didn't resolve.");
    assert_eq!(message(&t, &ev("d")), "Its time goes round in a circle: the event \"d\" → the event \"d\".");
    assert_eq!(t.unresolved.len(), 5);
    // Unresolved items are undated: after the dated ones.
    assert_eq!(order(&t.story)[0], "e:fine");
    assert_eq!(t.span(&ev("a")), None);
}

#[test]
fn missing_and_undated_references() {
    let t = timeline(
        vec![
            event("a", "time = { after = { event = \"nowhere\" } }"),
            event("b", "time = { after = { event = \"undated\" } }"),
            event("c", "time = { after = { scene = \"gone\" } }"),
            event("d", "time = { at = \"1181-02-30\" }"),
            event("e", "time = { at = \"1181\", calendar = \"calder\" }"),
            event("f", "time = { label = \"once\" }"),
            event("undated", ""),
        ],
        &[],
        &[],
    );
    assert_eq!(message(&t, &ev("a")), "It's relative to the event \"nowhere\", which doesn't exist.");
    assert_eq!(message(&t, &ev("b")), "It's relative to the event \"undated\", which has no time.");
    assert_eq!(message(&t, &ev("c")), "It's relative to the scene \"gone\", which doesn't exist.");
    assert_eq!(message(&t, &ev("d")), "February 1181 has 28 days, so there is no day 30.");
    assert!(message(&t, &ev("e")).starts_with("There is no calendar \"calder\""));
    assert!(message(&t, &ev("f")).starts_with("A time needs one of"));
    assert_eq!(message(&t, &ev("undated")), "");
    assert_eq!(t.unresolved.len(), 6);
}

#[test]
fn a_scene_takes_the_time_of_the_events_it_depicts() {
    let t = timeline(
        vec![
            event("arrival", "time = { at = \"1182-01-14T18:00\" }\ndepicted_in = [\"dock\", \"both\"]"),
            event("supper", "time = { after = { event = \"arrival\", offset = \"3h\" } }\ndepicted_in = [\"both\"]"),
            event("later", "time = { at = \"1190\" }\ndepicted_in = [\"own\"]"),
            event("undated", "depicted_in = [\"both\", \"nothing\"]"),
        ],
        &[scene("dock", None), scene("both", None), scene("own", Some("at = \"1182\"")), scene("nothing", None)],
        &["dock", "both", "own", "nothing"],
    );
    let arrival = t.span(&ev("arrival")).unwrap();
    assert_eq!(t.span(&sc("dock")), Some(arrival));
    assert_eq!(t.span(&sc("dock")).unwrap().precision, Precision::Minute);
    let both = t.span(&sc("both")).unwrap();
    assert_eq!((both.start, both.end, both.precision), (arrival.start, arrival.start + 3 * 3600, Precision::Range));
    // Its own time wins.
    assert_eq!(t.span(&sc("own")), Some(day("1182")));
    assert_eq!(t.span(&sc("nothing")), None);
    assert_eq!(t.unresolved, []);
}

#[test]
fn a_cycle_through_a_depicted_event() {
    let t = timeline(
        vec![event("e", "time = { after = { scene = \"s\" } }\ndepicted_in = [\"s\"]")],
        &[scene("s", None)],
        &["s"],
    );
    assert!(message(&t, &sc("s")).contains("the event \"e\" → the scene \"s\" → the event \"e\""));
    assert!(message(&t, &ev("e")).contains("circle"));
}

// ---- Story order ----------------------------------------------------------

#[test]
fn story_order_sorts_by_start_then_end_then_reading_then_title() {
    let t = timeline(
        vec![
            event("year", "time = { at = \"1182\" }"),
            event("b-day", "time = { at = \"1182-01-01\" }"),
            event("a-day", "time = { at = \"1182-01-01\" }"),
            event("shown", "time = { at = \"1182-01-01\" }\ndepicted_in = [\"second\"]"),
            event("shown-first", "time = { at = \"1182-01-01\" }\ndepicted_in = [\"first\", \"second\"]"),
        ],
        &[scene("second", Some("at = \"1182-01-01\"")), scene("first", Some("at = \"1182-01-01\""))],
        &["first", "second"],
    );
    // Same start: the shorter first. Same span: by reading position (a
    // scene before the events it's the first to depict), then unplaced
    // ones by title.
    assert_eq!(order(&t.story), ["s:first", "e:shown-first", "s:second", "e:shown", "e:a-day", "e:b-day", "e:year"]);
    let reading: Vec<_> = t.story.iter().map(|item| item.reading).collect();
    assert_eq!(reading, [Some(0), Some(0), Some(1), Some(1), None, None, None]);
}

#[test]
fn undated_items_come_last_in_reading_order() {
    let t = timeline(
        vec![
            event("dated", "time = { at = \"1182\" }"),
            event("zebra", ""),
            event("apple", ""),
            event("shown", "depicted_in = [\"two\"]"),
        ],
        &[scene("unplaced-dated", Some("at = \"1100\"")), scene("loose", None), scene("one", None), scene("two", None)],
        &["one", "two"],
    );
    assert_eq!(
        order(&t.story),
        ["s:unplaced-dated", "e:dated", "s:one", "s:two", "e:shown", "s:loose", "e:apple", "e:zebra"]
    );
    assert_eq!(t.story[0].reading, None);
}

#[test]
fn reading_order_follows_the_structure() {
    let t = timeline(
        vec![
            event("flashback", "time = { at = \"1157\" }\ndepicted_in = [\"memory\"]"),
            event("later", "time = { at = \"1183\" }\ndepicted_in = [\"opening\"]"),
            event("arrival", "time = { at = \"1182\" }\ndepicted_in = [\"opening\", \"memory\"]"),
            event("nowhere", "time = { at = \"1150\" }"),
        ],
        &[scene("opening", None), scene("memory", None), scene("unplaced", Some("at = \"1100\""))],
        &["opening", "memory"],
    );
    assert_eq!(
        order(&t.story),
        ["s:unplaced", "e:nowhere", "e:flashback", "s:memory", "e:arrival", "s:opening", "e:later"]
    );
    assert_eq!(order(t.reading_order()), ["s:opening", "e:arrival", "e:later", "s:memory", "e:flashback"]);
}

// ---- Threads --------------------------------------------------------------

#[test]
fn thread_members_listed_first_then_story_order() {
    let events = vec![
        event("c", "time = { at = \"1183\" }\nthreads = [\"plot\"]"),
        event("b", "time = { at = \"1182\" }\nthreads = [\"plot\"]"),
        event("a", "time = { at = \"1181\" }\nthreads = [\"plot\"]"),
        event("listed", "time = { at = \"1190\" }"),
        event("other", "time = { at = \"1100\" }\nthreads = [\"other\"]"),
        event("undated", "threads = [\"plot\"]"),
    ];
    let thread: Thread =
        toml::from_str("id = \"plot\"\ntitle = \"Plot\"\nevents = [\"listed\", \"gone\", \"c\", \"listed\"]").unwrap();
    let t = timeline(events.clone(), &[], &[]);
    let events: BTreeMap<Slug, Event> = events.into_iter().collect();
    let members: Vec<_> = thread_members(&thread, &events, &t).iter().map(|s| s.to_string()).collect();
    assert_eq!(members, ["listed", "c", "a", "b", "undated"]);
    // Events the timeline doesn't know still count.
    let members = thread_members(&thread, &events, &Timeline::default());
    assert_eq!(members.iter().map(Slug::as_str).collect::<Vec<_>>(), ["listed", "c", "a", "b", "undated"]);
}
