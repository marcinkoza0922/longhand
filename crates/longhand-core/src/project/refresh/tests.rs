//! Picking up changes from outside: what `refresh` notices, and what it
//! leaves alone.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use super::super::*;
use super::ExternalChanges;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind, Status};

const PROSE: &str = "Mara Voss came in on the evening tide. Nobody was waiting. The captain watched from the Gull.";

fn temp_project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("Novel"), "My Novel").unwrap();
    (dir, project)
}

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn first_scene(project: &Project) -> Slug {
    project.structure.chapters[0].scenes[0].clone()
}

/// A project whose first scene holds [`PROSE`] with a comment on "evening
/// tide", and a character "Mara Voss". Refreshed once, so changes start
/// from here.
fn project_with_content() -> (tempfile::TempDir, Project, Slug, Slug) {
    let (dir, mut project) = temp_project();
    let scene = first_scene(&project);
    project.save_scene_prose(&scene, PROSE).unwrap();
    comment(&mut project, &scene, 25..37, "Which tide?");
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    assert!(project.refresh().is_empty());
    (dir, project, scene, mara)
}

/// Comment on `range` of the scene's saved prose, and save. Returns its id.
fn comment(project: &mut Project, scene: &Slug, range: std::ops::Range<usize>, body: &str) -> String {
    let prose = project.scene(scene).unwrap().prose().to_owned();
    let mut set = project.annotations(scene);
    let mut annotation = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    annotation.body = body.into();
    let id = set.add(annotation, Some(range), &prose);
    project.set_annotations(scene, set).unwrap();
    id
}

fn replace_in(path: &Path, from: &str, to: &str) {
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{from:?} not in {text:?}");
    fs::write(path, text.replace(from, to)).unwrap();
}

fn problems_for<'a>(project: &'a Project, path: &Path) -> Vec<&'a str> {
    project.problems.iter().filter(|p| p.path == path).map(|p| p.message.as_str()).collect()
}

#[test]
fn own_writes_are_not_changes() {
    let (_dir, mut project) = temp_project();
    assert!(project.refresh().is_empty(), "right after opening");
    let scene = first_scene(&project);
    project.save_scene_prose(&scene, PROSE).unwrap();
    comment(&mut project, &scene, 0..9, "Her full name?");
    let chapter = project.create_chapter("Chapter 2").unwrap();
    project.create_scene(&chapter, "Arrival").unwrap();
    project.rename_scene(&scene, "The tide").unwrap();
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.aliases = vec!["Mara".into()];
    project.save_entity(meta, "Harbour pilot.").unwrap();
    let ship = project.create_entity_type("Ship").unwrap();
    let mut ty = project.entity_type(&ship).unwrap().clone();
    ty.name = "Vessel".into();
    project.save_entity_type(&ship, ty).unwrap();
    project.add_to_dictionary("Voss").unwrap();
    project.change_entity_id(&mara, &slug("mara")).unwrap();

    assert_eq!(project.refresh(), ExternalChanges::default());
    assert!(project.refresh().is_empty());
    assert!(project.problems.is_empty(), "{:?}", project.problems);
}

#[test]
fn reformatting_a_toml_file_is_not_a_change() {
    let (_dir, mut project) = temp_project();
    project.refresh();
    let path = project.entity_type_path(&slug("character"));
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("# Characters, hand-edited.\n\n{text}\n\n")).unwrap();
    let structure = project.root().join(STRUCTURE_FILE);
    let text = fs::read_to_string(&structure).unwrap();
    fs::write(&structure, format!("{text}\n# a note\n")).unwrap();
    assert!(project.refresh().is_empty());
}

#[test]
fn a_scene_edited_outside_is_reloaded_and_its_annotations_follow() {
    let (_dir, mut project, scene, mara) = project_with_content();
    replace_in(&project.scene_path(&scene), "Mara Voss came", "At dusk, Mara Voss came");

    let changes = project.refresh();
    assert_eq!(changes.scenes, [scene.clone()].into());
    assert!(changes.annotations.is_empty(), "the annotations file didn't change: {changes:?}");
    let prose = project.scene(&scene).unwrap().prose().to_owned();
    assert!(prose.starts_with("At dusk, Mara"));
    assert_eq!(project.scene_word_count(&scene), 19);
    let set = project.annotations(&scene);
    let range = set.iter().next().unwrap().1.unwrap().clone();
    assert_eq!(&prose[range], "evening tide", "re-attached to the new prose");
    assert_eq!(project.mentions().scenes_mentioning(&mara), [(scene.clone(), 1)]);

    // Saving from here is no conflict: the project holds what's on disk.
    project.save_scene_prose(&scene, &format!("{prose} The end.")).unwrap();
    assert!(project.refresh().is_empty());
}

#[test]
fn scenes_added_and_removed_outside() {
    let (_dir, mut project, scene, _) = project_with_content();
    let root = project.root().to_path_buf();
    fs::write(root.join(SCENES_DIR).join("harbour.md"), "---\nid: harbour\ntitle: Harbour\n---\n\nThe Gull.").unwrap();
    let notes = "{\"id\":\"x1\",\"kind\":\"comment\",\"anchor\":{\"quote\":\"Gull\"},\"body\":\"Which ship?\"}\n";
    fs::write(project.annotations_path(&slug("harbour")), notes).unwrap();

    let changes = project.refresh();
    assert_eq!(changes.scenes, [slug("harbour")].into());
    assert_eq!(changes.annotations, [slug("harbour")].into());
    assert_eq!(project.scene(&slug("harbour")).unwrap().meta().title, "Harbour");
    assert_eq!(project.annotations(&slug("harbour")).range("x1"), Some(4..8));
    assert_eq!(project.unplaced_scenes(), [&slug("harbour")]);

    fs::remove_file(project.scene_path(&scene)).unwrap();
    let changes = project.refresh();
    assert_eq!(changes.scenes, [scene.clone()].into());
    assert_eq!(changes.annotations, [scene.clone()].into());
    assert!(project.scene(&scene).is_none());
    assert!(project.annotations(&scene).is_empty());
    assert_eq!(problems_for(&project, &project.scene_path(&scene)).len(), 1, "structure.toml still lists it");
    let notes = project.annotations_path(&scene);
    assert_eq!(problems_for(&project, &notes).len(), 1, "{:?}", project.problems);
}

#[test]
fn entities_added_changed_and_removed_outside() {
    let (_dir, mut project, scene, mara) = project_with_content();
    let root = project.root().to_path_buf();
    let reyes_path = root.join("bible/characters/reyes.md");
    fs::write(&reyes_path, "---\nid: reyes\ntype: character\nname: Reyes\naliases: [The captain]\n---\n\nOld.").unwrap();

    let changes = project.refresh();
    assert_eq!(changes.entities, [slug("reyes")].into());
    assert_eq!(project.entity(&slug("reyes")).unwrap().meta().name, "Reyes");
    assert_eq!(project.mentions().scenes_mentioning(&slug("reyes")), [(scene.clone(), 1)], "the linker knows the name");

    // Prose only.
    replace_in(&reyes_path, "Old.", "Older.");
    assert_eq!(project.refresh().entities, [slug("reyes")].into());
    assert_eq!(project.entity(&slug("reyes")).unwrap().prose(), "Older.");

    // A name.
    replace_in(&project.entity_path(&mara).unwrap(), "name: Mara Voss", "name: Mara");
    assert_eq!(project.refresh().entities, [mara.clone()].into());
    assert_eq!(project.linker().find("Mara Voss").len(), 1);
    assert_eq!(project.linker().find("Mara Voss")[0].range, 0..4);

    fs::remove_file(&reyes_path).unwrap();
    assert_eq!(project.refresh().entities, [slug("reyes")].into());
    assert!(project.entity(&slug("reyes")).is_none());
    assert!(project.mentions().scenes_mentioning(&slug("reyes")).is_empty());
}

#[test]
fn broken_files_are_reported_and_the_old_version_kept() {
    let (_dir, mut project, scene, mara) = project_with_content();
    let path = project.entity_path(&mara).unwrap();
    let good = fs::read_to_string(&path).unwrap();
    fs::write(&path, "---\nid: [unclosed\n---\nText").unwrap();

    let changes = project.refresh();
    assert!(changes.is_empty(), "{changes:?}");
    assert_eq!(problems_for(&project, &path).len(), 1);
    assert_eq!(project.entity(&mara).unwrap().meta().name, "Mara Voss");
    // Reported once, not once per refresh.
    project.refresh();
    assert_eq!(problems_for(&project, &path).len(), 1);

    // An id that no longer matches the file name: skipped, reported.
    fs::write(&path, good.replace("id: mara-voss", "id: someone-else")).unwrap();
    assert!(project.refresh().is_empty());
    assert!(problems_for(&project, &path)[0].contains("doesn't match the file name"));

    // Fixed: the problem goes.
    fs::write(&path, good.replace("Mara Voss", "Mara")).unwrap();
    assert_eq!(project.refresh().entities, [mara.clone()].into());
    assert!(problems_for(&project, &path).is_empty());

    // A bad line in an annotations file replaces that file's problems.
    let notes = project.annotations_path(&scene);
    let text = fs::read_to_string(&notes).unwrap();
    fs::write(&notes, format!("{text}{{oops\n{{oops\n")).unwrap();
    assert_eq!(project.refresh().annotations, [scene.clone()].into());
    assert_eq!(problems_for(&project, &notes).len(), 2);
    fs::write(&notes, format!("{text}{{oops\n")).unwrap();
    project.refresh();
    assert_eq!(problems_for(&project, &notes).len(), 1);
    assert_eq!(project.annotations(&scene).iter().count(), 1, "the good line still loads");
}

#[test]
fn types_structure_and_manifest() {
    let (_dir, mut project) = temp_project();
    project.refresh();
    let root = project.root().to_path_buf();

    fs::write(root.join("bible/types/ship.toml"), "name = \"Ship\"\nplural = \"ships\"\n").unwrap();
    replace_in(&project.entity_type_path(&slug("item")), "name = \"Item\"", "name = \"Object\"");
    fs::remove_file(project.entity_type_path(&slug("concept"))).unwrap();
    let changes = project.refresh();
    assert_eq!(changes.entity_types, [slug("concept"), slug("item"), slug("ship")].into());
    assert_eq!(project.entity_type(&slug("item")).unwrap().name, "Object");
    assert!(project.entity_type(&slug("concept")).is_none());
    // Sheets of a new type are found.
    fs::create_dir_all(root.join("bible/ships")).unwrap();
    fs::write(root.join("bible/ships/gull.md"), "---\nid: gull\ntype: ship\nname: The Gull\n---\n").unwrap();
    assert_eq!(project.refresh().entities, [slug("gull")].into());

    let structure = root.join(STRUCTURE_FILE);
    replace_in(&structure, "title = \"Chapter 1\"", "title = \"Arrivals\"");
    let changes = project.refresh();
    assert!(changes.structure && changes.entities.is_empty(), "{changes:?}");
    assert_eq!(project.structure.chapters[0].title, "Arrivals");
    fs::write(&structure, "[[chapters]\nid = ").unwrap();
    assert!(!project.refresh().structure);
    assert_eq!(problems_for(&project, &structure).len(), 1);
    assert_eq!(project.structure.chapters[0].title, "Arrivals", "kept");
    fs::remove_file(&structure).unwrap();
    assert!(!project.refresh().structure, "a missing structure.toml is left alone");
    assert_eq!(project.structure.chapters.len(), 1);

    let manifest = root.join(MANIFEST_FILE);
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, format!("{text}\n[language]\ndictionary = [\"Voss\"]\n")).unwrap();
    assert!(project.refresh().manifest);
    assert_eq!(project.manifest.language.dictionary, ["Voss"]);
}

#[test]
fn proposals_only_set_the_flag() {
    let (_dir, mut project) = temp_project();
    assert!(!project.refresh().proposals);
    let dir = project.root().join(crate::proposal::PROPOSALS_DIR);
    fs::write(dir.join(".p-1.toml.123.tmp"), "half written").unwrap();
    assert!(!project.refresh().proposals, "temp files don't count");
    fs::write(dir.join("p-1.toml"), "id = \"p-1\"").unwrap();
    let changes = project.refresh();
    assert_eq!(changes, ExternalChanges { proposals: true, ..Default::default() });
    assert!(!project.refresh().proposals);
    fs::remove_file(dir.join("p-1.toml")).unwrap();
    assert!(project.refresh().proposals);
}

#[test]
fn files_whose_stat_is_unchanged_are_not_read_again() {
    let (_dir, mut project, scene, _) = project_with_content();
    let path = project.scene_path(&scene);
    let an_hour_ago = SystemTime::now() - Duration::from_secs(3600);
    let set_time = |path: &Path| {
        fs::File::options().write(true).open(path).unwrap().set_modified(an_hour_ago).unwrap();
    };
    set_time(&path);
    assert!(project.refresh().is_empty());

    // Same length, same time, same file: not read, so not noticed.
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("Nobody", "Nobidy")).unwrap();
    set_time(&path);
    assert!(project.refresh().is_empty());
    // Any other change to the stat is.
    fs::write(&path, text.replace("Nobody", "Nobidy")).unwrap();
    assert_eq!(project.refresh().scenes, [scene].into());
}

#[test]
fn two_processes_writing_one_annotations_file_merge() {
    let (_dir, mut gui, scene, _) = project_with_content();
    let mut agent = Project::open(gui.root()).unwrap();
    let first = gui.annotations(&scene).iter().next().unwrap().0.id.clone();

    // Each adds a comment without having seen the other's.
    let mine = comment(&mut gui, &scene, 0..9, "Her full name?");
    let theirs = comment(&mut agent, &scene, 88..92, "Which ship?");
    let ids = |p: &Project| p.annotations(&scene).iter().map(|(a, _)| a.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&agent), [first.clone(), mine.clone(), theirs.clone()], "the agent merged the GUI's in");

    // The GUI resolves its first comment without refreshing: the agent's
    // comment survives, and the resolve goes through.
    let mut set = gui.annotations(&scene);
    set.set_status(&first, Status::Resolved);
    gui.set_annotations(&scene, set).unwrap();
    assert_eq!(ids(&gui), [first.clone(), mine.clone(), theirs.clone()]);
    assert_eq!(gui.annotations(&scene).get(&first).unwrap().status, Status::Resolved);

    // The agent picks the resolve up; nothing more to merge for the GUI.
    let changes = agent.refresh();
    assert_eq!(changes.annotations, [scene.clone()].into());
    assert_eq!(agent.annotations(&scene).get(&first).unwrap().status, Status::Resolved);
    assert!(gui.refresh().is_empty());
    let reopened = Project::open(gui.root()).unwrap();
    assert_eq!(reopened.annotations(&scene), gui.annotations(&scene));

    // Deleted by the agent, unchanged by the GUI: deleted.
    let mut set = agent.annotations(&scene);
    set.remove(&mine);
    agent.set_annotations(&scene, set).unwrap();
    let mut set = gui.annotations(&scene);
    set.update(&theirs, |a| a.body = "Which ship? The Gull?".into());
    gui.set_annotations(&scene, set).unwrap();
    assert_eq!(ids(&gui), [first, theirs.clone()]);
    assert_eq!(gui.annotations(&scene).get(&theirs).unwrap().body, "Which ship? The Gull?");
}

#[test]
fn agent_writes_are_own_writes_too() {
    use crate::agent::{Agent, AnnotationInput, EntityInput};
    let (_dir, mut project, scene, mara) = project_with_content();
    let agent = Agent { name: "claude".into(), task: None };
    let entity = |kind: &str, id: Option<&str>, name: &str| EntityInput {
        kind: slug(kind),
        id: id.map(slug),
        name: Some(name.into()),
        fields: Default::default(),
        prose: Some("From the agent.".into()),
        sources: Vec::new(),
        note: String::new(),
    };
    // A new entity, then a change to it (still `agent`): written.
    project.agent_upsert_entity(&agent, entity("character", None, "Reyes")).unwrap();
    project.agent_upsert_entity(&agent, entity("character", Some("reyes"), "Captain Reyes")).unwrap();
    // A new type.
    let mut ship = project.entity_type(&slug("item")).unwrap().clone();
    ship.name = "Ship".into();
    ship.plural = slug("ships");
    project.agent_upsert_entity_type(&agent, &slug("ship"), ship, "").unwrap();
    project.agent_upsert_entity(&agent, entity("ship", None, "The Gull")).unwrap();
    // An annotation.
    let note = AnnotationInput {
        scene: scene.clone(),
        kind: Kind::Comment,
        quote: "Nobody was waiting".into(),
        paragraph: None,
        occurrence: None,
        body: "Really?".into(),
        replacement: None,
        target: None,
        reply_to: None,
    };
    project.agent_add_annotation(&agent, note).unwrap();
    assert!(project.refresh().is_empty());

    // A change to the writer's entity is a proposal: only that flag.
    project.agent_upsert_entity(&agent, entity("character", Some(mara.as_str()), "Mara")).unwrap();
    assert_eq!(project.refresh(), ExternalChanges { proposals: true, ..Default::default() });
    assert!(project.problems.is_empty(), "{:?}", project.problems);
}

// ---- Story records ------------------------------------------------------------

#[test]
fn story_records_follow_external_changes() {
    use crate::story::{Event, Fact, Thread};
    let (_dir, mut project, _scene, _mara) = project_with_content();
    let arrival = project.create_record::<Event>("Arrival").unwrap();
    assert!(project.refresh().is_empty());
    let path = project.record_path::<Event>(&arrival);

    // Reformatted: not a change.
    fs::write(&path, "title = 'Arrival'\nid = 'arrival'\n\nprovenance = 'human'\n").unwrap();
    assert!(project.refresh().is_empty());

    fs::write(&path, "id = \"arrival\"\ntitle = \"Arrival at dusk\"\n").unwrap();
    let fact = project.root().join("knowledge/a-secret.toml");
    fs::write(&fact, "id = \"a-secret\"\nstatement = \"A secret.\"\n").unwrap();
    let changes = project.refresh();
    assert_eq!(
        changes,
        ExternalChanges { events: [arrival.clone()].into(), facts: [slug("a-secret")].into(), ..Default::default() }
    );
    assert_eq!(project.record::<Event>(&arrival).unwrap().title, "Arrival at dusk");
    assert!(project.record::<Fact>(&slug("a-secret")).is_some());

    // Broken: reported, and the last good version stays.
    fs::write(&path, "id = \"arrival\"\ntitle = [\n").unwrap();
    assert!(project.refresh().is_empty());
    assert_eq!(problems_for(&project, &path).len(), 1);
    assert_eq!(project.record::<Event>(&arrival).unwrap().title, "Arrival at dusk");
    fs::write(&path, "id = \"other\"\ntitle = \"Other\"\n").unwrap();
    project.refresh();
    assert!(problems_for(&project, &path)[0].contains("doesn't match the file name"));
    fs::write(&path, "id = \"arrival\"\ntitle = \"Arrival\"\n").unwrap();
    assert_eq!(project.refresh().events, [arrival.clone()].into());
    assert!(problems_for(&project, &path).is_empty());

    // A broken file that goes away takes its problem with it.
    let broken = project.root().join("threads/broken.toml");
    fs::write(&broken, "nope").unwrap();
    project.refresh();
    assert_eq!(problems_for(&project, &broken).len(), 1);
    fs::remove_file(&broken).unwrap();
    project.refresh();
    assert!(problems_for(&project, &broken).is_empty());

    // Removed.
    fs::remove_file(&fact).unwrap();
    let thread = project.root().join("threads/main.toml");
    fs::write(&thread, "id = \"main\"\ntitle = \"Main\"\n").unwrap();
    let changes = project.refresh();
    assert_eq!(
        changes,
        ExternalChanges { facts: [slug("a-secret")].into(), threads: [slug("main")].into(), ..Default::default() }
    );
    assert!(project.record::<Fact>(&slug("a-secret")).is_none());
    assert!(project.record::<Thread>(&slug("main")).is_some());
    assert!(project.problems.is_empty(), "{:?}", project.problems);
}

#[test]
fn calendars_follow_external_changes() {
    let (_dir, mut project, _scene, _mara) = project_with_content();
    let calder = slug("calder");
    let path = project.calendar_path(&calder);
    let text = "name = \"Calder\"\n\n[[month]]\nname = \"Thaw\"\ndays = 30\n";
    fs::write(&path, text).unwrap();
    assert_eq!(project.refresh(), ExternalChanges { calendars: [calder.clone()].into(), ..Default::default() });
    assert_eq!(project.calendar_text(&calder), Some(text));
    assert!(project.calendars().get(&calder).is_some());

    // The default, set in the manifest from outside.
    let manifest = project.root().join("longhand.toml");
    let with_default = fs::read_to_string(&manifest).unwrap() + "\n[timeline]\ncalendar = \"calder\"\n";
    fs::write(&manifest, with_default).unwrap();
    assert_eq!(project.refresh(), ExternalChanges { manifest: true, ..Default::default() });
    assert_eq!(project.calendars().default_id(), &calder);

    // Calendars compare as text: a comment is a change (it's the writer's text).
    let commented = format!("# Port Calder.\n{text}");
    fs::write(&path, &commented).unwrap();
    assert_eq!(project.refresh().calendars, [calder.clone()].into());
    assert_eq!(project.calendar_text(&calder), Some(commented.as_str()));

    fs::write(&path, "name = \"No months\"\n").unwrap();
    assert!(project.refresh().is_empty());
    assert_eq!(problems_for(&project, &path).len(), 1);
    assert_eq!(project.calendar_text(&calder), Some(commented.as_str()), "the last good text stays");

    fs::remove_file(&path).unwrap();
    assert_eq!(project.refresh().calendars, [calder.clone()].into());
    assert!(project.calendars().get(&calder).is_none());
    assert!(problems_for(&project, &path).is_empty());
}

#[test]
fn own_story_writes_are_not_changes() {
    use crate::agent::{Agent, RecordInput};
    use crate::entity::Provenance;
    use crate::story::{Event, Fact, RecordKind, RecordRef, Thread};
    let (_dir, mut project, scene, mara) = project_with_content();
    let calder = project.create_calendar("Calder").unwrap();
    let text = project.calendar_text(&calder).unwrap().replace("Month 1", "Thaw");
    project.save_calendar_text(&calder, &text).unwrap();
    project.set_default_calendar(Some(&calder)).unwrap();
    let wedding = project.create_record::<Event>("The wedding").unwrap();
    let mut event = project.record::<Event>(&wedding).unwrap().clone();
    event.participants = vec![mara.clone()];
    event.summary = "Rain.\nMore rain.".into();
    project.save_record(event).unwrap();
    project.set_record_provenance::<Event>(&wedding, Provenance::Confirmed).unwrap();
    let thread = project.create_record::<Thread>("Main").unwrap();
    project.change_record_id::<Thread>(&thread, &slug("the-main")).unwrap();
    project.create_record::<Fact>("A secret.").unwrap();
    project.change_calendar_id(&calder, &slug("port-calder")).unwrap();
    assert!(project.refresh().is_empty());

    let agent = Agent { name: "claude".into(), task: None };
    let input = |kind, id: Option<&str>, fields: serde_json::Value| RecordInput {
        kind,
        id: id.map(slug),
        fields: fields.as_object().unwrap().clone(),
        sources: vec![scene.clone()],
        note: String::new(),
    };
    let new = input(RecordKind::Event, None, serde_json::json!({ "title": "Arrival", "participants": ["mara-voss"] }));
    project.agent_upsert_record(&agent, new).unwrap();
    let new = input(RecordKind::Thread, None, serde_json::json!({ "title": "Smuggling", "events": ["arrival"] }));
    project.agent_upsert_record(&agent, new).unwrap();
    // Sources alone on the writer's record: written in place.
    project.agent_upsert_record(&agent, input(RecordKind::Event, Some("the-wedding"), serde_json::json!({}))).unwrap();
    assert!(project.refresh().is_empty());
    project.save_scene_prose(&scene, "Different now.").unwrap();
    project.mark_up_to_date(&RecordRef::Event(wedding.clone())).unwrap();
    assert!(project.refresh().is_empty());

    // A change to the writer's record is a proposal: only that flag.
    let change = input(RecordKind::Event, Some("the-wedding"), serde_json::json!({ "title": "The marriage" }));
    project.agent_upsert_record(&agent, change).unwrap();
    assert_eq!(project.refresh(), ExternalChanges { proposals: true, ..Default::default() });
    assert!(project.problems.is_empty(), "{:?}", project.problems);
}
