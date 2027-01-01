//! Tests of splitting a scene in two and merging two into one.

use super::*;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind, DocumentAnnotations};
use crate::issue::IssueKind;
use crate::scene::{DocumentMeta, DocumentStatus};
use crate::story::records::{Anchor, Change, CharacterStates, KnowledgeState, READER};
use crate::story::time::{Relative, TimeSpec};
use crate::story::{Event, Fact, StoryRecord};

const PROSE: &str = "Mara came in on the tide. Nobody was waiting.\n\nThe captain watched from the Gull.\n";

fn after(scene: &str) -> TimeSpec {
    let after = Relative { scene: Some(slug(scene)), offset: Some("2h".into()), ..Relative::default() };
    TimeSpec { after: Some(after), ..TimeSpec::default() }
}

/// A novel whose first scene, `arrival`, is followed by `lantern`.
fn novel() -> (tempfile::TempDir, Project) {
    let (dir, mut project) = temp_project();
    let chapter = project.structure.sections[0].id.clone();
    let first = first_scene(&project);
    project.rename_document(&first, "Arrival").unwrap();
    project.change_document_id(&first, &slug("arrival")).unwrap();
    project.save_document_prose(&slug("arrival"), PROSE).unwrap();
    project.append_document(&chapter, "Lantern").unwrap();
    project.save_document_prose(&slug("lantern"), "The fire was honest.\n").unwrap();
    (dir, project)
}

fn comment(project: &mut Project, scene: &str, quote: &str, body: &str) -> String {
    let (scene, mut set) = (slug(scene), project.annotations(&slug(scene)));
    let prose = project.document(&scene).unwrap().prose().to_owned();
    let start = prose.find(quote).unwrap();
    let note = Annotation { body: body.into(), ..Annotation::new(Kind::Comment, AUTHOR_HUMAN) };
    let id = set.add(note, Some(start..start + quote.len()), &prose);
    project.set_annotations(&scene, set).unwrap();
    id
}

/// What each annotation of a scene says, and the text it is on.
fn notes(project: &Project, scene: &str) -> Vec<(String, Option<String>)> {
    let set: DocumentAnnotations = project.annotations(&slug(scene));
    let prose = project.document(&slug(scene)).unwrap().prose();
    set.iter().map(|(a, range)| (a.body.clone(), range.map(|r| prose[r.clone()].to_owned()))).collect()
}

fn note(body: &str, quote: Option<&str>) -> (String, Option<String>) {
    (body.to_owned(), quote.map(str::to_owned))
}

fn split_at(project: &mut Project, quote: &str) -> Slug {
    let at = project.document(&slug("arrival")).unwrap().prose().find(quote).unwrap();
    project.split_document(&slug("arrival"), at, "Arrival 2").unwrap()
}

fn prose<'a>(project: &'a Project, scene: &str) -> &'a str {
    project.document(&slug(scene)).unwrap().prose()
}

fn order(project: &Project) -> Vec<&str> {
    project.structure.documents().map(Slug::as_str).collect()
}

#[test]
fn a_split_takes_the_text_after_it_with_its_comments() {
    let (_dir, mut project) = novel();
    let mut meta = project.document(&slug("arrival")).unwrap().meta().clone();
    (meta.status, meta.pov, meta.synopsis) = (DocumentStatus::Revised, Some(slug("mara")), "She lands.".into());
    project.set_document_meta(meta).unwrap();
    comment(&mut project, "arrival", "tide", "which?");
    let thread = comment(&mut project, "arrival", "Gull", "a ship?");
    let mut set = project.annotations(&slug("arrival"));
    let reply = Annotation { reply_to: Some(thread), body: "yes".into(), ..Annotation::new(Kind::Comment, "agent:x") };
    set.add(reply, None, PROSE);
    project.set_annotations(&slug("arrival"), set).unwrap();
    comment(&mut project, "arrival", "waiting.\n\nThe captain", "both");

    let new = split_at(&mut project, "The captain");
    assert_eq!(new, slug("arrival-2"));
    assert_eq!(order(&project), ["arrival", "arrival-2", "lantern"]);
    assert_eq!(prose(&project, "arrival"), "Mara came in on the tide. Nobody was waiting.\n");
    assert_eq!(prose(&project, "arrival-2"), "The captain watched from the Gull.\n");
    let meta = project.document(&new).unwrap().meta();
    assert_eq!((meta.status, &meta.pov, meta.synopsis.as_str()), (DocumentStatus::Revised, &Some(slug("mara")), ""));
    assert_eq!(notes(&project, "arrival"), [note("which?", Some("tide")), note("both", Some("waiting."))]);
    assert_eq!(notes(&project, "arrival-2"), [note("a ship?", Some("Gull")), note("yes", None)]);

    let again = Project::open(project.root()).unwrap();
    for scene in ["arrival", "arrival-2"] {
        assert_eq!(notes(&again, scene), notes(&project, scene), "as saved");
        assert_eq!(prose(&again, scene), prose(&project, scene));
    }
}

#[test]
fn a_split_needs_text_on_both_sides_and_changes_nothing_without() {
    let (_dir, mut project) = novel();
    for at in [0, PROSE.len()] {
        assert!(project.split_document(&slug("arrival"), at, "Two").is_err());
    }
    fs::write(project.document_path(&slug("arrival")), "<html><head><template id='longhand'>id: arrival\ntitle: Arrival\n</template></head><body><p>Theirs.</p></body></html>").unwrap();
    assert!(matches!(project.split_document(&slug("arrival"), 30, "Two"), Err(Error::ChangedOnDisk(_))));
    assert_eq!(order(&project), ["arrival", "lantern"]);
}

#[test]
fn an_unplaced_scene_splits_into_unplaced_ones() {
    let (_dir, mut project) = novel();
    project.place_document(&slug("arrival"), None).unwrap();
    let new = split_at(&mut project, "The captain");
    assert_eq!(order(&project), ["lantern"]);
    assert!(project.unplaced_documents().contains(&&new));
}

#[test]
fn a_comment_on_a_removed_separator_loses_its_place() {
    let (_dir, mut project) = novel();
    project.save_document_prose(&slug("arrival"), "One.\n\n***\n\nTwo.").unwrap();
    let mut set = DocumentAnnotations::default();
    let id = set.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(6..9), "One.\n\n***\n\nTwo.");
    project.set_annotations(&slug("arrival"), set).unwrap();
    split_at(&mut project, "Two");
    let notes = project.annotations(&slug("arrival"));
    assert!(notes.get(&id).is_some());
    assert_eq!(notes.range(&id), None);
}

/// The finding's passages: the scene and the text of each.
fn passages(project: &Project, id: &Slug) -> Vec<(String, Option<String>)> {
    let finding = project.issue(id).unwrap();
    let text = |scene: &Slug, range: &std::ops::Range<usize>| prose(project, scene.as_str())[range.clone()].to_owned();
    finding.passages().map(|(p, range)| (p.scene.to_string(), range.map(|r| text(&p.scene, r)))).collect()
}

#[test]
fn passages_follow_their_text_there_and_back() {
    let (_dir, mut project) = novel();
    let at = |quote: &str| PROSE.find(quote).map(|at| at..at + quote.len()).unwrap();
    let found = [
        (slug("arrival"), at("Nobody was waiting"), String::new()),
        (slug("arrival"), at("The captain watched"), String::new()),
        (slug("lantern"), 4..8, String::new()),
    ];
    let id = project.create_issue(IssueKind::Contradiction, "Somebody", AUTHOR_HUMAN, &found, vec![]).unwrap();
    split_at(&mut project, "The captain");
    let apart = [
        ("arrival".to_owned(), Some("Nobody was waiting".to_owned())),
        ("arrival-2".to_owned(), Some("The captain watched".to_owned())),
        ("lantern".to_owned(), Some("fire".to_owned())),
    ];
    assert_eq!(passages(&project, &id), apart);
    assert!(!project.issue(&id).unwrap().changed(), "nothing was rewritten");

    project.merge_documents(&slug("arrival"), &slug("arrival-2"), false).unwrap();
    let at = project.merge_documents(&slug("arrival"), &slug("lantern"), true).unwrap();
    assert!(prose(&project, "arrival")[at..].starts_with("The fire"));
    let together = apart.map(|(_, text)| ("arrival".to_owned(), text));
    assert_eq!(passages(&project, &id), together);
    assert_eq!(passages(&Project::open(project.root()).unwrap(), &id), together, "as saved");
    assert_eq!(prose(&project, "arrival"), format!("{PROSE}\n***\n\nThe fire was honest.\n"));
}

#[test]
fn combinations_check_every_fragment_before_writing() {
    for field in ["POV", "location", "timeline placement"] {
        let (_dir, mut project) = novel();
        let middle = split_at(&mut project, "tide");
        let ids = [slug("arrival"), middle, slug("lantern")];
        for (id, value) in [(slug("arrival"), "one"), (slug("lantern"), "two")] {
            let mut meta = project.document(&id).unwrap().meta().clone();
            match field {
                "POV" => meta.pov = Some(slug(value)),
                "location" => meta.location = Some(slug(value)),
                "timeline placement" => meta.time = Some(TimeSpec::at(if value == "one" { "1182" } else { "1183" })),
                _ => unreachable!(),
            }
            project.set_document_meta(meta).unwrap();
        }
        let error = project.combine_documents(&ids, None, false, DocumentStatus::Draft).unwrap_err();
        assert!(error.to_string().contains(field));
        assert!(ids.iter().all(|id| project.document_path(id).exists()));
        assert!(project.merge_documents(&ids[0], &ids[2], false).is_err());
    }
}

#[test]
fn prepending_keeps_the_target_and_moves_comments_with_their_text() {
    let (_dir, mut project) = novel();
    comment(&mut project, "arrival", "tide", "which?");
    comment(&mut project, "lantern", "fire", "warm");
    let ids = [slug("arrival"), slug("lantern")];
    project.combine_documents(&ids, None, true, DocumentStatus::Final).unwrap();
    let text = prose(&project, "arrival");
    assert!(text.find("fire") < text.find("tide"));
    assert_eq!(project.document(&slug("arrival")).unwrap().meta().status, DocumentStatus::Final);
    let comments = notes(&project, "arrival");
    assert!(comments.contains(&note("warm", Some("fire"))));
    assert!(comments.contains(&note("which?", Some("tide"))));
}

#[test]
fn a_merge_joins_details_and_comments_and_deletes_the_second() {
    let (_dir, mut project) = novel();
    let edit = |project: &mut Project, id: &str, edit: fn(&mut DocumentMeta)| {
        let mut meta = project.document(&slug(id)).unwrap().meta().clone();
        edit(&mut meta);
        project.set_document_meta(meta).unwrap();
    };
    edit(&mut project, "arrival", |m| {
        (m.synopsis, m.status, m.goal_words) = ("She lands.".into(), DocumentStatus::Final, Some(500));
        m.threads = vec![slug("letter")];
    });
    edit(&mut project, "lantern", |m| {
        (m.synopsis, m.pov, m.goal_words) = ("She eats.".into(), Some(slug("mara")), Some(300));
        m.threads = vec![slug("guild"), slug("letter")];
        m.time = Some(TimeSpec::at("1182"));
    });
    let first = comment(&mut project, "arrival", "tide", "which?");
    let second = comment(&mut project, "lantern", "fire", "warm");
    // Two files can have the same id.
    let path = project.annotations_path(&slug("lantern"));
    let text = fs::read_to_string(&path).unwrap().replace(&second, &first);
    fs::write(&path, text + "not an annotation\n").unwrap();
    project.reload_document(&slug("lantern")).unwrap();

    project.merge_documents(&slug("arrival"), &slug("lantern"), false).unwrap();
    assert_eq!(order(&project), ["arrival"]);
    let meta = project.document(&slug("arrival")).unwrap().meta();
    assert_eq!(meta.title, "Arrival");
    assert_eq!(meta.synopsis, "She lands. She eats.");
    assert_eq!((meta.status, meta.goal_words), (DocumentStatus::Draft, Some(800)), "some of it is still a draft");
    assert_eq!((&meta.pov, &meta.threads), (&Some(slug("mara")), &vec![slug("letter"), slug("guild")]));
    assert_eq!(meta.time, Some(TimeSpec::at("1182")));
    assert_eq!(notes(&project, "arrival"), [note("which?", Some("tide")), note("warm", Some("fire"))]);
    let ids: Vec<String> = project.annotations(&slug("arrival")).iter().map(|(a, _)| a.id.clone()).collect();
    assert_ne!(ids[0], ids[1]);
    let file = fs::read_to_string(project.annotations_path(&slug("arrival"))).unwrap();
    assert!(file.contains("not an annotation"), "a line nobody can read is kept: {file}");
    assert!(!project.document_path(&slug("lantern")).exists() && !path.exists());
}

/// An event shown in both scenes, a fact that changes in the second, and a
/// scene after it.
fn with_story() -> (tempfile::TempDir, Project) {
    let (dir, mut project) = novel();
    let hashes = |project: &Project, scenes: &[&str]| {
        scenes.iter().map(|s| (slug(s), project.document_hash(&slug(s)).unwrap())).collect()
    };
    let mut event = Event::new(slug("landing"), "Landing");
    event.depicted_in = vec![slug("arrival"), slug("lantern")];
    event.time = Some(after("lantern"));
    event.source_hashes = hashes(&project, &["arrival"]);
    project.put_record(event).unwrap();
    let mut fact = Fact::new(slug("guild-knows"), "The Guild knows");
    let change = Change::new(KnowledgeState::Knows, Anchor::Scene(slug("lantern")));
    fact.states = vec![CharacterStates { who: READER.into(), changes: vec![change], extra: Default::default() }];
    fact.source_hashes = hashes(&project, &["arrival", "lantern"]);
    project.put_record(fact).unwrap();
    let mut stale = Event::new(slug("stale"), "Stale");
    stale.source_hashes = [(slug("lantern"), "b3:0000000000000000".to_owned())].into();
    project.put_record(stale).unwrap();
    assert_eq!(project.stale_records().len(), 1);
    (dir, project)
}

#[test]
fn what_refers_to_a_merged_scene_follows_it() {
    let (_dir, mut project) = with_story();
    project.merge_documents(&slug("arrival"), &slug("lantern"), false).unwrap();
    for project in [&project, &Project::open(project.root()).unwrap()] {
        let event = project.record::<Event>(&slug("landing")).unwrap();
        assert_eq!(event.depicted_in, [slug("arrival")], "once");
        assert_eq!(event.time, Some(after("arrival")));
        let fact = project.record::<Fact>(&slug("guild-knows")).unwrap();
        assert_eq!(fact.states[0].changes[0].at_scene, Some(slug("arrival")));
        assert_eq!(fact.source_hashes.len(), 1);
        let stale: Vec<_> = project.stale_records().into_iter().map(|s| s.record.id().to_string()).collect();
        assert_eq!(stale, ["stale"], "text that only moved makes nothing stale, and nothing fresh");
    }
}

#[test]
fn a_split_leaves_references_with_the_first_and_makes_nothing_stale() {
    let (_dir, mut project) = with_story();
    let new = split_at(&mut project, "The captain");
    let event = project.record::<Event>(&slug("landing")).unwrap();
    assert_eq!(event.depicted_in, [slug("arrival"), slug("lantern")]);
    assert!(event.source_hashes.contains_key(&new), "based on both now");
    assert_eq!(project.stale_records().len(), 1);
}

#[test]
fn a_merge_changes_nothing_when_a_file_it_needs_changed_on_disk() {
    let (_dir, mut project) = with_story();
    let path = project.root().join("codex/events/landing.md");
    let text = fs::read_to_string(&path).unwrap().replace("Landing", "Theirs");
    fs::write(&path, text).unwrap();
    assert!(matches!(project.merge_documents(&slug("arrival"), &slug("lantern"), false), Err(Error::ChangedOnDisk(_))));
    assert_eq!(prose(&project, "arrival"), PROSE);
    assert_eq!(order(&project), ["arrival", "lantern"]);
    assert!(project.merge_documents(&slug("arrival"), &slug("arrival"), false).is_err());
}
