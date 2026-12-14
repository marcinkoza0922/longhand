//! Record files: what Longhand writes, and what survives a round trip.

use super::*;

const EVENT: &str = r#"id = "the-wedding"
title = "Lira and Tobin marry"
time = { at = "1181-09-01", calendar = "calder" }
summary = """
The whole town comes.
It rains."""
participants = ["lira", "tobin"]
location = "saint-aldric"
threads = ["the-inheritance"]
depicted_in = ["the-wedding-scene"]
leads_to = ["tobin-leaves"]
provenance = "agent"
source_hashes = { the-wedding-scene = "b3:9f2c000000000000" }
"#;

const FACT: &str = r#"id = "admiral-is-maras-father"
statement = "Admiral Hale is Mara's father."
truth = true
provenance = "agent"
source_hashes = { the-audience = "b3:0000000000000000", the-letter = "b3:1111111111111111" }

[[state]]
who = "mara-voss"
changes = [
  { state = "unaware", from = "start" },
  { state = "suspects", at_scene = "the-audience" },
  { state = "knows", at_scene = "the-letter", source = "her mother's letter" },
]

[[state]]
who = "@reader"
changes = [ { state = "knows", at_event = "prologue" } ]
"#;

const THREAD: &str = r#"id = "the-inheritance"
title = "The Inheritance"
kind = "main"
color = "thread-1"
summary = "Who Mara's father is."
events = ["the-wedding", "tobin-leaves"]
provenance = "human"
"#;

#[test]
fn writes_records_as_the_design_shows_them() {
    let event: Event = from_toml(EVENT).unwrap();
    assert_eq!(to_toml(&event).unwrap(), EVENT);
    let fact: Fact = from_toml(FACT).unwrap();
    assert_eq!(to_toml(&fact).unwrap(), FACT);
    let thread: Thread = from_toml(THREAD).unwrap();
    assert_eq!(to_toml(&thread).unwrap(), THREAD);
}

#[test]
fn relative_times_nest_inline() {
    let mut event = Event::new(Slug::new("supper").unwrap(), "Supper");
    event.time = Some(TimeSpec {
        after: Some(super::super::time::Relative {
            event: Some(Slug::new("mara-arrives").unwrap()),
            scene: None,
            offset: Some("3h".into()),
        }),
        label: Some("that evening".into()),
        ..TimeSpec::default()
    });
    let text = to_toml(&event).unwrap();
    assert_eq!(
        text,
        "id = \"supper\"\ntitle = \"Supper\"\ntime = { after = { event = \"mara-arrives\", offset = \"3h\" }, label = \"that evening\" }\nprovenance = \"human\"\n"
    );
    assert_eq!(from_toml::<Event>(&text).unwrap(), event);
}

#[test]
fn unknown_keys_survive_and_follow_the_known_ones() {
    let text = "id = \"e\"\nmood = \"grim\"\ntitle = \"E\"\ntime = { at = \"1182\", precision_hint = 3 }\n\n[notes]\nfirst = \"a\"\n";
    let event: Event = from_toml(text).unwrap();
    assert_eq!(event.extra["mood"].as_str(), Some("grim"));
    let written = to_toml(&event).unwrap();
    assert_eq!(
        written,
        "id = \"e\"\ntitle = \"E\"\ntime = { at = \"1182\", precision_hint = 3 }\nprovenance = \"human\"\nmood = \"grim\"\n\n[notes]\nfirst = \"a\"\n"
    );
    assert_eq!(from_toml::<Event>(&written).unwrap(), event);

    let fact = "id = \"f\"\nstatement = \"S\"\nweight = 2\n\n[[state]]\nwho = \"mara\"\nmood = \"calm\"\nchanges = [ { state = \"knows\", from = \"start\", certainty = \"high\" } ]\n";
    let parsed: Fact = from_toml(fact).unwrap();
    let written = to_toml(&parsed).unwrap();
    let again: Fact = from_toml(&written).unwrap();
    assert_eq!(again, parsed);
    assert_eq!(again.states[0].extra["mood"].as_str(), Some("calm"));
    assert_eq!(again.states[0].changes[0].extra["certainty"].as_str(), Some("high"));
    assert!(written.contains("weight = 2\n\n[[state]]"), "{written}");
}

#[test]
fn every_key_has_its_place() {
    // A record with every field set writes only keys `key_order` knows.
    let mut event = Event::new(Slug::new("e").unwrap(), "E");
    event.time = Some(TimeSpec::at("1"));
    event.summary = "s".into();
    event.participants = vec![Slug::new("a").unwrap()];
    event.location = Some(Slug::new("a").unwrap());
    event.threads = vec![Slug::new("t").unwrap()];
    event.depicted_in = vec![Slug::new("s").unwrap()];
    event.leads_to = vec![Slug::new("f").unwrap()];
    event.source_hashes.insert(Slug::new("s").unwrap(), "b3:0".into());
    let mut fact = Fact::new(Slug::new("f").unwrap(), "F");
    fact.source_hashes = event.source_hashes.clone();
    fact.states.push(CharacterStates { who: "a".into(), changes: vec![], extra: toml::Table::new() });
    let mut thread = Thread::new(Slug::new("t").unwrap(), "T");
    thread.color = Some("thread-1".into());
    thread.summary = "s".into();
    thread.events = vec![Slug::new("e").unwrap()];
    thread.source_hashes = event.source_hashes.clone();
    let keys = |text: String| -> Vec<String> { toml::from_str::<toml::Table>(&text).unwrap().keys().cloned().collect() };
    for (kind, keys) in [
        (RecordKind::Event, keys(to_toml(&event).unwrap())),
        (RecordKind::Fact, keys(to_toml(&fact).unwrap())),
        (RecordKind::Thread, keys(to_toml(&thread).unwrap())),
    ] {
        for key in keys {
            assert!(key_order(kind).contains(&key.as_str()), "{kind:?}: {key}");
        }
    }
}

#[test]
fn a_fact_defaults_to_true_and_a_thread_to_subplot() {
    let fact: Fact = from_toml("id = \"f\"\nstatement = \"S\"\n").unwrap();
    assert!(fact.truth);
    assert!(fact.states.is_empty());
    let thread: Thread = from_toml("id = \"t\"\ntitle = \"T\"\n").unwrap();
    assert_eq!(thread.kind, ThreadKind::Subplot);
    assert_eq!(to_toml(&thread).unwrap(), "id = \"t\"\ntitle = \"T\"\nkind = \"subplot\"\nprovenance = \"human\"\n");
}
