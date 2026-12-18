//! Findings in a project: saving, following the prose and other people's
//! changes, ids and deleted scenes.

use std::ops::Range;

use super::*;
use crate::annotation::AUTHOR_HUMAN;
use crate::finding::{FindingKind, FindingStatus};
use crate::story::{Event, RecordRef};

const PROSE: &str = "Mara Voss came in on the evening tide. Nobody was waiting. The captain watched from the Gull.";

struct Fixture {
    _dir: tempfile::TempDir,
    project: Project,
    scene: Slug,
    id: Slug,
}

fn at(quote: &str) -> Range<usize> {
    let start = PROSE.find(quote).unwrap();
    start..start + quote.len()
}

/// A project whose only scene has a finding on "Nobody was waiting" and
/// "The captain watched".
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("Novel"), "My Novel").unwrap();
    let scene = project.structure.scenes().next().unwrap().clone();
    project.save_scene_prose(&scene, PROSE).unwrap();
    let passages = [
        (scene.clone(), at("Nobody was waiting"), "Nobody?".to_owned()),
        (scene.clone(), at("The captain watched"), String::new()),
    ];
    let id = project.create_finding(FindingKind::Contradiction, "Somebody was waiting", AUTHOR_HUMAN, &passages, vec![]);
    Fixture { _dir: dir, id: id.unwrap(), project, scene }
}

impl Fixture {
    fn quotes(&self) -> Vec<Option<String>> {
        let prose = self.project.scene(&self.scene).map(|s| s.prose()).unwrap_or_default();
        let finding = self.project.finding(&self.id).unwrap();
        finding.passages().map(|(_, range)| range.map(|r| prose[r.clone()].to_owned())).collect()
    }

    fn file(&self) -> String {
        fs::read_to_string(self.project.finding_path(&self.id)).unwrap()
    }

    fn edit_file(&self, path: PathBuf, from: &str, to: &str) {
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{from:?} not in {text}");
        fs::write(&path, text.replace(from, to)).unwrap();
    }

    /// Edit the scene as the app does: move the passages, save the prose,
    /// then the passages.
    fn edit_in_app(&mut self, range: Range<usize>, with: &str) {
        let mut passages = self.project.scene_passages(&self.scene);
        let mut prose = self.project.scene(&self.scene).unwrap().prose().to_owned();
        prose.replace_range(range.clone(), with);
        passages.iter_mut().for_each(|p| p.apply_edit(&range, with.len()));
        self.project.save_scene_prose(&self.scene, &prose).unwrap();
        self.project.save_passages(&self.scene, &passages).unwrap();
    }
}

#[test]
fn a_finding_survives_reopening() {
    let f = fixture();
    assert_eq!(f.id.as_str(), "somebody-was-waiting");
    let reopened = Project::open(f.project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.finding(&f.id), f.project.finding(&f.id));
    assert_eq!(reopened.open_findings(), 1);
    assert_eq!(reopened.open_passages().len(), 2);
}

#[test]
fn edits_in_the_app_move_the_anchors_with_the_save() {
    let mut f = fixture();
    let inside = at("waiting").start;
    f.edit_in_app(inside..inside, "really ");
    assert_eq!(f.quotes()[0].as_deref(), Some("Nobody was really waiting"));
    assert!(f.file().contains("quote = \"Nobody was really waiting\""), "{}", f.file());
    assert!(f.file().contains("found = \"Nobody was waiting\""));
    let finding = f.project.finding(&f.id).unwrap();
    assert!(finding.passage_changed(0) && !finding.passage_changed(1));
}

#[test]
fn deleted_text_orphans_a_passage_until_it_is_back() {
    let mut f = fixture();
    let range = at(" Nobody was waiting.");
    f.edit_in_app(range.clone(), "");
    assert_eq!(f.quotes(), [None, Some("The captain watched".into())]);
    assert!(f.file().contains("quote = \"Nobody was waiting\""));
    f.edit_in_app(range.start..range.start, " Nobody was waiting.");
    assert_eq!(f.quotes()[0].as_deref(), Some("Nobody was waiting"));
}

#[test]
fn an_orphan_can_be_placed_again() {
    let mut f = fixture();
    f.edit_in_app(at(" Nobody was waiting."), "");
    f.project.place_passage(&f.id, 0, &f.scene, 0..9).unwrap();
    assert_eq!(f.quotes()[0].as_deref(), Some("Mara Voss"));
    let finding = f.project.finding(&f.id).unwrap();
    assert_eq!(finding.finding().passages[0].note, "Nobody?");
    assert!(finding.passage_changed(0), "`found` is what was found");
}

#[test]
fn outside_edits_reattach_and_are_reported() {
    let mut f = fixture();
    f.project.refresh();
    f.edit_file(f.project.scene_path(&f.scene), "evening tide", "late evening tide");
    let changes = f.project.refresh();
    assert!(changes.findings.contains(&f.id));
    assert_eq!(f.quotes()[0].as_deref(), Some("Nobody was waiting"));
    assert!(!f.project.finding(&f.id).unwrap().changed());
    assert!(f.project.refresh().is_empty());
}

#[test]
fn someone_elses_change_to_the_file_is_kept() {
    let mut f = fixture();
    let path = f.project.finding_path(&f.id);
    f.edit_file(path.clone(), "Somebody was waiting", "The captain was waiting");
    f.project.set_finding_status(&f.id, FindingStatus::Dismissed, Some("He hides")).unwrap();
    assert!(f.file().contains("summary = \"The captain was waiting\"") && f.file().contains("reason = \"He hides\""));

    // Saving the scene moves the anchors of the version on disk.
    f.edit_file(path, "Nobody?", "Nobody at all?");
    f.edit_in_app(0..0, "That night ");
    assert!(f.file().contains("Nobody at all?") && f.file().contains("status = \"dismissed\""));
    assert_eq!(f.quotes()[0].as_deref(), Some("Nobody was waiting"));
}

#[test]
fn a_broken_file_is_reported_and_left_alone() {
    let mut f = fixture();
    let path = f.project.finding_path(&f.id);
    fs::write(&path, "id = oops").unwrap();
    f.edit_in_app(0..0, "That night ");
    assert_eq!(f.file(), "id = oops");
    assert!(f.project.problems.iter().any(|p| p.path == path));
    assert!(f.project.set_finding_status(&f.id, FindingStatus::Resolved, None).is_err());
    let reopened = Project::open(f.project.root()).unwrap();
    assert!(reopened.finding(&f.id).is_none() && reopened.problems.iter().any(|p| p.path == path));
}

#[test]
fn a_file_deleted_outside_is_a_finding_deleted() {
    let mut f = fixture();
    f.project.refresh();
    fs::remove_file(f.project.finding_path(&f.id)).unwrap();
    f.edit_in_app(0..0, "That night ");
    assert!(f.project.finding(&f.id).is_none());
    assert!(!f.project.finding_path(&f.id).exists());
}

#[test]
fn changing_ids_updates_passages_and_records() {
    let mut f = fixture();
    let event = f.project.create_record::<Event>("Mara arrives").unwrap();
    let mara = RecordRef::Event(event.clone()).key();
    f.project.edit_finding(&f.id, |_, placed| {
        placed.edit(|finding| finding.records = vec![mara]);
        Ok(())
    })
    .unwrap();
    let references = f.project.story_references_to(&StoryTarget::Event(event.clone()));
    assert_eq!(references, [StoryReference::Finding { finding: f.id.clone(), field: "records" }]);

    f.project.change_record_id::<Event>(&event, &Slug::new("mara-lands").unwrap()).unwrap();
    let new = Slug::new("arrival").unwrap();
    f.project.change_scene_id(&f.scene, &new).unwrap();
    f.scene = new;
    assert!(f.file().contains("event:mara-lands") && f.file().contains("scene = \"arrival\""), "{}", f.file());
    assert_eq!(f.quotes()[0].as_deref(), Some("Nobody was waiting"));
    assert_eq!(Project::open(f.project.root()).unwrap().finding(&f.id), f.project.finding(&f.id));
}

#[test]
fn deleting_a_scene_orphans_its_passages() {
    let mut f = fixture();
    f.project.delete_scene(&f.scene).unwrap();
    assert_eq!(f.quotes(), [None, None]);
    assert!(f.project.finding(&f.id).unwrap().changed());
    assert!(f.project.open_passages().is_empty());
}

#[test]
fn findings_are_listed_open_first_in_reading_order() {
    let mut f = fixture();
    let add = |project: &mut Project, summary: &str, quote: &str| {
        let passage = [(f.scene.clone(), at(quote), String::new())];
        project.create_finding(FindingKind::Other, summary, AUTHOR_HUMAN, &passage, vec![]).unwrap()
    };
    let last = add(&mut f.project, "Last", "the Gull");
    let first = add(&mut f.project, "First", "Mara Voss");
    let ids = |project: &Project| project.findings().iter().map(|p| p.finding().id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&f.project), [first.clone(), f.id.clone(), last.clone()]);
    f.project.set_finding_status(&first, FindingStatus::Resolved, None).unwrap();
    f.project.set_finding_status(&f.id, FindingStatus::Dismissed, None).unwrap();
    assert_eq!(ids(&f.project), [last, f.id.clone(), first]);
}

#[test]
fn replacing_text_moves_passages_exactly() {
    use crate::search::{DocRef, Field, Replacement};
    let mut f = fixture();
    let edit = Replacement {
        field: Field::Prose,
        range: at("waiting"),
        found: "waiting".into(),
        with: "there".into(),
    };
    f.project.replace_text(&DocRef::Scene(f.scene.clone()), &[edit], None).unwrap();
    assert_eq!(f.quotes()[0].as_deref(), Some("Nobody was there"));
    assert!(f.file().contains("quote = \"Nobody was there\""));
}
