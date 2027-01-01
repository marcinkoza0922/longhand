//! Tests for knowledge states over the story.
use super::*;
use crate::story::calendar::Calendars;
use crate::story::time::TimeSpec;
use crate::story::timeline::DocumentTime;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn event(id: &str, body: &str) -> (Slug, Event) {
    (slug(id), toml::from_str(&format!("id = \"{id}\"\ntitle = \"{id}\"\n{body}")).unwrap())
}

fn fact(id: &str, body: &str) -> Fact {
    toml::from_str(&format!("id = \"{id}\"\nstatement = \"{id}\"\n{body}")).unwrap()
}

/// The story: scenes `a` (1182-01-01), `b` (undated), `c` (1181) in that
/// reading order and `u` (1180, unplaced); events `e1` (1182-06, depicted
/// in `c` and `a`), `e2` (1179, depicted nowhere), `e3` (undated, in `b`).
///
/// Reading steps: Start, a, b, c. Story steps: Start, e2, u, c, a, e1.
struct Story {
    events: BTreeMap<Slug, Event>,
    reading: Vec<Slug>,
    timeline: Timeline,
}

fn story() -> Story {
    let events: BTreeMap<Slug, Event> = [
        event("e1", "time = { at = \"1182-06\" }\ndepicted_in = [\"c\", \"a\"]"),
        event("e2", "time = { at = \"1179\" }"),
        event("e3", "depicted_in = [\"b\"]"),
    ]
    .into_iter()
    .collect();
    let scenes = [("a", Some("1182-01-01")), ("b", None), ("c", Some("1181")), ("u", Some("1180"))]
        .map(|(id, at)| (slug(id), at.map(TimeSpec::at)));
    let scene_times: Vec<DocumentTime<'_>> = scenes
        .iter()
        .map(|(id, time)| DocumentTime { id, title: id.as_str(), time: time.as_ref(), threads: &[], pov: None })
        .collect();
    let reading: Vec<Slug> = ["a", "b", "c"].map(slug).to_vec();
    let timeline = Timeline::build(&Calendars::default(), &events, &scene_times, &reading);
    Story { events, reading, timeline }
}

fn build(story: &Story, order: Order, facts: &[&Fact]) -> Knowledge {
    let facts: BTreeMap<Slug, Fact> = facts.iter().map(|f| (f.id.clone(), (*f).clone())).collect();
    Knowledge::build(order, &story.timeline, &facts, &story.events, &story.reading, &Calendars::default())
}

/// Each step's state key and change index, for one character.
fn column(knowledge: &Knowledge, fact: &Fact, who: &str) -> Vec<(&'static str, Option<usize>)> {
    (0..knowledge.steps.len())
        .map(|step| {
            let cell = knowledge.cell(fact, who, step);
            (cell.state.key(), cell.change)
        })
        .collect()
}

/// Changes at every kind of anchor, some of which can't be placed in one
/// order or the other.
fn mixed() -> Fact {
    fact(
        "mixed",
        r#"
[[state]]
who = "x"
changes = [
  { state = "suspects", from = "start" },          # 0
  { state = "knows", at_scene = "b" },              # 1: b is undated
  { state = "forgot", at_event = "e1" },            # 2: first shown in a
  { state = "believes_false", at_event = "e2" },    # 3: shown nowhere
  { state = "knows", at_scene = "u" },              # 4: u is unplaced
  { state = "knows", at_scene = "missing" },        # 5
  { state = "knows", from = "start", at_scene = "a" },  # 6: two anchors
]
"#,
    )
}

#[test]
fn steps_of_each_order() {
    let story = story();
    let reading = build(&story, Order::Reading, &[]);
    let scene = |id: &str| Step::Scene(slug(id));
    let event = |id: &str| Step::Event(slug(id));
    assert_eq!(reading.order, Order::Reading);
    assert_eq!(reading.steps, [Step::Start, scene("a"), scene("b"), scene("c")]);
    let story_order = build(&story, Order::Story, &[]);
    assert_eq!(story_order.steps, [Step::Start, event("e2"), scene("u"), scene("c"), scene("a"), event("e1")]);
    assert_eq!(story_order.step_of(&scene("a")), Some(4));
    assert_eq!(story_order.step_of(&scene("b")), None);
}

#[test]
fn reading_order_places_events_at_their_first_depicting_scene() {
    let story = story();
    let mixed = mixed();
    let k = build(&story, Order::Reading, &[&mixed]);
    let id = slug("mixed");
    let placed: Vec<_> = (0..7).map(|i| k.change_step(&id, "x", i)).collect();
    assert_eq!(placed, [Some(0), Some(2), Some(1), None, None, None, None]);
    assert_eq!(
        column(&k, &mixed, "x"),
        [("suspects", Some(0)), ("forgot", Some(2)), ("knows", Some(1)), ("knows", Some(1))]
    );
    assert_eq!(k.cell(&mixed, "x", 0).unplaced, 4);
}

#[test]
fn story_order_places_scenes_at_their_story_time() {
    let story = story();
    let mixed = mixed();
    let k = build(&story, Order::Story, &[&mixed]);
    let id = slug("mixed");
    let placed: Vec<_> = (0..7).map(|i| k.change_step(&id, "x", i)).collect();
    assert_eq!(placed, [Some(0), None, Some(5), Some(1), Some(2), None, None]);
    assert_eq!(
        column(&k, &mixed, "x"),
        [
            ("suspects", Some(0)),
            ("believes_false", Some(3)),
            ("knows", Some(4)),
            ("knows", Some(4)),
            ("knows", Some(4)),
            ("forgot", Some(2)),
        ]
    );
    assert_eq!(k.cell(&mixed, "x", 3).unplaced, 3);
}

#[test]
fn unaware_before_the_first_change_and_later_in_the_file_wins_a_tie() {
    let story = story();
    let f = fact(
        "f",
        r#"
[[state]]
who = "late"
changes = [ { state = "knows", at_scene = "c" } ]

[[state]]
who = "torn"
changes = [ { state = "knows", at_scene = "a" }, { state = "suspects", at_scene = "a" } ]

[[state]]
who = "torn"
changes = [ { state = "forgot", from = "start" } ]
"#,
    );
    let k = build(&story, Order::Reading, &[&f]);
    assert_eq!(column(&k, &f, "late"), [("unaware", None), ("unaware", None), ("unaware", None), ("knows", Some(0))]);
    // A character listed twice: the first `[[state]]` counts.
    assert_eq!(
        column(&k, &f, "torn"),
        [("unaware", None), ("suspects", Some(1)), ("suspects", Some(1)), ("suspects", Some(1))]
    );
    // Someone the fact doesn't mention.
    assert_eq!(k.cell(&f, "nobody", 3), Cell { state: KnowledgeState::Unaware, change: None, unplaced: 0 });
    // A fact the knowledge wasn't built with: nothing placed.
    let other = fact("other", "[[state]]\nwho = \"x\"\nchanges = [ { state = \"knows\", from = \"start\" } ]");
    assert_eq!(k.cell(&other, "x", 3), Cell { state: KnowledgeState::Unaware, change: None, unplaced: 1 });
}

#[test]
fn characters_are_listed_once_with_the_reader_last() {
    let a = fact("a", "[[state]]\nwho = \"@reader\"\n[[state]]\nwho = \"mara\"");
    let b = fact("b", "[[state]]\nwho = \"tobin\"\n[[state]]\nwho = \"mara\"");
    assert_eq!(characters([&a, &b]), ["mara", "tobin", "@reader"]);
}

mod properties;
