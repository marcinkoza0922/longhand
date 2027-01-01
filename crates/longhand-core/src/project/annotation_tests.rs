//! Annotations in a project: loading, saving, re-attaching and ids.

use std::ops::Range;

use super::*;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind};

fn temp_project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("Novel"), "My Novel").unwrap();
    (dir, project)
}

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn first_scene(project: &Project) -> Slug {
    project.structure.documents().next().unwrap().clone()
}

/// Add an annotation of `kind` (a link if `target` is set) at `range` of
/// the scene's saved prose, and save. Returns its id.
fn annotate(project: &mut Project, scene: &Slug, kind: Kind, range: Range<usize>, target: Option<&Slug>) -> String {
    let prose = project.document(scene).unwrap().prose().to_owned();
    let mut set = project.annotations(scene);
    let mut annotation = Annotation::new(kind, AUTHOR_HUMAN);
    annotation.target = target.cloned();
    annotation.body = format!("on {}", &prose[range.clone()]);
    let id = set.add(annotation, Some(range), &prose);
    project.set_annotations(scene, set).unwrap();
    id
}

/// The text each annotation covers in the scene's prose (`None` for orphans),
/// in file order.
fn quotes(project: &Project, scene: &Slug) -> Vec<Option<String>> {
    let prose = project.document(scene).unwrap().prose();
    project.annotations(scene).iter().map(|(_, r)| r.map(|r| prose[r.clone()].to_owned())).collect()
}

/// Replace the prose in a scene's file, as an editor outside Longhand would.
fn edit_on_disk(project: &Project, scene: &Slug, from: &str, to: &str) {
    let path = project.document_path(scene);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{from:?} not in {text:?}");
    fs::write(&path, text.replace(from, to)).unwrap();
}

const PROSE: &str = "Mara Voss came in on the evening tide. Nobody was waiting. The captain watched from the Gull.";

#[test]
fn annotations_survive_save_and_reopen() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    project.save_document_prose(&scene, PROSE).unwrap();
    let a = annotate(&mut project, &scene, Kind::Comment, 21..37, None);
    let b = annotate(&mut project, &scene, Kind::Suggestion, 39..45, None);
    let path = project.annotations_path(&scene);
    assert!(path.is_file());

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    let set = reopened.annotations(&scene);
    assert_eq!((set.range(&a), set.range(&b)), (Some(21..37), Some(39..45)));
    assert_eq!(set.get(&a).unwrap().body, "on the evening tide");
    assert_eq!(set, project.annotations(&scene));

    // Saving the same set again writes nothing new; an empty set removes the file.
    let before = fs::read_to_string(&path).unwrap();
    project.set_annotations(&scene, set).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
    project.set_annotations(&scene, DocumentAnnotations::default()).unwrap();
    assert!(!path.exists());
    assert!(project.annotations(&scene).is_empty());
}

#[test]
fn link_overrides_apply_in_every_scene_at_open() {
    let (_dir, mut project) = temp_project();
    let chapter = project.structure.sections[0].id.clone();
    let one = first_scene(&project);
    let two = project.append_document(&chapter, "Two").unwrap();
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    let reyes = project.create_entity(&slug("character"), "Reyes").unwrap();
    project.save_document_prose(&one, PROSE).unwrap();
    project.save_document_prose(&two, "Mara Voss slept.").unwrap();
    assert_eq!(project.mentions().documents_mentioning(&mara), vec![(two.clone(), 1), (one.clone(), 1)]);

    annotate(&mut project, &one, Kind::Link, 59..70, Some(&reyes)); // "The captain"
    annotate(&mut project, &two, Kind::NoLink, 0..9, None);
    let check = |project: &Project| {
        assert_eq!(project.mentions().documents_mentioning(&mara), vec![(one.clone(), 1)]);
        assert_eq!(project.mentions().documents_mentioning(&reyes), vec![(one.clone(), 1)]);
    };
    check(&project);
    // Opening builds the index with every scene's overrides, open or not.
    check(&Project::open(project.root()).unwrap());
}

#[test]
fn opening_a_large_batch_preserves_counts_overrides_and_problem_order() {
    let (_dir, mut project) = temp_project();
    let chapter = project.structure.sections[0].id.clone();
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    let mut damaged = Vec::new();
    for i in (0..PARALLEL_BATCH + 3).rev() {
        let id = project.append_document(&chapter, &format!("Scene {i:02}")).unwrap();
        project.save_document_prose(&id, PROSE).unwrap();
        if i % 2 == 0 {
            annotate(&mut project, &id, Kind::NoLink, 0..9, None);
        } else if i % 3 == 0 {
            let path = project.annotations_path(&id);
            fs::write(&path, "broken line\n").unwrap();
            damaged.push(path);
        }
    }
    let reopened = Project::open(project.root()).unwrap();
    damaged.sort();
    assert_eq!(reopened.problems.iter().map(|p| p.path.clone()).collect::<Vec<_>>(), damaged);
    assert_eq!(reopened.words, project.words);
    assert_eq!(reopened.mentions().documents_mentioning(&mara), project.mentions().documents_mentioning(&mara));
    for (scene, annotations) in &project.annotations {
        assert_eq!(reopened.saved_annotations(scene), annotations);
    }
}

#[test]
fn saving_prose_keeps_ranges_valid_until_the_annotations_are_saved() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    project.save_document_prose(&scene, PROSE).unwrap();
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    annotate(&mut project, &scene, Kind::Comment, 21..37, None);
    annotate(&mut project, &scene, Kind::NoLink, 0..9, None);
    assert!(project.mentions().entities_in(&scene).is_empty());

    // New prose saved, annotations not (yet): re-attached in memory.
    let edited = format!("Dawn. {PROSE}");
    project.save_document_prose(&scene, &edited).unwrap();
    assert_eq!(quotes(&project, &scene), vec![Some("the evening tide".into()), Some("Mara Voss".into())]);
    assert!(project.mentions().entities_in(&scene).is_empty(), "the no-link still applies");
    let night = "Dawn. Mara Voss came in on a cold night.";
    project.overwrite_document_prose(&scene, night).unwrap();
    assert_eq!(quotes(&project, &scene), vec![None, Some("Mara Voss".into())]);
    assert!(project.mentions().entities_in(&scene).is_empty());

    // The file still has the old anchors; reopening attaches them.
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(quotes(&reopened, &scene), vec![None, Some("Mara Voss".into())]);

    // Then the app saves the annotations, with exact ranges.
    let mut set = project.annotations(&scene);
    let orphan = set.orphans().next().unwrap().id.clone();
    set.place(&orphan, 34..39, night);
    project.set_annotations(&scene, set).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(quotes(&reopened, &scene), vec![Some("night".into()), Some("Mara Voss".into())]);
    assert_eq!(reopened.mentions().documents_mentioning(&mara), vec![]);
}

#[test]
fn edits_outside_the_app_re_attach_or_orphan_on_open_and_reload() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    project.save_document_prose(&scene, PROSE).unwrap();
    annotate(&mut project, &scene, Kind::Comment, 21..37, None); // the evening tide
    annotate(&mut project, &scene, Kind::Comment, 39..57, None); // Nobody was waiting
    annotate(&mut project, &scene, Kind::Comment, 59..70, None); // The captain

    edit_on_disk(&project, &scene, "Mara Voss came", "At last Mara Voss came");
    edit_on_disk(&project, &scene, "Nobody was waiting", "Nobody is waiting");
    edit_on_disk(&project, &scene, " The captain watched from the Gull.", "");
    let expected = vec![Some("the evening tide".to_owned()), Some("Nobody is waiting".into()), None];
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(quotes(&reopened, &scene), expected);

    // Reloading in place does the same.
    project.reload_document(&scene).unwrap();
    assert_eq!(quotes(&project, &scene), expected);
    // The orphan keeps its old anchor when saved again.
    project.set_annotations(&scene, project.annotations(&scene)).unwrap();
    let text = fs::read_to_string(project.annotations_path(&scene)).unwrap();
    assert!(text.contains("\"quote\":\"The captain\""), "{text}");
    assert!(text.contains("\"quote\":\"Nobody is waiting\""), "{text}");

    // An annotations file changed on disk is read again by reload too.
    fs::remove_file(project.annotations_path(&scene)).unwrap();
    project.reload_document(&scene).unwrap();
    assert!(project.annotations(&scene).is_empty());
}

#[test]
fn bad_lines_are_reported_and_kept() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    project.save_document_prose(&scene, PROSE).unwrap();
    let path = project.annotations_path(&scene);
    let file = concat!(
        "{\"id\":\"a1\",\"kind\":\"comment\",\"anchor\":{\"quote\":\"Nobody\"},\"body\":\"Who?\"}\n",
        "{oops\n",
        "{\"id\":\"a2\",\"kind\":\"sticker\",\"anchor\":{\"quote\":\"Gull\"},\"emoji\":\"gull\"}\n",
    );
    fs::write(&path, file).unwrap();
    let mut project = Project::open(project.root()).unwrap();
    assert_eq!(project.problems.len(), 1, "{:?}", project.problems);
    assert_eq!(project.problems[0].path, path);
    assert!(project.problems[0].message.starts_with("line 2:"), "{}", project.problems[0].message);
    assert_eq!(quotes(&project, &scene), vec![Some("Nobody".into()), Some("Gull".into())]);

    // Saving keeps the bad line where it was, and the unknown kind and key.
    let mut set = project.annotations(&scene);
    set.remove("a1");
    project.set_annotations(&scene, set).unwrap();
    let lines: Vec<String> = fs::read_to_string(&path).unwrap().lines().map(String::from).collect();
    assert_eq!(lines[0], "{oops");
    assert!(lines[1].contains("\"sticker\"") && lines[1].contains("\"emoji\":\"gull\""), "{}", lines[1]);
    assert!(lines[1].contains("\"hint\":88"), "anchors are rewritten: {}", lines[1]);

    // Removing everything parsed keeps the file for the bad line.
    let mut set = project.annotations(&scene);
    set.remove("a2");
    project.set_annotations(&scene, set).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "{oops\n");

    // Reloading replaces the file's problems.
    fs::write(&path, "{\"id\":\"a3\",\"kind\":\"comment\"}\n").unwrap();
    project.reload_document(&scene).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    fs::write(&path, "1\n2\n").unwrap();
    project.reload_document(&scene).unwrap();
    assert_eq!(project.problems.len(), 2);
}

#[test]
fn annotations_without_a_scene_are_reported() {
    let (_dir, project) = temp_project();
    let notes = project.root().join(ANNOTATIONS_DIR);
    fs::write(notes.join("gone.jsonl"), "{\"id\":\"a1\",\"kind\":\"comment\"}\n").unwrap();
    fs::write(notes.join(".gone.jsonl.123.tmp"), "").unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.problems.len(), 1, "{:?}", reopened.problems);
    assert!(reopened.problems[0].message.contains("gone"));
    assert!(notes.join("gone.jsonl").is_file(), "left alone");

    // A new scene doesn't take over the stray file.
    let mut project = reopened;
    let chapter = project.structure.sections[0].id.clone();
    assert_eq!(project.append_document(&chapter, "Gone").unwrap().as_str(), "gone-2");
}

#[test]
fn set_annotations_never_destroys_what_it_has_not_read() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    project.save_document_prose(&scene, PROSE).unwrap();
    let path = project.annotations_path(&scene);

    // Written on disk after the project was opened, e.g. by an agent.
    let theirs = "{\"id\":\"ab12\",\"kind\":\"comment\",\"anchor\":{\"quote\":\"Gull\"},\"body\":\"Ship?\"}\n";
    fs::write(&path, theirs).unwrap();
    project.set_annotations(&scene, DocumentAnnotations::default()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), theirs);

    // Not text: neither replaced nor removed.
    fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert!(project.set_annotations(&scene, DocumentAnnotations::default()).is_err());
    let mut set = DocumentAnnotations::default();
    set.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(0..4), PROSE);
    assert!(project.set_annotations(&scene, set).is_err());
    assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe, 0x00]);
    assert!(project.set_annotations(&slug("missing"), DocumentAnnotations::default()).is_err());
}

#[test]
fn changing_a_scene_id_moves_its_annotations() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    project.save_document_prose(&scene, PROSE).unwrap();
    let id = annotate(&mut project, &scene, Kind::NoLink, 0..9, None);
    let dock = slug("dockside");
    project.change_document_id(&scene, &dock).unwrap();

    assert!(project.annotations(&scene).is_empty());
    assert_eq!(project.annotations(&dock).range(&id), Some(0..9));
    assert!(!project.annotations_path(&scene).exists());
    assert!(project.annotations_path(&dock).is_file());
    assert!(project.mentions().documents_mentioning(&mara).is_empty(), "the no-link moved with it");
    // And it keeps tracking the file: changing an entity id checks it.
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.annotations(&dock), project.annotations(&dock));

    // A stray annotations file under the new id is not overwritten.
    let chapter = project.structure.sections[0].id.clone();
    let other = project.append_document(&chapter, "Other").unwrap();
    fs::write(project.annotations_path(&slug("taken")), "keep me\n").unwrap();
    assert!(project.change_document_id(&other, &slug("taken")).is_err());
    assert_eq!(fs::read_to_string(project.annotations_path(&slug("taken"))).unwrap(), "keep me\n");
}

#[test]
fn deleting_a_scene_deletes_its_annotations() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    project.save_document_prose(&scene, PROSE).unwrap();
    annotate(&mut project, &scene, Kind::Comment, 0..4, None);
    let path = project.annotations_path(&scene);
    project.delete_document(&scene).unwrap();
    assert!(!path.exists());
    assert!(project.annotations(&scene).is_empty());
    assert!(Project::open(project.root()).unwrap().problems.is_empty());
}

#[test]
fn changing_an_entity_id_retargets_links_everywhere() {
    let (_dir, mut project) = temp_project();
    let chapter = project.structure.sections[0].id.clone();
    let one = first_scene(&project);
    let two = project.append_document(&chapter, "Two").unwrap();
    let three = project.append_document(&chapter, "Three").unwrap();
    let reyes = project.create_entity(&slug("character"), "Reyes").unwrap();
    let holt = project.create_entity(&slug("character"), "Holt").unwrap();
    for scene in [&one, &two, &three] {
        project.save_document_prose(scene, PROSE).unwrap();
    }
    annotate(&mut project, &one, Kind::Link, 59..70, Some(&reyes));
    annotate(&mut project, &two, Kind::Link, 59..70, Some(&reyes));
    annotate(&mut project, &two, Kind::Link, 0..4, Some(&holt));
    annotate(&mut project, &three, Kind::Comment, 0..4, None);
    let untouched = fs::read_to_string(project.annotations_path(&three)).unwrap();

    let captain = slug("captain-reyes");
    assert_eq!(project.change_entity_id(&reyes, &captain).unwrap(), 0, "links aren't counted");
    let targets = |project: &Project, scene: &Slug| -> Vec<Option<Slug>> {
        project.annotations(scene).iter().map(|(a, _)| a.target.clone()).collect()
    };
    assert_eq!(targets(&project, &one), vec![Some(captain.clone())]);
    assert_eq!(targets(&project, &two), vec![Some(captain.clone()), Some(holt.clone())]);
    assert_eq!(project.mentions().documents_mentioning(&captain), vec![(two.clone(), 1), (one.clone(), 1)]);
    assert_eq!(fs::read_to_string(project.annotations_path(&three)).unwrap(), untouched);

    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(targets(&reopened, &one), vec![Some(captain.clone())]);
    assert_eq!(targets(&reopened, &two), vec![Some(captain.clone()), Some(holt.clone())]);
    assert_eq!(reopened.mentions().documents_mentioning(&captain), vec![(two.clone(), 1), (one.clone(), 1)]);
}

#[test]
fn changing_an_entity_id_checks_annotation_files_first() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    let reyes = project.create_entity(&slug("character"), "Reyes").unwrap();
    project.save_document_prose(&scene, PROSE).unwrap();
    annotate(&mut project, &scene, Kind::Link, 59..70, Some(&reyes));
    let path = project.annotations_path(&scene);
    let edited = fs::read_to_string(&path).unwrap() + "{\"id\":\"zz\",\"kind\":\"comment\",\"body\":\"agent\"}\n";
    fs::write(&path, &edited).unwrap();

    let err = project.change_entity_id(&reyes, &slug("captain-reyes")).unwrap_err();
    assert!(matches!(err, Error::ChangedOnDisk(_)), "{err}");
    assert!(project.entity(&reyes).is_some());
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);

    // Once reloaded, it goes through and keeps the new line.
    project.reload_document(&scene).unwrap();
    project.change_entity_id(&reyes, &slug("captain-reyes")).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("captain-reyes") && text.contains("\"zz\""), "{text}");
}

#[test]
fn deleting_an_entity_leaves_links_in_place() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    let reyes = project.create_entity(&slug("character"), "Reyes").unwrap();
    project.save_document_prose(&scene, PROSE).unwrap();
    let link = annotate(&mut project, &scene, Kind::Link, 59..70, Some(&reyes));
    assert_eq!(project.mentions().entities_in(&scene), vec![(reyes.clone(), 1)]);

    project.delete_entity(&reyes).unwrap();
    assert_eq!(project.annotations(&scene).get(&link).unwrap().target, Some(reyes.clone()));
    assert!(project.mentions().entities_in(&scene).is_empty(), "a broken link is not a mention");
    assert!(!project.linker().has_entity(&reyes));
    assert!(fs::read_to_string(project.annotations_path(&scene)).unwrap().contains("\"target\":\"reyes\""));

    // An entity with that id again: the link works again.
    project.create_entity(&slug("character"), "Reyes").unwrap();
    assert_eq!(project.mentions().entities_in(&scene), vec![(reyes.clone(), 1)]);
}
