//! Story records in the project: loading, saving, ids, staleness.

use std::fs;

use serde_json::json;

use super::*;
use crate::scene::SceneMeta;
use crate::story::records::{Anchor, Change, CharacterStates, KnowledgeState, ThreadKind};
use crate::story::stale::StaleReason;
use crate::story::time::Relative;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with scenes `dockside` and `the-letter` (with prose), the
/// characters `mara-voss` and `tobin` and the location `harbour`.
fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.chapters[0].id.clone();
    for (title, prose) in [("Dockside", "The ship came in."), ("The Letter", "She opened it at last.")] {
        let id = project.create_scene(&chapter, title).unwrap();
        project.save_scene_prose(&id, prose).unwrap();
    }
    project.create_entity(&slug("character"), "Mara Voss").unwrap();
    project.create_entity(&slug("character"), "Tobin").unwrap();
    project.create_entity(&slug("location"), "Harbour").unwrap();
    (dir, project)
}

/// Create a record as the writer would, then change it as given (written
/// as is, hashes included).
fn record<R: Stored>(project: &mut Project, title: &str, change: impl FnOnce(&mut R)) -> Slug {
    let id = project.create_record::<R>(title).unwrap();
    let mut record = project.record::<R>(&id).unwrap().clone();
    change(&mut record);
    project.overwrite_record(record).unwrap();
    id
}

fn file(project: &Project, path: &str) -> String {
    fs::read_to_string(project.root().join(path)).unwrap()
}

fn write(project: &Project, path: &str, text: &str) {
    let path = project.root().join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn problems_for(project: &Project, path: &str) -> Vec<String> {
    let path = project.root().join(path);
    project.problems.iter().filter(|p| p.path == path).map(|p| p.message.clone()).collect()
}

fn after_event(id: &str) -> TimeSpec {
    TimeSpec {
        after: Some(Relative { event: Some(slug(id)), scene: None, offset: Some("1d".into()) }),
        ..TimeSpec::default()
    }
}

fn after_scene(id: &str) -> TimeSpec {
    TimeSpec {
        before: Some(Relative { event: None, scene: Some(slug(id)), offset: None }),
        ..TimeSpec::default()
    }
}

fn set_scene_time(project: &mut Project, scene: &str, time: TimeSpec) {
    let mut meta: SceneMeta = project.scene(&slug(scene)).unwrap().meta().clone();
    meta.time = Some(time);
    project.set_scene_meta(meta).unwrap();
}

const CALDER: &str = "# The reckoning of Port Calder.\nname = \"Calder Reckoning\"\nepoch_label = \"AC\"\n\n[[month]]\nname = \"Thaw\"\ndays = 30\n";

// ---- Loading ----------------------------------------------------------------

#[test]
fn records_load_with_the_project() {
    let (_dir, project) = project();
    write(&project, "timeline/events/the-wedding.toml", "id = \"the-wedding\"\ntitle = \"The wedding\"\nparticipants = [\"tobin\"]\n");
    write(&project, "knowledge/a-secret.toml", "id = \"a-secret\"\nstatement = \"A secret.\"\n\n[[state]]\nwho = \"mara-voss\"\nchanges = [ { state = \"knows\", from = \"start\" } ]\n");
    write(&project, "threads/the-inheritance.toml", "id = \"the-inheritance\"\ntitle = \"The Inheritance\"\nkind = \"main\"\n");
    write(&project, "timeline/calendars/calder.toml", CALDER);

    let project = Project::open(project.root()).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let wedding = project.record::<Event>(&slug("the-wedding")).unwrap();
    assert_eq!((wedding.title.as_str(), wedding.participants.as_slice()), ("The wedding", &[slug("tobin")][..]));
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(fact.states[0].changes, [Change::new(KnowledgeState::Knows, Anchor::Start)]);
    assert_eq!(project.record::<Thread>(&slug("the-inheritance")).unwrap().kind, ThreadKind::Main);
    assert_eq!(project.records::<Event>().len(), 1);
    assert_eq!(project.calendar_text(&slug("calder")), Some(CALDER), "the text as typed, comment and all");
    assert!(project.calendars().get(&slug("calder")).is_some());
    assert!(project.calendars().get(&slug("gregorian")).is_some(), "the built-in is there too");
    assert_eq!(project.calendar_text(&slug("gregorian")), None);
}

#[test]
fn broken_record_files_are_problems_and_left_alone() {
    let (_dir, project) = project();
    let broken = "id = \"broken\"\ntitle = [unclosed\n";
    write(&project, "timeline/events/broken.toml", broken);
    write(&project, "timeline/events/renamed.toml", "id = \"other\"\ntitle = \"Other\"\n");
    write(&project, "threads/epic.toml", "id = \"epic\"\ntitle = \"Epic\"\nkind = \"epic\"\n");
    write(&project, "knowledge/no-statement.toml", "id = \"no-statement\"\n");
    write(&project, "timeline/calendars/bad.toml", "name = \"No months\"\n");
    write(&project, "timeline/events/Not An Id.toml", "id = \"x\"\ntitle = \"X\"\n");

    let project = Project::open(project.root()).unwrap();
    assert!(project.records::<Event>().is_empty());
    assert!(project.records::<Thread>().is_empty());
    assert!(project.records::<Fact>().is_empty());
    assert!(project.calendars().get(&slug("bad")).is_none());
    assert_eq!(problems_for(&project, "timeline/events/broken.toml").len(), 1);
    let renamed = problems_for(&project, "timeline/events/renamed.toml");
    assert!(renamed[0].contains("doesn't match the file name"), "{renamed:?}");
    assert!(problems_for(&project, "threads/epic.toml")[0].contains("epic"));
    assert_eq!(problems_for(&project, "knowledge/no-statement.toml").len(), 1);
    assert!(problems_for(&project, "timeline/calendars/bad.toml")[0].contains("month"));
    assert_eq!(problems_for(&project, "timeline/events/Not An Id.toml").len(), 1);
    assert_eq!(file(&project, "timeline/events/broken.toml"), broken, "never rewritten");
}

// ---- Calendars ----------------------------------------------------------------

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

// ---- Records ------------------------------------------------------------------

#[test]
fn creating_records() {
    let (_dir, mut project) = project();
    let id = project.create_record::<Event>("  The Wedding ").unwrap();
    assert_eq!(id, slug("the-wedding"));
    let event = project.record::<Event>(&id).unwrap();
    assert_eq!((event.title.as_str(), event.provenance), ("The Wedding", Provenance::Human));
    assert_eq!(file(&project, "timeline/events/the-wedding.toml"), "id = \"the-wedding\"\ntitle = \"The Wedding\"\nprovenance = \"human\"\n");
    assert_eq!(project.create_record::<Event>("The wedding").unwrap(), slug("the-wedding-2"));
    assert_eq!(project.create_record::<Thread>("The wedding").unwrap(), slug("the-wedding"), "kinds have their own ids");
    assert_eq!(project.create_record::<Fact>("Mara's father is Hale.").unwrap(), slug("maras-father-is-hale"));
    assert_eq!(project.create_record::<Event>("!!!").unwrap(), slug("event"));
    let error = project.create_record::<Fact>(" ").unwrap_err();
    assert!(error.to_string().contains("a fact needs statement"), "{error}");
    // A file that didn't load still holds its id.
    write(&project, "timeline/events/the-run.toml", "broken = [");
    assert_eq!(project.create_record::<Event>("The run").unwrap(), slug("the-run-2"));
}

#[test]
fn new_threads_get_the_next_unused_color() {
    let (_dir, mut project) = project();
    let first = project.create_record::<Thread>("One").unwrap();
    let second = project.create_record::<Thread>("Two").unwrap();
    let color = |p: &Project, id: &Slug| p.record::<Thread>(id).unwrap().color.clone().unwrap();
    assert_eq!(color(&project, &first), "thread-1");
    assert_eq!(color(&project, &second), "thread-2");
    let mut thread = project.record::<Thread>(&first).unwrap().clone();
    thread.color = Some("thread-3".into());
    project.save_record(thread).unwrap();
    let third = project.create_record::<Thread>("Three").unwrap();
    assert_eq!(color(&project, &third), "thread-1", "the first one no thread has");
    for n in 4..=9 {
        project.create_record::<Thread>(&format!("Thread {n}")).unwrap();
    }
    let ninth = project.create_record::<Thread>("Ninth").unwrap();
    assert!(THREAD_COLORS.contains(&color(&project, &ninth).as_str()), "all taken: they go round");
}

#[test]
fn the_writers_save_makes_agent_records_human_and_keeps_hashes() {
    let (_dir, mut project) = project();
    let id = record::<Event>(&mut project, "Arrival", |e| {
        e.provenance = Provenance::Agent;
        e.source_hashes.insert(slug("dockside"), "b3:0000000000000000".into());
    });
    let mut event = project.record::<Event>(&id).unwrap().clone();
    event.summary = "She comes in on the tide.".into();
    event.source_hashes.clear();
    event.source_hashes.insert(slug("the-letter"), "b3:1111111111111111".into());
    project.save_record(event).unwrap();
    let saved = project.record::<Event>(&id).unwrap();
    assert_eq!(saved.provenance, Provenance::Human);
    assert_eq!(saved.summary, "She comes in on the tide.");
    assert_eq!(saved.source_hashes.keys().collect::<Vec<_>>(), [&slug("dockside")], "the writer's edits don't touch them");
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.record::<Event>(&id), Some(saved));

    // Unchanged: nothing written, provenance as it was.
    let id = record::<Thread>(&mut project, "Quiet", |t| t.provenance = Provenance::Agent);
    let thread = project.record::<Thread>(&id).unwrap().clone();
    fs::remove_file(project.record_path::<Thread>(&id)).unwrap();
    project.save_record(thread).unwrap();
    assert!(!project.record_path::<Thread>(&id).exists());
    assert_eq!(project.record::<Thread>(&id).unwrap().provenance, Provenance::Agent);

    // A blank title, an unknown id.
    let mut event = project.record::<Event>(&slug("arrival")).unwrap().clone();
    event.title = " ".into();
    assert!(project.save_record(event).is_err());
    assert!(project.save_record(Event::new(slug("nobody"), "Nobody")).is_err());
}

#[test]
fn unknown_keys_survive_a_save() {
    let (_dir, project) = project();
    write(&project, "timeline/events/storm.toml", "id = \"storm\"\ntitle = \"Storm\"\nweather = \"grim\"\ntime = { at = \"1182\", certainty = \"low\" }\n");
    let mut project = Project::open(project.root()).unwrap();
    let mut event = project.record::<Event>(&slug("storm")).unwrap().clone();
    event.title = "The storm".into();
    project.save_record(event).unwrap();
    let text = file(&project, "timeline/events/storm.toml");
    assert_eq!(
        text,
        "id = \"storm\"\ntitle = \"The storm\"\ntime = { at = \"1182\", certainty = \"low\" }\nprovenance = \"human\"\nweather = \"grim\"\n"
    );
}

#[test]
fn saving_over_a_change_on_disk_fails() {
    let (_dir, mut project) = project();
    let id = record::<Fact>(&mut project, "A secret.", |_| {});
    let path = project.record_path::<Fact>(&id);
    // Reformatted on disk but the same: not a conflict.
    fs::write(&path, "statement = 'A secret.'\nid = 'a-secret'\nprovenance = 'human'\ntruth = true\n").unwrap();
    let mut fact = project.record::<Fact>(&id).unwrap().clone();
    fact.truth = false;
    project.save_record(fact.clone()).unwrap();

    fs::write(&path, "id = \"a-secret\"\nstatement = \"Changed by someone else.\"\n").unwrap();
    fact.statement = "Mine.".into();
    let error = project.save_record(fact.clone()).unwrap_err();
    assert!(matches!(error, Error::ChangedOnDisk(_)), "{error}");
    assert!(file(&project, "knowledge/a-secret.toml").contains("someone else"), "nothing written");
    assert!(matches!(project.set_record_provenance::<Fact>(&id, Provenance::Confirmed), Err(Error::ChangedOnDisk(_))));

    // "Keep mine" writes anyway, provenance as given.
    fact.provenance = Provenance::Confirmed;
    project.overwrite_record(fact).unwrap();
    let kept = project.record::<Fact>(&id).unwrap();
    assert_eq!((kept.statement.as_str(), kept.provenance), ("Mine.", Provenance::Confirmed));
    assert!(file(&project, "knowledge/a-secret.toml").contains("Mine."));

    // "Reload" takes the disk version.
    fs::write(&path, "id = \"a-secret\"\nstatement = \"Theirs.\"\n").unwrap();
    project.reload_record::<Fact>(&id).unwrap();
    assert_eq!(project.record::<Fact>(&id).unwrap().statement, "Theirs.");
    fs::write(&path, "id = \"someone-else\"\nstatement = \"Theirs.\"\n").unwrap();
    assert!(project.reload_record::<Fact>(&id).is_err(), "the id must still match");
    assert_eq!(project.record::<Fact>(&id).unwrap().statement, "Theirs.");
}

#[test]
fn provenance_alone() {
    let (_dir, mut project) = project();
    let id = record::<Event>(&mut project, "Arrival", |e| e.provenance = Provenance::Agent);
    project.set_record_provenance::<Event>(&id, Provenance::Confirmed).unwrap();
    assert_eq!(project.record::<Event>(&id).unwrap().provenance, Provenance::Confirmed);
    assert!(file(&project, "timeline/events/arrival.toml").contains("provenance = \"confirmed\""));
    assert!(project.set_record_provenance::<Event>(&slug("nobody"), Provenance::Human).is_err());
}

#[test]
fn deleting_leaves_references_and_counts_them() {
    let (_dir, mut project) = project();
    let wedding = project.create_record::<Event>("The wedding").unwrap();
    record::<Event>(&mut project, "Tobin leaves", |e| {
        e.leads_to = vec![wedding.clone()];
        e.time = Some(after_event("the-wedding"));
    });
    record::<Thread>(&mut project, "Main", |t| t.events = vec![wedding.clone()]);
    record::<Fact>(&mut project, "A secret.", |f| {
        let changes = vec![Change::new(KnowledgeState::Knows, Anchor::Event(wedding.clone()))];
        f.states.push(CharacterStates { who: "mara-voss".into(), changes, extra: toml::Table::new() });
    });
    let refs = project.story_references_to(&StoryTarget::Event(wedding.clone()));
    assert_eq!(
        refs,
        [
            StoryReference::Event { event: slug("tobin-leaves"), field: "leads_to" },
            StoryReference::Event { event: slug("tobin-leaves"), field: "time" },
            StoryReference::Fact { fact: slug("a-secret"), field: "at_event" },
            StoryReference::Thread { thread: slug("main"), field: "events" },
        ]
    );
    project.delete_record::<Event>(&wedding).unwrap();
    assert!(project.record::<Event>(&wedding).is_none());
    assert!(!project.record_path::<Event>(&wedding).exists());
    assert_eq!(project.story_references_to(&StoryTarget::Event(wedding.clone())).len(), 4, "left in place");
    assert!(project.delete_record::<Event>(&wedding).is_err());
}

// ---- Ids ------------------------------------------------------------------------

#[test]
fn changing_an_event_id_updates_every_reference() {
    let (_dir, mut project) = project();
    let wedding = record::<Event>(&mut project, "The wedding", |e| e.leads_to = vec![slug("the-wedding")]);
    record::<Event>(&mut project, "Tobin leaves", |e| {
        e.leads_to = vec![slug("the-wedding")];
        e.time = Some(after_event("the-wedding"));
    });
    record::<Thread>(&mut project, "Main", |t| t.events = vec![slug("tobin-leaves"), slug("the-wedding")]);
    record::<Fact>(&mut project, "A secret.", |f| {
        let changes = vec![Change::new(KnowledgeState::Knows, Anchor::Event(slug("the-wedding")))];
        f.states.push(CharacterStates { who: "mara-voss".into(), changes, extra: toml::Table::new() });
    });
    set_scene_time(&mut project, "dockside", after_event("the-wedding"));
    let unrelated = file(&project, "manuscript/scenes/the-letter.md");

    let new = slug("the-marriage");
    let changed = project.change_record_id::<Event>(&wedding, &new).unwrap();
    assert_eq!(changed, 4, "tobin-leaves, main, a-secret, dockside");
    assert!(project.record::<Event>(&wedding).is_none());
    assert!(!project.record_path::<Event>(&wedding).exists());
    let renamed = project.record::<Event>(&new).unwrap();
    assert_eq!(renamed.leads_to, [new.clone()], "its reference to itself too");
    let leaves = project.record::<Event>(&slug("tobin-leaves")).unwrap();
    assert_eq!(leaves.leads_to, [new.clone()]);
    assert_eq!(leaves.time.as_ref().unwrap().after.as_ref().unwrap().event, Some(new.clone()));
    assert_eq!(project.record::<Thread>(&slug("main")).unwrap().events, [slug("tobin-leaves"), new.clone()]);
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(fact.states[0].changes[0].at_event, Some(new.clone()));
    let scene = project.scene(&slug("dockside")).unwrap();
    assert_eq!(scene.meta().time.as_ref().unwrap().after.as_ref().unwrap().event, Some(new.clone()));
    assert_eq!(file(&project, "manuscript/scenes/the-letter.md"), unrelated);

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.record::<Event>(&new), Some(renamed));
    assert!(project.story_references_to(&StoryTarget::Event(wedding)).is_empty());

    assert!(project.change_record_id::<Event>(&new, &slug("tobin-leaves")).is_err(), "taken");
    assert_eq!(project.change_record_id::<Event>(&new, &new).unwrap(), 0);
    assert!(project.change_record_id::<Event>(&slug("nobody"), &slug("x")).is_err());
}

#[test]
fn changing_a_thread_or_fact_id() {
    let (_dir, mut project) = project();
    let thread = project.create_record::<Thread>("Main").unwrap();
    record::<Event>(&mut project, "Arrival", |e| e.threads = vec![thread.clone()]);
    let mut meta = project.scene(&slug("dockside")).unwrap().meta().clone();
    meta.threads = vec![thread.clone(), slug("other")];
    project.set_scene_meta(meta).unwrap();

    let new = slug("the-inheritance");
    assert_eq!(project.change_record_id::<Thread>(&thread, &new).unwrap(), 2);
    assert_eq!(project.record::<Event>(&slug("arrival")).unwrap().threads, [new.clone()]);
    assert_eq!(project.scene(&slug("dockside")).unwrap().meta().threads, [new.clone(), slug("other")]);
    assert!(project.record::<Thread>(&new).is_some());

    let fact = project.create_record::<Fact>("A secret.").unwrap();
    assert_eq!(project.change_record_id::<Fact>(&fact, &slug("the-secret")).unwrap(), 0);
    assert_eq!(project.record::<Fact>(&slug("the-secret")).unwrap().id, slug("the-secret"));
    assert!(file(&project, "knowledge/the-secret.toml").starts_with("id = \"the-secret\"\n"));
}

#[test]
fn changing_a_scene_id_updates_story_records() {
    let (_dir, mut project) = project();
    let dockside = slug("dockside");
    let hash = project.scene_hash(&dockside).unwrap();
    record::<Event>(&mut project, "Arrival", |e| {
        e.depicted_in = vec![dockside.clone()];
        e.time = Some(after_scene("dockside"));
        e.source_hashes.insert(dockside.clone(), hash.clone());
    });
    record::<Fact>(&mut project, "A secret.", |f| {
        let changes = vec![Change::new(KnowledgeState::Suspects, Anchor::Scene(dockside.clone()))];
        f.states.push(CharacterStates { who: "@reader".into(), changes, extra: toml::Table::new() });
        f.source_hashes.insert(dockside.clone(), hash.clone());
    });
    record::<Thread>(&mut project, "Main", |t| {
        t.source_hashes.insert(dockside.clone(), hash.clone());
    });
    set_scene_time(&mut project, "the-letter", after_scene("dockside"));
    set_scene_time(&mut project, "dockside", after_scene("dockside"));
    let mara = slug("mara-voss");
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.source_hashes.insert(dockside.clone(), hash.clone());
    project.overwrite_entity(meta, "").unwrap();

    let new = slug("the-docks");
    project.change_scene_id(&dockside, &new).unwrap();
    let arrival = project.record::<Event>(&slug("arrival")).unwrap();
    assert_eq!(arrival.depicted_in, [new.clone()]);
    assert_eq!(arrival.time.as_ref().unwrap().before.as_ref().unwrap().scene, Some(new.clone()));
    assert_eq!(arrival.source_hashes.get(&new), Some(&hash));
    assert!(!arrival.source_hashes.contains_key(&dockside));
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(fact.states[0].changes[0].at_scene, Some(new.clone()));
    assert!(fact.source_hashes.contains_key(&new));
    assert!(project.record::<Thread>(&slug("main")).unwrap().source_hashes.contains_key(&new));
    let scene_ref = |p: &Project, s: &Slug| p.scene(s).unwrap().meta().time.as_ref().unwrap().before.as_ref().unwrap().scene.clone();
    assert_eq!(scene_ref(&project, &slug("the-letter")), Some(new.clone()));
    assert_eq!(scene_ref(&project, &new), Some(new.clone()), "its own time, relative to itself");
    assert!(project.entity(&mara).unwrap().meta().source_hashes.contains_key(&new));
    assert!(project.stale_records().is_empty(), "the hashes moved with the scene");

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.record::<Event>(&slug("arrival")), Some(arrival));
    assert_eq!(scene_ref(&reopened, &new), Some(new.clone()));
}

#[test]
fn changing_an_entity_id_updates_story_records() {
    let (_dir, mut project) = project();
    let (mara, harbour) = (slug("mara-voss"), slug("harbour"));
    record::<Event>(&mut project, "Arrival", |e| {
        e.participants = vec![mara.clone(), slug("tobin")];
        e.location = Some(harbour.clone());
    });
    record::<Fact>(&mut project, "A secret.", |f| {
        let mut change = Change::new(KnowledgeState::Knows, Anchor::Start);
        change.source = Some("mara-voss".into());
        let mut gossip = Change::new(KnowledgeState::Suspects, Anchor::Start);
        gossip.source = Some("mara-voss's letter".into());
        f.states.push(CharacterStates { who: "mara-voss".into(), changes: vec![gossip], extra: toml::Table::new() });
        f.states.push(CharacterStates { who: "tobin".into(), changes: vec![change], extra: toml::Table::new() });
    });
    let refs = project.story_references_to(&StoryTarget::Entity(mara.clone()));
    assert_eq!(
        refs,
        [
            StoryReference::Event { event: slug("arrival"), field: "participants" },
            StoryReference::Fact { fact: slug("a-secret"), field: "source" },
            StoryReference::Fact { fact: slug("a-secret"), field: "who" },
        ]
    );

    let new = slug("mara");
    assert_eq!(project.change_entity_id(&mara, &new).unwrap(), 3);
    let arrival = project.record::<Event>(&slug("arrival")).unwrap();
    assert_eq!(arrival.participants, [new.clone(), slug("tobin")]);
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(fact.states[0].who, "mara");
    assert_eq!(fact.states[1].changes[0].source.as_deref(), Some("mara"));
    assert_eq!(fact.states[0].changes[0].source.as_deref(), Some("mara-voss's letter"), "free text stays");

    project.change_entity_id(&harbour, &slug("the-harbour")).unwrap();
    assert_eq!(project.record::<Event>(&slug("arrival")).unwrap().location, Some(slug("the-harbour")));
}

#[test]
fn changing_a_calendar_id_updates_every_calendar_key() {
    let (_dir, mut project) = project();
    let calder = slug("calder");
    project.save_calendar_text(&calder, CALDER).unwrap();
    let epoch = "name = \"Old Reckoning\"\nepoch = { at = \"1-01-21\", calendar = \"calder\" }   # where it starts\n\n[[month]]\nname = \"One\"\ndays = 10\n";
    project.save_calendar_text(&slug("old"), epoch).unwrap();
    project.set_default_calendar(Some(&calder)).unwrap();
    let time = TimeSpec { calendar: Some(calder.clone()), ..TimeSpec::at("1182") };
    record::<Event>(&mut project, "Arrival", |e| e.time = Some(time.clone()));
    set_scene_time(&mut project, "dockside", time.clone());
    let mara = slug("mara-voss");
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.set_field("born", Some(json!({ "at": "1158-11-02", "calendar": "calder" })));
    meta.set_field("role", Some(json!("protagonist")));
    project.overwrite_entity(meta, "").unwrap();

    let refs = project.story_references_to(&StoryTarget::Calendar(calder.clone()));
    assert_eq!(
        refs,
        [
            StoryReference::Event { event: slug("arrival"), field: "time" },
            StoryReference::Scene { scene: slug("dockside"), field: "time" },
            StoryReference::Entity { entity: mara.clone(), field: "born".into() },
            StoryReference::Calendar { calendar: slug("old"), field: "epoch" },
            StoryReference::Manifest,
        ]
    );

    let new = slug("port-calder");
    assert_eq!(project.change_calendar_id(&calder, &new).unwrap(), 5);
    assert!(project.calendars().get(&calder).is_none());
    assert_eq!(project.calendar_text(&new), Some(CALDER));
    assert!(!project.calendar_path(&calder).exists());
    assert_eq!(project.calendars().default_id(), &new);
    assert_eq!(project.manifest.timeline.calendar, Some(new.clone()));
    let calendar_of = |t: &Option<TimeSpec>| t.as_ref().unwrap().calendar.clone();
    assert_eq!(calendar_of(&project.record::<Event>(&slug("arrival")).unwrap().time), Some(new.clone()));
    assert_eq!(calendar_of(&project.scene(&slug("dockside")).unwrap().meta().time), Some(new.clone()));
    assert_eq!(project.entity(&mara).unwrap().meta().field("born"), Some(json!({ "at": "1158-11-02", "calendar": "port-calder" })));
    assert_eq!(
        project.calendar_text(&slug("old")).unwrap(),
        epoch.replace("calendar = \"calder\"", "calendar = \"port-calder\""),
        "the rest of the text as typed"
    );

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.calendars().default_id(), &new);
    assert!(project.change_calendar_id(&new, &slug("gregorian")).is_err(), "the built-in's id is taken");
    assert!(project.change_calendar_id(&slug("gregorian"), &slug("mine")).is_err(), "the built-in has no file");
}

#[test]
fn an_id_change_checks_every_file_first() {
    let (_dir, mut project) = project();
    let thread = project.create_record::<Thread>("Main").unwrap();
    record::<Event>(&mut project, "Arrival", |e| e.threads = vec![thread.clone()]);
    record::<Event>(&mut project, "Departure", |e| e.threads = vec![thread.clone()]);
    let path = project.record_path::<Event>(&slug("departure"));
    fs::write(&path, "id = \"departure\"\ntitle = \"Changed outside\"\nthreads = [\"main\"]\n").unwrap();

    let error = project.change_record_id::<Thread>(&thread, &slug("the-main")).unwrap_err();
    assert!(matches!(error, Error::ChangedOnDisk(ref p) if p == &path), "{error}");
    assert!(project.record::<Thread>(&thread).is_some(), "nothing changed");
    assert!(project.record_path::<Thread>(&thread).exists());
    assert!(file(&project, "timeline/events/arrival.toml").contains("threads = [\"main\"]"));

    // Scenes and sheets too.
    let dockside = slug("dockside");
    record::<Fact>(&mut project, "A secret.", |f| {
        f.source_hashes.insert(dockside.clone(), "b3:0000000000000000".into());
    });
    let mut meta = project.entity(&slug("tobin")).unwrap().meta().clone();
    meta.source_hashes.insert(dockside.clone(), "b3:0000000000000000".into());
    project.overwrite_entity(meta, "").unwrap();
    let sheet = project.entity_path(&slug("tobin")).unwrap();
    fs::write(&sheet, fs::read_to_string(&sheet).unwrap() + "Edited outside.\n").unwrap();
    assert!(matches!(project.change_scene_id(&dockside, &slug("docks")), Err(Error::ChangedOnDisk(_))));
    assert!(project.scene(&dockside).is_some());
    assert!(project.record::<Fact>(&slug("a-secret")).unwrap().source_hashes.contains_key(&dockside));
}

// ---- Derived ----------------------------------------------------------------------

#[test]
fn resolving_a_time_names_what_is_missing() {
    let (_dir, mut project) = project();
    let error = project.resolve_time(&after_event("nobody")).unwrap_err();
    assert!(error.contains("event nobody, which doesn't exist"), "{error}");
    let error = project.resolve_time(&after_scene("nowhere")).unwrap_err();
    assert!(error.contains("scene nowhere, which doesn't exist"), "{error}");
    let time = TimeSpec { calendar: Some(slug("calder")), ..TimeSpec::at("1182") };
    let error = project.resolve_time(&time).unwrap_err();
    assert!(error.contains("no calendar calder") && error.contains("gregorian"), "{error}");
    project.create_record::<Event>("Undated").unwrap();
    let error = project.resolve_time(&after_event("undated")).unwrap_err();
    assert!(error.contains("which has no time"), "{error}");
}

#[test]
fn resolving_a_relative_time_goes_through_the_timeline() {
    let (_dir, mut project) = project();
    record::<Event>(&mut project, "The wedding", |e| e.time = Some(TimeSpec::at("1181-09-01")));
    let wedding = project.resolve_time(&TimeSpec::at("1181-09-01")).unwrap();
    let after = project.resolve_time(&after_event("the-wedding")).unwrap();
    assert_eq!(after, wedding.shifted(86_400));
    set_scene_time(&mut project, "dockside", TimeSpec::at("1181-09-03"));
    let scene = project.resolve_time(&TimeSpec::at("1181-09-03")).unwrap();
    let before = project.resolve_time(&after_scene("dockside")).unwrap();
    assert_eq!(before, scene, "no offset");
    assert!(project.resolve_time(&TimeSpec::at("1181-13")).is_err(), "no month 13");
}

#[test]
fn the_timeline_and_knowledge_come_from_the_project() {
    let (_dir, mut project) = project();
    let wedding = record::<Event>(&mut project, "The wedding", |e| {
        e.time = Some(TimeSpec::at("1181-09-01"));
        e.depicted_in = vec![slug("the-letter")];
    });
    record::<Event>(&mut project, "Undated", |_| {});
    set_scene_time(&mut project, "dockside", TimeSpec::at("1181-08"));
    let timeline = project.timeline();
    let dated: Vec<TimeRef> = timeline.story.iter().filter(|i| i.span.is_some()).map(|i| i.item.clone()).collect();
    assert_eq!(
        dated,
        [TimeRef::Scene(slug("dockside")), TimeRef::Scene(slug("the-letter")), TimeRef::Event(wedding.clone())],
        "the letter takes the wedding's time; a tie puts the scene first"
    );
    record::<Fact>(&mut project, "A secret.", |f| {
        let changes = vec![Change::new(KnowledgeState::Knows, Anchor::Event(wedding.clone()))];
        f.states.push(CharacterStates { who: "mara-voss".into(), changes, extra: toml::Table::new() });
    });
    let knowledge = project.knowledge(Order::Reading, &timeline);
    let step = knowledge.step_of(&crate::story::knowledge::Step::Scene(slug("the-letter"))).unwrap();
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(knowledge.cell(fact, "mara-voss", step).state, KnowledgeState::Knows);
}

// ---- Staleness --------------------------------------------------------------------

#[test]
fn records_go_stale_when_their_scenes_change_or_go() {
    let (_dir, mut project) = project();
    let (dockside, letter) = (slug("dockside"), slug("the-letter"));
    let hash = project.scene_hash(&dockside).unwrap();
    assert_eq!(hash, prose_hash("The ship came in."));
    assert_eq!(project.scene_hash(&slug("nowhere")), None);
    let letter_hash = project.scene_hash(&letter).unwrap();
    let arrival = record::<Event>(&mut project, "Arrival", |e| {
        e.provenance = Provenance::Agent;
        e.source_hashes.insert(dockside.clone(), hash.clone());
        e.source_hashes.insert(letter.clone(), letter_hash.clone());
    });
    let thread = record::<Thread>(&mut project, "Main", |t| {
        t.source_hashes.insert(letter.clone(), letter_hash.clone());
    });
    let mara = slug("mara-voss");
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.source_hashes.insert(dockside.clone(), hash.clone());
    project.overwrite_entity(meta, "").unwrap();
    assert!(project.stale_records().is_empty());
    assert_eq!(project.based_on(&dockside), [RecordRef::Entity(mara.clone()), RecordRef::Event(arrival.clone())]);

    // Changing the frontmatter isn't changing the scene.
    let mut meta = project.scene(&dockside).unwrap().meta().clone();
    meta.synopsis = "Arrival.".into();
    project.set_scene_meta(meta).unwrap();
    assert!(project.stale_records().is_empty());

    project.save_scene_prose(&dockside, "The ship came in late.").unwrap();
    project.delete_scene(&letter).unwrap();
    let stale = project.stale_records();
    assert_eq!(
        stale,
        [
            StaleRecord { record: RecordRef::Entity(mara.clone()), scenes: vec![(dockside.clone(), StaleReason::Changed)] },
            StaleRecord {
                record: RecordRef::Event(arrival.clone()),
                scenes: vec![(dockside.clone(), StaleReason::Changed), (letter.clone(), StaleReason::Missing)]
            },
            StaleRecord { record: RecordRef::Thread(thread.clone()), scenes: vec![(letter.clone(), StaleReason::Missing)] },
        ]
    );
    assert_eq!(project.staleness(&RecordRef::Event(arrival.clone())), Some(stale[1].clone()));
    assert_eq!(project.staleness(&RecordRef::Fact(slug("nothing"))), None);

    // Marking up to date restamps and drops, and keeps provenance.
    project.mark_up_to_date(&RecordRef::Event(arrival.clone())).unwrap();
    let event = project.record::<Event>(&arrival).unwrap();
    assert_eq!(event.provenance, Provenance::Agent);
    assert_eq!(event.source_hashes, [(dockside.clone(), project.scene_hash(&dockside).unwrap())].into());
    project.mark_up_to_date(&RecordRef::Entity(mara.clone())).unwrap();
    assert_eq!(project.entity(&mara).unwrap().meta().provenance, Provenance::Human);
    project.mark_up_to_date(&RecordRef::Thread(thread.clone())).unwrap();
    assert!(project.record::<Thread>(&thread).unwrap().source_hashes.is_empty());
    assert!(project.stale_records().is_empty());
    assert!(project.mark_up_to_date(&RecordRef::Fact(slug("nothing"))).is_err());

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.stale_records().is_empty());
    assert_eq!(reopened.based_on(&dockside).len(), 2);
}
