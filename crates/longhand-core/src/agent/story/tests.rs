//! Agent writes to events, facts and threads; `sources` on every upsert.

use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::agent::EntityInput;
use crate::record_suggestion::{RecordSuggestion, RecordSuggestionState};
use crate::story::records::RecordRef;
use crate::story::records::Anchor;
use crate::story::records::{KnowledgeState, READER, ThreadKind};
use crate::story::time::TimeSpec;
use crate::{Error, Project};

mod suggestions;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with documents `dockside` and `the-letter` (with prose), the
/// characters `mara-voss` and `tobin`, and the location `harbour`.
fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    for (title, prose) in [("Dockside", "The ship came in."), ("The Letter", "She opened it at last.")] {
        let id = project.append_document(&chapter, title).unwrap();
        project.save_document_prose(&id, prose).unwrap();
    }
    project.create_entity(&slug("character"), "Mara Voss").unwrap();
    project.create_entity(&slug("character"), "Tobin").unwrap();
    project.create_entity(&slug("location"), "Harbour").unwrap();
    (dir, project)
}

fn claude() -> Agent {
    Agent { name: "claude".into(), task: Some("Timeline pass".into()) }
}

fn input(kind: RecordKind, id: Option<&str>, fields: Value) -> RecordInput {
    let Value::Object(fields) = fields else { panic!("fields must be an object") };
    RecordInput { kind, id: id.map(slug), fields, sources: Vec::new(), note: String::new() }
}

fn event(id: Option<&str>, fields: Value) -> RecordInput {
    input(RecordKind::Event, id, fields)
}

fn message(result: Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(Error::Invalid(message)) => message,
        other => panic!("expected Error::Invalid, got {other:?}"),
    }
}

fn file(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}

/// Make a record the writer's: as if they had written it.
fn make_human<R: Stored>(project: &mut Project, id: &str, provenance: Provenance) {
    project.set_record_provenance::<R>(&slug(id), provenance).unwrap();
}

// ---- Creating -------------------------------------------------------------------

#[test]
fn creates_an_event_as_agent() {
    let (_dir, mut project) = project();
    project.create_record::<Thread>("Main").unwrap();
    project.create_record::<Event>("Departure").unwrap();
    let mut new = event(
        None,
        json!({
            "title": "  Mara arrives ",
            "summary": "\nShe comes in on the tide.\nNobody waits.\n\n",
            "participants": ["mara-voss", " tobin", "mara-voss"],
            "location": "harbour",
            "threads": ["main"],
            "depicted_in": ["dockside"],
            "leads_to": ["departure"],
        }),
    );
    new.sources = vec![slug("dockside"), slug("nowhere")];
    let outcome = project.agent_upsert_record(&claude(), new).unwrap();
    let id = slug("mara-arrives");
    let path = PathBuf::from("codex/events/mara-arrives.md");
    assert_eq!(outcome, WriteOutcome::Created { id: id.clone(), path: path.clone() });

    let event = project.record::<Event>(&id).unwrap();
    assert_eq!(event.title, "Mara arrives");
    assert_eq!(event.summary, "She comes in on the tide.\nNobody waits.");
    assert_eq!(event.participants, [slug("mara-voss"), slug("tobin")], "deduplicated");
    assert_eq!(event.location, Some(slug("harbour")));
    assert_eq!(event.provenance, Provenance::Agent);
    let hash = project.document_hash(&slug("dockside")).unwrap();
    assert_eq!(event.source_hashes, [(slug("dockside"), hash)].into(), "a missing scene isn't stamped");
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.record::<Event>(&id), Some(event));
    assert!(project.root().join(path).is_file());
}

#[test]
fn creates_facts_and_threads() {
    let (_dir, mut project) = project();
    project.create_record::<Event>("The audience").unwrap();
    let fact = input(
        RecordKind::Fact,
        None,
        json!({
            "statement": "Admiral Hale is Mara's father.",
            "states": {
                "mara-voss": [
                    { "state": "unaware", "from": "start" },
                    { "state": "Suspects", "at_scene": "dockside", "note": " a look " },
                    { "state": "knows", "at_scene": "the-letter", "source": "her mother's letter" },
                ],
                "@reader": [{ "state": "believes false", "at_event": "the-audience", "belief": "He's dead." }],
            },
        }),
    );
    let outcome = project.agent_upsert_record(&claude(), fact).unwrap();
    let id = slug("admiral-hale-is-maras-father");
    assert!(matches!(outcome, WriteOutcome::Created { id: ref i, .. } if i == &id), "{outcome:?}");
    let fact = project.record::<Fact>(&id).unwrap();
    assert!(fact.truth);
    let mara = fact.states.iter().find(|s| s.who == "mara-voss").unwrap();
    assert_eq!(mara.changes.len(), 3);
    assert_eq!(mara.changes[1].state, KnowledgeState::Suspects);
    assert_eq!(mara.changes[1].note.as_deref(), Some("a look"));
    assert_eq!(mara.changes[2].anchor(), Some(Anchor::Scene(slug("the-letter"))));
    let reader = fact.states.iter().find(|s| s.who == READER).unwrap();
    assert_eq!(reader.changes[0].state, KnowledgeState::BelievesFalse);
    assert_eq!(reader.changes[0].anchor(), Some(Anchor::Event(slug("the-audience"))));

    let thread = input(RecordKind::Thread, None, json!({ "title": "Smuggling", "kind": "Arc", "events": ["the-audience"] }));
    project.agent_upsert_record(&claude(), thread).unwrap();
    let thread = project.record::<Thread>(&slug("smuggling")).unwrap();
    assert_eq!((thread.kind, thread.color.as_deref()), (ThreadKind::Arc, Some("thread-1")));
    let colored = input(RecordKind::Thread, None, json!({ "title": "Other", "color": "THREAD-5" }));
    project.agent_upsert_record(&claude(), colored).unwrap();
    assert_eq!(project.record::<Thread>(&slug("other")).unwrap().color.as_deref(), Some("thread-5"));
}

#[test]
fn ids_come_from_titles_and_duplicates_are_refused() {
    let (_dir, mut project) = project();
    project.agent_upsert_record(&claude(), event(None, json!({ "title": "The Wedding" }))).unwrap();
    let error = message(project.agent_upsert_record(&claude(), event(None, json!({ "title": "the wedding " }))));
    assert!(error.contains("already exists (the-wedding)") && error.contains("pass id"), "{error}");
    let outcome = project.agent_upsert_record(&claude(), event(Some("second-wedding"), json!({ "title": "The wedding" })));
    assert!(matches!(outcome, Ok(WriteOutcome::Created { ref id, .. }) if id.as_str() == "second-wedding"), "{outcome:?}");
    // A thread may share an event's title, and its id.
    let thread = input(RecordKind::Thread, None, json!({ "title": "The Wedding" }));
    assert!(matches!(project.agent_upsert_record(&claude(), thread), Ok(WriteOutcome::Created { ref id, .. }) if id.as_str() == "the-wedding"));

    let error = message(project.agent_upsert_record(&claude(), event(None, json!({ "summary": "No title." }))));
    assert!(error.contains("a new event needs a title"), "{error}");
    let error = message(project.agent_upsert_record(&claude(), event(Some("nobody"), json!({}))));
    assert!(error.contains("there's no event nobody") && error.contains("give its title"), "{error}");
    let error = message(project.agent_upsert_record(&claude(), input(RecordKind::Fact, None, json!({ "title": "x" }))));
    assert!(error.contains("needs a statement"), "{error}");

    fs::write(project.root().join("codex/events/broken.md"), "---\nnope: [\n---\n").unwrap();
    let error = message(project.agent_upsert_record(&claude(), event(Some("broken"), json!({ "title": "B" }))));
    assert!(error.contains("didn't load"), "{error}");
}

// ---- Checking ---------------------------------------------------------------------

#[test]
fn refuses_unknown_and_reserved_keys_listing_the_keys() {
    let (_dir, mut project) = project();
    let error = message(project.agent_upsert_record(&claude(), event(None, json!({ "title": "A", "mood": "grim" }))));
    assert!(error.contains("an event has no \"mood\""), "{error}");
    assert!(error.contains("The keys of an event are: title (text), time"), "{error}");
    let error = message(project.agent_upsert_record(&claude(), event(None, json!({ "title": "A", "provenance": "human" }))));
    assert!(error.contains("provenance is set by Longhand"), "{error}");
    let error = message(project.agent_upsert_record(&claude(), event(None, json!({ "title": "A", "source_hashes": {} }))));
    assert!(error.contains("pass the scenes") && error.contains("sources"), "{error}");
    let error = message(project.agent_upsert_record(&claude(), event(None, json!({ "title": "A", "id": "a" }))));
    assert!(error.contains("give the id as id"), "{error}");
    let fact = input(RecordKind::Fact, None, json!({ "statement": "S", "title": "T" }));
    let error = message(project.agent_upsert_record(&claude(), fact));
    assert!(error.contains("The keys of a fact are: statement (text), truth"), "{error}");
    assert!(project.records::<Event>().is_empty() && project.records::<Fact>().is_empty(), "nothing written");
}

#[test]
fn references_must_exist() {
    let (_dir, mut project) = project();
    let cases = [
        (json!({ "participants": ["mara-voss", "lira"] }), "participants: there's no entity lira", "list_entries"),
        (json!({ "location": "nowhere" }), "location: there's no entity nowhere", "list_entries"),
        (json!({ "threads": ["main"] }), "threads: there's no thread main", "get_threads"),
        (json!({ "depicted_in": ["the-wedding-scene"] }), "depicted_in: there's no scene the-wedding-scene", "list_structure"),
        (json!({ "leads_to": ["later"] }), "leads_to: there's no event later", "get_timeline"),
        (json!({ "leads_to": ["a"] }), "an event can't refer to itself", ""),
        (json!({ "participants": "mara-voss" }), "participants takes a list of entity ids", ""),
        (json!({ "participants": ["Mara Voss"] }), "isn't an entity id", ""),
        (json!({ "location": ["harbour"] }), "location takes entity ids (strings)", ""),
    ];
    for (fields, expected, hint) in cases {
        let mut fields = fields;
        fields["title"] = json!("A");
        let error = message(project.agent_upsert_record(&claude(), event(None, fields.clone())));
        assert!(error.contains(expected) && error.contains(hint), "{fields}: {error}");
    }
    let thread = input(RecordKind::Thread, None, json!({ "title": "T", "events": ["nothing"] }));
    assert!(message(project.agent_upsert_record(&claude(), thread)).contains("there's no event nothing"));
    // Every problem at once.
    let error = message(project.agent_upsert_record(
        &claude(),
        event(None, json!({ "title": "A", "location": "x", "threads": ["y"] })),
    ));
    assert_eq!(error.lines().count(), 2, "{error}");
}

#[test]
fn kinds_colors_and_states_must_be_known() {
    let (_dir, mut project) = project();
    let thread = |fields: Value| input(RecordKind::Thread, None, fields);
    let error = message(project.agent_upsert_record(&claude(), thread(json!({ "title": "T", "kind": "epic" }))));
    assert!(error.contains("main, subplot and arc"), "{error}");
    let error = message(project.agent_upsert_record(&claude(), thread(json!({ "title": "T", "color": "red" }))));
    assert!(error.contains("thread-1, thread-2"), "{error}");

    let fact = |states: Value| input(RecordKind::Fact, None, json!({ "statement": "S", "states": states }));
    let cases = [
        (json!({ "mara-voss": [{ "state": "knows_well", "from": "start" }] }), "unaware, suspects, knows, believes_false, forgot"),
        (json!({ "lira": [{ "state": "knows", "from": "start" }] }), "there's no entity lira"),
        (json!({ "mara-voss": [{ "state": "knows" }] }), "needs one of from"),
        (json!({ "mara-voss": [{ "state": "knows", "from": "start", "at_scene": "dockside" }] }), "only one of from, at_scene"),
        (json!({ "mara-voss": [{ "state": "knows", "from": "chapter 2" }] }), "from takes only \"start\""),
        (json!({ "mara-voss": [{ "state": "knows", "at_scene": "nowhere" }] }), "at_scene: there's no scene nowhere"),
        (json!({ "mara-voss": [{ "state": "knows", "at_event": "nothing" }] }), "at_event: there's no event nothing"),
        (json!({ "mara-voss": [{ "state": "knows", "from": "start", "why": "x" }] }), "a change has no \"why\""),
        (json!({ "mara-voss": [{ "from": "start" }] }), "needs a state"),
        (json!({ "mara-voss": { "state": "knows" } }), "complete list of changes"),
        (json!(["mara-voss"]), "states maps each character"),
    ];
    for (states, expected) in cases {
        let error = message(project.agent_upsert_record(&claude(), fact(states.clone())));
        assert!(error.contains(expected), "{states}: {error}");
    }
    let error = message(project.agent_upsert_record(&claude(), fact(json!({ "mara-voss": [{ "state": "x", "from": "start" }, { "state": "knows" }] }))));
    assert!(error.contains("states.mara-voss[1]") && error.contains("states.mara-voss[2]"), "{error}");
    let truth = input(RecordKind::Fact, None, json!({ "statement": "S", "truth": "maybe" }));
    assert!(message(project.agent_upsert_record(&claude(), truth)).contains("true or false"));
    assert!(project.records::<Fact>().is_empty() && project.records::<Thread>().is_empty());
}

#[test]
fn times_are_checked_before_they_resolve() {
    let (_dir, mut project) = project();
    project.create_record::<Event>("Undated").unwrap();
    let cases = [
        (json!({ "after": { "event": "nothing", "offset": "1d" } }), "there's no event nothing"),
        (json!({ "before": { "scene": "nowhere" } }), "there's no scene nowhere"),
        (json!({ "after": { "event": "a" } }), "can't be relative to itself"),
        (json!({ "after": { "event": "undated" } }), "has no time"),
        (json!({ "at": "1182", "calendar": "calder" }), "no calendar calder"),
        (json!({ "at": "1182", "when": "soon" }), "a time has no \"when\""),
        (json!({ "after": { "evnt": "undated" } }), "not \"evnt\""),
        (json!(["1182"]), "A time is {\"at\""),
    ];
    for (time, expected) in cases {
        let error = message(project.agent_upsert_record(&claude(), event(None, json!({ "title": "A", "time": time.clone() }))));
        assert!(error.starts_with("time: ") && error.contains(expected), "{time}: {error}");
    }
    assert_eq!(project.records::<Event>().len(), 1, "nothing written");
}

#[test]
fn times_must_parse_and_resolve() {
    let (_dir, mut project) = project();
    let outcome = project.agent_upsert_record(&claude(), event(None, json!({ "title": "Wedding", "time": "1181-09-01" })));
    assert!(matches!(outcome, Ok(WriteOutcome::Created { .. })), "{outcome:?}");
    assert_eq!(project.record::<Event>(&slug("wedding")).unwrap().time, Some(TimeSpec::at("1181-09-01")));
    let later = json!({ "title": "Later", "time": { "after": { "event": "wedding", "offset": "2d" } } });
    assert!(project.agent_upsert_record(&claude(), event(None, later)).is_ok());
    let range = json!({ "title": "Summer", "time": { "from": "1157-05", "to": "1157-07", "label": "that summer" } });
    assert!(project.agent_upsert_record(&claude(), event(None, range)).is_ok());

    for (time, expected) in [
        (json!("1181-13-01"), "13"),
        (json!({ "at": "the spring" }), "time: "),
        (json!({ "at": "1181", "from": "1180" }), "time: "),
        (json!({ "after": { "event": "wedding", "offset": "2 fortnights" } }), "time: "),
    ] {
        let error = message(project.agent_upsert_record(&claude(), event(None, json!({ "title": "B", "time": time.clone() }))));
        assert!(error.contains(expected), "{time}: {error}");
    }
}

// ---- Changing ---------------------------------------------------------------------

#[test]
fn merges_into_the_agents_own_record() {
    let (_dir, mut project) = project();
    let new = event(None, json!({ "title": "Arrival", "summary": "Dusk.", "participants": ["mara-voss"], "location": "harbour" }));
    project.agent_upsert_record(&claude(), new).unwrap();
    let change = event(Some("arrival"), json!({ "participants": ["tobin"], "location": null, "summary": "" }));
    let outcome = project.agent_upsert_record(&claude(), change).unwrap();
    let path = PathBuf::from("codex/events/arrival.md");
    assert_eq!(outcome, WriteOutcome::Updated { id: slug("arrival"), path });
    let event_now = project.record::<Event>(&slug("arrival")).unwrap();
    assert_eq!(event_now.participants, [slug("tobin")]);
    assert_eq!((event_now.location.as_ref(), event_now.summary.as_str()), (None, ""));
    assert_eq!(event_now.title, "Arrival", "keys not given stay");
    assert_eq!(event_now.provenance, Provenance::Agent);

    let again = event(Some("arrival"), json!({ "participants": ["tobin"] }));
    assert_eq!(project.agent_upsert_record(&claude(), again).unwrap(), WriteOutcome::Unchanged { id: slug("arrival") });
    let error = message(project.agent_upsert_record(&claude(), event(Some("arrival"), json!({ "title": null }))));
    assert!(error.contains("title can't be blank or removed"), "{error}");

    // A fact's states: the character's whole list, others kept; null removes.
    let fact = input(RecordKind::Fact, None, json!({ "statement": "S", "states": {
        "mara-voss": [{ "state": "knows", "from": "start" }],
        "tobin": [{ "state": "suspects", "from": "start" }],
    }}));
    project.agent_upsert_record(&claude(), fact).unwrap();
    let change = input(RecordKind::Fact, Some("s"), json!({ "truth": false, "states": {
        "mara-voss": [{ "state": "unaware", "from": "start" }, { "state": "knows", "at_scene": "the-letter" }],
        "tobin": null,
    }}));
    project.agent_upsert_record(&claude(), change).unwrap();
    let fact = project.record::<Fact>(&slug("s")).unwrap();
    assert!(!fact.truth);
    assert_eq!(fact.states.len(), 1);
    assert_eq!(fact.states[0].changes.len(), 2);

    // Changed on disk since read: refused.
    fs::write(project.record_path::<Event>(&slug("arrival")), "id = \"arrival\"\ntitle = \"Theirs\"\n").unwrap();
    let change = event(Some("arrival"), json!({ "summary": "Mine." }));
    assert!(matches!(project.agent_upsert_record(&claude(), change), Err(Error::ChangedOnDisk(_))));
}

#[test]
fn the_writers_records_get_proposals_that_add_up() {
    let (_dir, mut project) = project();
    let id = project.create_record::<Event>("Arrival").unwrap();
    let before = file(&project, "codex/events/arrival.md");
    let mut change = event(Some("arrival"), json!({ "summary": "At dusk." }));
    change.note = "Scene 1 says dusk.".into();
    let outcome = project.agent_upsert_record(&claude(), change).unwrap();
    let WriteOutcome::Proposed { proposal, path, .. } = outcome else { panic!("{outcome:?}") };
    assert_eq!(path, PathBuf::from(format!("suggestions/{proposal}.toml")));
    assert_eq!(file(&project, "codex/events/arrival.md"), before, "the record is untouched");
    let p = project.open_record_suggestion(&proposal).unwrap();
    assert_eq!((p.target.clone(), p.path.as_str(), p.note.as_str()), (Target::Event(id.clone()), "codex/events/arrival.md", "Scene 1 says dusk."));
    assert_eq!(p.author, "agent:claude");
    assert_eq!(p.task.as_deref(), Some("Timeline pass"));
    assert_eq!(project.record_suggestion_state(&p), RecordSuggestionState::Current);
    assert!(p.proposed.contains("provenance: human"), "the proposal keeps provenance");

    // A second write builds on the first, in the same suggestion.
    let outcome = project.agent_upsert_record(&claude(), event(Some("arrival"), json!({ "participants": ["mara-voss"] })));
    assert!(matches!(&outcome, Ok(WriteOutcome::Proposed { proposal: p2, .. }) if p2 == &proposal), "{outcome:?}");
    assert_eq!(project.open_record_suggestions().0.len(), 1);
    let proposed = crate::project::story::events::event_from_entity(&crate::entity::EntityFile::parse(
        std::path::Path::new("codex/events/arrival.md"), &project.open_record_suggestion(&proposal).unwrap().proposed,
        || crate::entity::EntityMeta::new(slug("arrival"), slug("event"), "Arrival"),
    ).unwrap());
    assert_eq!((proposed.summary.as_str(), proposed.participants.as_slice()), ("At dusk.", &[slug("mara-voss")][..]));
    // The same again: nothing new.
    let again = event(Some("arrival"), json!({ "participants": ["mara-voss"] }));
    assert_eq!(project.agent_upsert_record(&claude(), again).unwrap(), WriteOutcome::Unchanged { id: id.clone() });
    // Taking every change back withdraws it.
    let back = event(Some("arrival"), json!({ "participants": null, "summary": null }));
    assert_eq!(project.agent_upsert_record(&claude(), back).unwrap(), WriteOutcome::Unchanged { id: id.clone() });
    assert!(project.open_record_suggestions().0.is_empty());

    // Confirmed records too.
    make_human::<Event>(&mut project, "arrival", Provenance::Confirmed);
    let outcome = project.agent_upsert_record(&claude(), event(Some("arrival"), json!({ "title": "Arrival at dusk" })));
    assert!(matches!(outcome, Ok(WriteOutcome::Proposed { .. })), "{outcome:?}");
}

#[test]
fn accepting_a_record_proposal_keeps_id_and_provenance() {
    let (_dir, mut project) = project();
    let id = project.create_record::<Thread>("Main").unwrap();
    make_human::<Thread>(&mut project, "main", Provenance::Confirmed);
    let mut change = input(RecordKind::Thread, Some("main"), json!({ "kind": "main", "summary": "Who Mara's father is." }));
    change.sources = vec![slug("dockside")];
    let WriteOutcome::Proposed { proposal, .. } = project.agent_upsert_record(&claude(), change).unwrap() else { panic!() };

    let diff = project.proposal_diff(&project.open_record_suggestion(&proposal).unwrap());
    let keys: Vec<&str> = diff.fields.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys, ["kind"], "provenance and source_hashes left out; summary by line");
    assert_eq!(diff.hunks.len(), 1);

    project.accept_record_suggestion(&proposal).unwrap();
    let thread = project.record::<Thread>(&id).unwrap();
    assert_eq!((thread.kind, thread.summary.as_str()), (ThreadKind::Main, "Who Mara's father is."));
    assert_eq!(thread.provenance, Provenance::Confirmed);
    assert!(thread.source_hashes.contains_key(&slug("dockside")), "the proposal carried the hashes");
    assert!(project.open_record_suggestions().0.is_empty());

    // A suggestion that changes the id, or whose record is gone, isn't accepted.
    let WriteOutcome::Proposed { proposal, .. } =
        project.agent_upsert_record(&claude(), input(RecordKind::Thread, Some("main"), json!({ "title": "Main plot" }))).unwrap()
    else {
        panic!()
    };
    let mut p = project.open_record_suggestion(&proposal).unwrap();
    p.proposed = p.proposed.replace("id = \"main\"", "id = \"other\"");
    fs::write(project.root().join(RecordSuggestion::file_path(&proposal)), p.to_toml().unwrap()).unwrap();
    let error = message(project.accept_record_suggestion(&proposal));
    assert!(error.contains("changes the id"), "{error}");
    project.delete_record::<Thread>(&id).unwrap();
    assert!(project.accept_record_suggestion(&proposal).is_err());
    assert_eq!(project.open_record_suggestions().0.len(), 1, "a refused proposal stays");
}

// ---- Sources ------------------------------------------------------------------------

#[test]
fn sources_alone_are_written_in_place_on_the_writers_records() {
    let (_dir, mut project) = project();
    let id = project.create_record::<Event>("Arrival").unwrap();
    make_human::<Event>(&mut project, "arrival", Provenance::Confirmed);
    let (dockside, letter) = (slug("dockside"), slug("the-letter"));
    let mut sourced = event(Some("arrival"), json!({ "title": "Arrival" }));
    sourced.sources = vec![dockside.clone(), letter.clone()];
    let outcome = project.agent_upsert_record(&claude(), sourced.clone()).unwrap();
    assert_eq!(outcome, WriteOutcome::Updated { id: id.clone(), path: PathBuf::from("codex/events/arrival.md") });
    let record = project.record::<Event>(&id).unwrap();
    assert_eq!(record.provenance, Provenance::Confirmed, "provenance stays");
    assert_eq!(record.source_hashes.len(), 2);
    assert!(project.open_record_suggestions().0.is_empty());
    assert_eq!(project.agent_upsert_record(&claude(), sourced.clone()).unwrap(), WriteOutcome::Unchanged { id: id.clone() });

    // A document that changed is restamped; one that's gone is dropped; the
    // others stay.
    project.save_document_prose(&dockside, "The ship came in late.").unwrap();
    project.delete_document(&letter).unwrap();
    assert_eq!(project.stale_records().len(), 1);
    project.agent_upsert_record(&claude(), sourced).unwrap();
    let record = project.record::<Event>(&id).unwrap();
    assert_eq!(record.source_hashes, [(dockside.clone(), project.document_hash(&dockside).unwrap())].into());
    assert!(project.stale_records().is_empty());

    // With another change, the hashes go in the suggestion.
    project.save_document_prose(&dockside, "Later still.").unwrap();
    let mut change = event(Some("arrival"), json!({ "summary": "Late." }));
    change.sources = vec![dockside.clone()];
    let WriteOutcome::Proposed { proposal, .. } = project.agent_upsert_record(&claude(), change).unwrap() else { panic!() };
    let proposed = crate::project::story::events::event_from_entity(&crate::entity::EntityFile::parse(
        std::path::Path::new("codex/events/arrival.md"), &project.open_record_suggestion(&proposal).unwrap().proposed,
        || crate::entity::EntityMeta::new(slug("arrival"), slug("event"), "Arrival"),
    ).unwrap());
    assert_eq!(proposed.source_hashes[&dockside], project.document_hash(&dockside).unwrap());
    assert_ne!(project.record::<Event>(&id).unwrap().source_hashes[&dockside], proposed.source_hashes[&dockside]);
    // Taking the change back, with sources: the suggestion goes, the hashes are written.
    let mut back = event(Some("arrival"), json!({ "summary": null }));
    back.sources = vec![dockside.clone()];
    let outcome = project.agent_upsert_record(&claude(), back).unwrap();
    assert!(matches!(outcome, WriteOutcome::Updated { .. }), "{outcome:?}");
    assert!(project.open_record_suggestions().0.is_empty());
    assert!(project.stale_records().is_empty());
}

#[test]
fn entities_take_sources_too() {
    let (_dir, mut project) = project();
    let dockside = slug("dockside");
    let entity = |id: Option<&str>, name: Option<&str>, fields: Value| EntityInput {
        kind: slug("character"), id: id.map(slug), name: name.map(str::to_owned),
        fields: fields.as_object().unwrap().clone().into_iter().collect(),
        changes: None, prose: None, sources: vec![dockside.clone()], note: String::new(),
    };
    // A new entity is stamped.
    project.agent_upsert_entity(&claude(), entity(None, Some("Reyes"), json!({}))).unwrap();
    let hash = project.document_hash(&dockside).unwrap();
    assert_eq!(project.entity(&slug("reyes")).unwrap().meta().source_hashes[&dockside], hash);

    // The writer's entity: sources alone are written in place.
    let mara = slug("mara-voss");
    let outcome = project.agent_upsert_entity(&claude(), entity(Some("mara-voss"), None, json!({}))).unwrap();
    assert!(matches!(outcome, WriteOutcome::Updated { .. }), "{outcome:?}");
    let meta = project.entity(&mara).unwrap().meta();
    assert_eq!((meta.provenance, meta.source_hashes.get(&dockside)), (Provenance::Human, Some(&hash)));
    assert!(project.open_record_suggestions().0.is_empty());
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.entity(&mara).unwrap().meta().source_hashes[&dockside], hash);
    // Anything else is a suggestion carrying them.
    project.save_document_prose(&dockside, "Changed.").unwrap();
    let outcome = project.agent_upsert_entity(&claude(), entity(Some("mara-voss"), None, json!({ "role": "protagonist" }))).unwrap();
    let WriteOutcome::Proposed { proposal, .. } = outcome else { panic!("{outcome:?}") };
    assert!(project.open_record_suggestion(&proposal).unwrap().proposed.contains(&project.document_hash(&dockside).unwrap()));
    assert_eq!(project.entity(&mara).unwrap().meta().source_hashes[&dockside], hash, "not yet");
    project.accept_record_suggestion(&proposal).unwrap();
    assert!(project.stale_records().iter().all(|s| s.record != RecordRef::Entity(mara.clone())));
}
