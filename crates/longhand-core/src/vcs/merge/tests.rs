//! Two independent working copies and a bare origin. Use Git itself to
//! check ancestry, index state and that a combined revision can be pushed.

use std::fs;

use super::*;
use crate::structure::STRUCTURE_FILE;
use crate::vcs::snapshot;
use crate::{Project, Slug};

mod interruption;

const SCENE: &str = "manuscript/scenes/untitled-scene.html";
const NOTES: &str = "annotations/untitled-scene.jsonl";
const ORIGINAL: &str = "The sea.\n\nThe quay.\n\nThe boat.";

struct Copies {
    _dir: tempfile::TempDir,
    here: PathBuf,
    there: PathBuf,
    bare: PathBuf,
    work: Vcs,
}

fn scene() -> Slug {
    Slug::new("untitled-scene").unwrap()
}

fn save(root: &Path, prose: &str) {
    Project::open(root).unwrap().save_document_prose(&scene(), prose).unwrap();
}

fn commit(root: &Path, message: &str) -> String {
    let mut vcs = Vcs::open_or_init(root).unwrap();
    let author = vcs.author("Writer");
    vcs.commit_all(Some(message), &author, &Default::default()).unwrap();
    history::head_id(root).unwrap()
}

fn copies() -> Copies {
    let dir = tempfile::tempdir().unwrap();
    let here = dir.path().join("here");
    let there = dir.path().join("there");
    let bare = dir.path().join("origin.git");
    let mut p = Project::create(&here, "Harbour").unwrap();
    let chapter = p.structure.sections.first().unwrap().id.clone();
    p.append_document(&chapter, "Two").unwrap();
    p.append_document(&chapter, "Three").unwrap();
    save(&here, ORIGINAL);
    fs::write(here.join("research/map"), [0, 1]).unwrap();
    fs::write(here.join(NOTES), "{\"id\":\"a\",\"kind\":\"comment\",\"body\":\"old\"}\n").unwrap();
    commit(&here, "Shared draft");
    let name = branch(&here).unwrap();
    run(dir.path(), &["init", "--bare", "-q", bare.to_str().unwrap()]).unwrap();
    remote::set_remote_url(&here, bare.to_str()).unwrap();
    remote::push(&here).unwrap();
    run(dir.path(), &["clone", "-q", "-b", &name, bare.to_str().unwrap(), there.to_str().unwrap()]).unwrap();
    let work = Vcs::open_or_init(&here).unwrap();
    Copies { _dir: dir, here, there, bare, work }
}

impl Copies {
    fn send(&self) -> String {
        let tip = commit(&self.there, "From the laptop");
        remote::push(&self.there).unwrap();
        tip
    }

    fn check(&self) -> Preview {
        check(&self.here).unwrap()
    }

    fn prose(&self) -> String {
        Project::open(&self.here).unwrap().document(&scene()).unwrap().prose().to_owned()
    }

    fn clean(&self) {
        assert_eq!(run(&self.here, &["status", "--porcelain"]).unwrap(), "");
        assert!(!self.here.join(".git/longhand-update.json").exists());
    }
}

#[test]
fn update_rejects_a_transcript_without_its_recording_identity() {
    if !remote::git_available() {
        return;
    }
    let c = copies();
    Project::open(&c.there).unwrap().enable_transcripts().unwrap();
    let dir = c.there.join("transcripts").join(Uuid::new_v4().to_string());
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{}.json", "a".repeat(64))), "{}").unwrap();
    c.send();
    let error = c.check().prepare().err().expect("orphan transcript");
    assert!(error.to_string().contains("no recording record"), "{error}");
    c.clean();
}

#[test]
fn cancel_then_fast_forward_and_recover_the_previous_draft() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    let old = history::head_id(&c.here).unwrap();
    assert_eq!(c.check().update(), Update::Current);
    save(&c.there, "New text.");
    let tip = c.send();
    let preview = c.check();
    assert_eq!(preview.update(), Update::FastForward);
    assert_eq!(preview.incoming().first().unwrap().summary, "From the laptop");
    assert!(preview.local().is_empty());
    drop(preview);
    assert_eq!(c.prose(), ORIGINAL);
    assert_eq!(history::head_id(&c.here).unwrap(), old);
    assert!(snapshot::list(&c.here).unwrap().is_empty());
    c.clean();
    c.check().prepare().unwrap().apply(&mut c.work).unwrap();
    assert_eq!(history::head_id(&c.here).unwrap(), tip);
    assert_eq!(c.prose(), "New text.");
    c.clean();
    let (draft, available) = snapshot::list(&c.here).unwrap().pop().unwrap();
    assert!(available);
    assert_eq!(draft.commit, old);
    let recovered = snapshot::open_copy(&c.here, &draft, &c.here.with_file_name("copy")).unwrap();
    assert_eq!(recovered.document(&scene()).unwrap().prose(), ORIGINAL);
    assert_eq!(c.check().update(), Update::Current);
}

#[test]
fn independent_paragraphs_move_and_edit_and_both_parents_survive() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    save(&c.here, "Mist.\n\nThe quay.\n\nThe boat.");
    fs::write(c.here.join("research/map"), [0, 9]).unwrap();
    let old = commit(&c.here, "From home");
    assert_eq!(c.check().update(), Update::LocalOnly);
    save(&c.there, "The sea.\n\nA light.\n\nThe boat.");
    fs::rename(c.there.join("research/map"), c.there.join("research/chart")).unwrap();
    let tip = c.send();
    assert!(matches!(remote::push(&c.here), Err(remote::PushError::Rejected(_))));
    let preview = c.check();
    assert_eq!(preview.update(), Update::Merge);
    assert_eq!(preview.local().first().unwrap().summary, "From home");
    assert_eq!(preview.unresolved(), 0);
    assert!(preview.documents().iter().any(|d| d.incoming.starts_with("Moved from")));
    preview.prepare().unwrap().apply(&mut c.work).unwrap();
    assert_eq!(c.prose(), "Mist.\n\nA light.\n\nThe boat.");
    assert!(!c.here.join("research/map").exists());
    assert_eq!(fs::read(c.here.join("research/chart")).unwrap(), [0, 9]);
    assert_eq!(run(&c.here, &["log", "-1", "--format=%P"]).unwrap().trim(), format!("{old} {tip}"));
    c.clean();
    remote::push(&c.here).unwrap();
    assert_eq!(c.check().update(), Update::Current);
}

#[test]
fn bookmark_merge_keeps_headers_whole_and_merges_observations() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Novel");
    Project::create(&root, "Novel").unwrap();
    commit(&root, "Initial");
    let repo = gix::open(&root).unwrap();
    let path = "research/Map.md";
    let original = "<!-- longhand-bookmark {\"address\":\"https://example.test/a\"} -->\nBody";
    let local = original.replace("/a", "/b");
    let incoming = original.replace("/a", "/c");
    let entry = |text: &str| Some((EntryKind::Blob, repo.write_blob(text).unwrap().detach()));
    let combine = |other: &str| combine::combine(&repo, path, entry(original), entry(&local), entry(other)).unwrap();
    let conflict = combine(&incoming);
    assert_eq!(conflict.local, entry(&local));
    assert_eq!(conflict.incoming, entry(&incoming));
    let combined = combine(&original.replace("Body", "New"));
    assert_eq!(combined.local, entry(&local.replace("Body", "New")));
    assert_eq!(combined.incoming, combined.local);
    let invalid = incoming.replace("https:", "file:");
    assert_eq!(combine(&invalid).incoming, entry(&invalid));
}

#[test]
fn conflicting_edits_require_choices_and_keep_uncontested_changes() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    for (dir, text, id, up, byte) in [
        (&c.here, "Fog.\n\nA pier.\n\nThe boat.", "mine", true, 2),
        (&c.there, "The sea.\n\nA dock.\n\nA ship.", "theirs", false, 3),
    ] {
        save(dir, text);
        fs::write(dir.join("research/map"), [0, byte]).unwrap();
        fs::write(
            dir.join(NOTES),
            format!(
                "{{\"id\":\"a\",\"kind\":\"comment\",\"body\":\"{id}\"}}\n{{\"id\":\"{id}\",\"kind\":\"comment\"}}\n"
            ),
        )
        .unwrap();
        Project::open(dir).unwrap().step_document(&Slug::new("two").unwrap(), up).unwrap();
    }
    c.send();
    let mut preview = c.check();
    assert!(preview.uncommitted());
    assert_eq!(preview.unresolved(), 4);
    assert!(preview.clone().prepare().is_err());
    for index in 0..preview.documents().len() {
        let doc = preview.documents().get(index).unwrap();
        if doc.conflict() {
            if doc.path == "research/map" {
                let copy = c.here.with_file_name("map-copy");
                preview.save_copy(index, Side::Incoming, &copy).unwrap();
                assert_eq!(fs::read(&copy).unwrap(), [0, 3]);
                assert!(preview.save_copy(index, Side::Local, &copy).is_err());
                assert!(preview.save_copy(index, Side::Local, &c.here.join("new")).is_err());
            }
            let side = match doc.path.as_str() {
                SCENE | STRUCTURE_FILE => Side::Incoming,
                NOTES | "research/map" => Side::Local,
                path => panic!("{path}"),
            };
            assert!(preview.versions(index).unwrap().proposed.is_none());
            preview.choose(index, side);
            assert!(preview.versions(index).unwrap().proposed.is_some());
        }
    }
    assert_eq!(preview.unresolved(), 0);
    preview.prepare().unwrap().apply(&mut c.work).unwrap();
    assert_eq!(c.prose(), "Fog.\n\nA dock.\n\nA ship.");
    let notes = Project::open(&c.here).unwrap().annotations(&scene());
    assert_eq!(notes.get("a").unwrap().body, "mine");
    assert!(notes.get("mine").is_some() && notes.get("theirs").is_some());
    assert_eq!(fs::read(c.here.join("research/map")).unwrap(), [0, 2]);
    assert_eq!(fs::read(c.here.join(STRUCTURE_FILE)).unwrap(), fs::read(c.there.join(STRUCTURE_FILE)).unwrap());
    c.clean();
}

#[test]
fn merge_keeps_independent_entry_comments_and_issue_replies() {
    use crate::review::{ReviewKey, Target};
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    let mut project = Project::open(&c.here).unwrap();
    let id = project.create_entity(&Slug::new("character").unwrap(), "Mara").unwrap();
    let target = Target::Entry(id.clone());
    let issue = project.report_issue(crate::issue::IssueKind::Other, "Check this", "human", &target).unwrap();
    commit(&c.here, "Shared issue");
    remote::push(&c.here).unwrap();
    run(&c.there, &["pull", "--ff-only"]).unwrap();
    for (root, body) in [(&c.here, "Here"), (&c.there, "There")] {
        let mut p = Project::open(root).unwrap();
        p.reply(&ReviewKey::Issue(issue.clone()), "human", body).unwrap();
        p.comment(&target, "human", body).unwrap();
    }
    commit(&c.here, "Local discussion");
    c.send();
    c.check().prepare().unwrap().apply(&mut c.work).unwrap();
    let reopened = Project::open(&c.here).unwrap();
    assert_eq!(reopened.issue(&issue).unwrap().issue().replies.len(), 2);
    assert_eq!(reopened.entry_annotations(&id).unwrap().iter().count(), 2);
}

#[test]
fn merge_checks_incoming_review_records() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    let mut project = Project::open(&c.there).unwrap();
    let id = project.create_issue(crate::issue::IssueKind::Continuity, "Check the tide", "agent:Jo",
        &[(scene(), 0..7, String::new())], Vec::new()).unwrap();
    c.send();
    c.check().prepare().unwrap().apply(&mut c.work).unwrap();
    assert!(Project::open(&c.here).unwrap().issue(&id).is_some());
    fs::create_dir_all(c.there.join("suggestions")).unwrap();
    fs::write(c.there.join("suggestions/broken.toml"), "id = 'broken'").unwrap();
    c.send();
    assert!(c.check().prepare().is_err());
    assert!(!c.here.join("suggestions/broken.toml").exists());
}

#[test]
fn deleting_the_last_comment_does_not_drop_an_independent_addition() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    fs::remove_file(c.here.join(NOTES)).unwrap();
    let mut text = fs::read_to_string(c.there.join(NOTES)).unwrap();
    text.push_str("{\"id\":\"b\",\"kind\":\"comment\",\"body\":\"new\"}\n");
    fs::write(c.there.join(NOTES), text).unwrap();
    c.send();
    let review = c.check();
    assert_eq!(review.unresolved(), 0);
    review.prepare().unwrap().apply(&mut c.work).unwrap();
    let notes = Project::open(&c.here).unwrap().annotations(&scene());
    assert!(notes.get("a").is_none());
    assert_eq!(notes.get("b").unwrap().body, "new");
    c.clean();
}

#[test]
fn reject_occupied_destination_stale_files_and_changed_revisions() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    save(&c.there, "Incoming");
    fs::write(c.there.join("research/new"), "map").unwrap();
    c.send();
    let pending = c.check().prepare().unwrap();
    fs::write(c.here.join("research/new"), "private").unwrap();
    assert!(pending.apply(&mut c.work).is_err());
    let mut occupied = c.check();
    occupied.choose(0, Side::Incoming);
    let error = occupied.prepare().unwrap().apply(&mut c.work).unwrap_err();
    assert!(error.to_string().contains("Untracked work"));
    assert_eq!(fs::read_to_string(c.here.join("research/new")).unwrap(), "private");
    fs::remove_file(c.here.join("research/new")).unwrap();
    let pending = c.check().prepare().unwrap();
    save(&c.here, "Local");
    assert!(pending.apply(&mut c.work).is_err());
    let mut preview = c.check();
    preview.choose(0, Side::Local);
    let pending = preview.clone().prepare().unwrap();
    commit(&c.here, "Local edit");
    assert!(pending.apply(&mut c.work).is_err());
    save(&c.there, "Later");
    c.send();
    assert!(preview.prepare().is_err());
    assert_eq!(c.prose(), "Local");
    assert!(snapshot::list(&c.here).unwrap().is_empty());
}

#[test]
fn unrelated_and_invalid_combinations_do_not_touch_live_files() {
    if !remote::git_available() {
        return;
    }
    let c = copies();
    let other = c.here.with_file_name("unrelated");
    Project::create(&other, "Elsewhere").unwrap();
    remote::set_remote_url(&other, c.bare.to_str()).unwrap();
    assert!(check(&other).is_err());
    fs::remove_file(c.there.join(SCENE)).unwrap();
    c.send();
    assert!(c.check().prepare().is_err());
    assert_eq!(c.prose(), ORIGINAL);
    fs::copy(other.join(MANIFEST_FILE), c.there.join(MANIFEST_FILE)).unwrap();
    c.send();
    assert!(check(&c.here).is_err());
    remote::set_remote_url(&c.here, Some("/nonexistent/longhand.git")).unwrap();
    assert!(check(&c.here).is_err());
    remote::set_remote_url(&c.here, None).unwrap();
    assert!(check(&c.here).is_err());
    save(&c.here, "Offline");
    commit(&c.here, "Offline writing");
    c.clean();
}

#[test]
fn failed_branch_write_rolls_back_and_retry_keeps_both_sides() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    save(&c.there, "Incoming");
    c.send();
    fs::write(c.here.join("research/letter"), "Keep").unwrap();
    commit(&c.here, "Local");
    let pending = c.check().prepare().unwrap();
    let lock = c.here.join(format!(".git/refs/heads/{}.lock", branch(&c.here).unwrap()));
    fs::write(&lock, "").unwrap();
    assert!(pending.apply(&mut c.work).is_err());
    assert_eq!(c.prose(), ORIGINAL);
    fs::remove_file(lock).unwrap();
    c.clean();
    c.check().prepare().unwrap().apply(&mut c.work).unwrap();
    assert_eq!(c.prose(), "Incoming");
    assert_eq!(fs::read_to_string(c.here.join("research/letter")).unwrap(), "Keep");
    c.clean();
}

#[test]
fn reopening_recovers_interruption_but_never_overwrites_subsequent_edits() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    let before = history::head_id(&c.here).unwrap();
    save(&c.there, "Incoming");
    fs::write(c.there.join("research/letter"), "More").unwrap();
    let after = c.send();
    let preview = c.check();
    let journal = c.here.join(".git/longhand-update.json");
    let state = serde_json::json!({"branch": preview.branch, "before": before, "after": after});
    fs::write(&journal, state.to_string()).unwrap();
    fs::write(c.here.join(SCENE), "outside edit").unwrap();
    assert!(Project::open(&c.here).is_err());
    assert_eq!(fs::read_to_string(c.here.join(SCENE)).unwrap(), "outside edit");
    assert!(agent_access(&c.here).is_err());
    fs::copy(c.there.join(SCENE), c.here.join(SCENE)).unwrap();
    assert_eq!(c.prose(), ORIGINAL);
    c.clean();
    c.check().prepare().unwrap().apply(&mut c.work).unwrap();
    assert_eq!(c.prose(), "Incoming");
    // Interruption after the branch advanced, before index publication.
    fs::write(&journal, state.to_string()).unwrap();
    run(&c.here, &["read-tree", &before]).unwrap();
    assert_eq!(c.prose(), "Incoming");
    c.clean();
}

#[test]
fn adding_scenes_in_the_same_gap_requires_an_order_and_keeps_both() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    for (root, name) in [(&c.here, "Moon"), (&c.there, "Sun")] {
        let mut project = Project::open(root).unwrap();
        let chapter = project.structure.sections.first().unwrap().id.clone();
        project.insert_document_at(&chapter, 1, name).unwrap();
    }
    c.send();
    let mut review = c.check();
    assert_eq!(review.unresolved(), 1);
    assert_eq!(review.documents().first().unwrap().path, STRUCTURE_FILE);
    review.choose(0, Side::Incoming);
    review.prepare().unwrap().apply(&mut c.work).unwrap();
    let p = Project::open(&c.here).unwrap();
    let ids = p.structure.documents().map(Slug::as_str).collect::<Vec<_>>();
    assert_eq!(ids, ["untitled-scene", "sun", "moon", "two", "three"]);
    assert!(p.unplaced_documents().is_empty());
}

#[test]
fn combining_a_deletion_with_a_new_reference_fails_before_live_writes() {
    if !remote::git_available() {
        return;
    }
    let c = copies();
    let mut project = Project::open(&c.here).unwrap();
    let mara = project.create_entity(&Slug::new("character").unwrap(), "Mara").unwrap();
    commit(&c.here, "New character");
    remote::push(&c.here).unwrap();
    let mut work = Vcs::open_or_init(&c.there).unwrap();
    check(&c.there).unwrap().prepare().unwrap().apply(&mut work).unwrap();
    let mut meta = project.document(&scene()).unwrap().meta().clone();
    meta.pov = Some(mara.clone());
    project.set_document_meta(meta).unwrap();
    Project::open(&c.there).unwrap().delete_entity(&mara).unwrap();
    c.send();
    let review = c.check();
    assert_eq!(review.unresolved(), 0);
    let error = review.prepare().err().expect("the merged POV is missing");
    assert!(error.to_string().contains("mara"), "{error}");
    assert!(Project::open(&c.here).unwrap().entity(&mara).is_some());
    assert!(snapshot::list(&c.here).unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn never_write_through_a_link_or_over_ignored_work_or_the_index() {
    if !remote::git_available() {
        return;
    }
    let mut c = copies();
    let folder = c.there.join("research/art");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("cover"), "new").unwrap();
    c.send();
    let local = c.here.join("research/art");
    let outside = c.here.with_file_name("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, &local).unwrap();
    assert!(c.check().prepare().unwrap().apply(&mut c.work).is_err());
    assert!(!outside.join("cover").exists());
    fs::remove_file(&local).unwrap();
    fs::create_dir(&local).unwrap();
    fs::write(local.join("cover"), "private").unwrap();
    fs::write(c.here.join(".git/info/exclude"), "research/art/\n").unwrap();
    assert!(c.check().prepare().unwrap().apply(&mut c.work).is_err());
    assert_eq!(fs::read_to_string(local.join("cover")).unwrap(), "private");
    fs::remove_file(local.join("cover")).unwrap();
    let pending = c.check().prepare().unwrap();
    run(&c.here, &["rm", "--cached", "research/map"]).unwrap();
    assert!(pending.apply(&mut c.work).is_err());
    assert!(run(&c.here, &["diff", "--cached", "--name-only"]).unwrap().contains("research/map"));
}
