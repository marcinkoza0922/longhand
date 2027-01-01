//! The observer should catch plausible false successes and preserve the evidence for replay.

use std::collections::BTreeSet;
use std::fs;

use super::goals::{ARRIVAL, GOALS};
use super::report::{self, Record, State};
use super::{Run, folder, prepare};

fn frame(line: &str) -> Record {
    Record {
        line: line.to_string(),
        frame: None,
        inputs: 0,
        preset: "standard".into(),
        state: State {
            project: Some("sample".into()),
            active: Some(ARRIVAL.into()),
            saved: true,
            writing: true,
            cursor: Some(12),
            ..State::default()
        },
    }
}

#[test]
fn catalog_is_unique_and_valid_for_every_profile() {
    let mut ids = BTreeSet::new();
    for goal in GOALS {
        assert!(ids.insert(goal.id));
        for profile in super::PROFILES {
            Run::new(profile, goal.id).validate().unwrap();
        }
    }
    assert!(Run::new("mouse", "missing").validate().is_err());
    assert!(Run::new("wrong", "start").validate().is_err());
    let mut too_large = Run::new("vim", "compare");
    too_large.size = (64000, 64000);
    assert!(too_large.validate().is_err());
}

#[test]
fn comparison_requires_both_documents_in_sight_then_the_original_writing_position() {
    let run = Run::new("standard", "compare");
    let mut trace = [frame(""), frame("key enter"), frame("done")];
    let check = |frames: &[Record]| {
        report::evaluate(std::path::Path::new("."), &run, frames, &[])
            .unwrap()
            .0
    };
    assert_eq!(check(&trace), "FAIL");
    trace[1].state.other = Some("scene:the-lantern".into());
    assert_eq!(check(&trace), "FAIL", "narrow window");
    trace[1].state.both = true;
    trace[1].state.covered = true;
    assert_eq!(check(&trace), "FAIL", "covered by a dialog");
    trace[1].state.covered = false;
    assert_eq!(check(&trace), "PASS");
    trace[2].state.writing = false;
    assert_eq!(check(&trace), "FAIL");
    trace[2].state.writing = true;
    trace[2].state.cursor = Some(0);
    assert_eq!(check(&trace), "FAIL");
    trace[2].state.cursor = Some(12);
    trace[2].state.saved = false;
    assert_eq!(check(&trace), "FAIL");
    trace[2].state.saved = true;
    trace[1].state.manual = true;
    assert_eq!(check(&trace), "REVIEW");
    trace[2].line = "stuck cannot close".into();
    assert_eq!(check(&trace), "INCOMPLETE");
}

#[test]
fn distinguishes_review_incomplete_and_observed_navigation() {
    let mut trace = [frame(""), frame("key enter"), frame("done")];
    let status = |goal, trace: &[Record]| {
        report::evaluate(std::path::Path::new("."), &Run::new("mouse", goal), trace, &[])
            .unwrap()
            .0
    };
    assert_eq!(status("pdf", &trace), "REVIEW");
    assert_eq!(status("next", &trace[..2]), "INCOMPLETE");
    assert_eq!(status("next", &trace), "FAIL");
    trace[2].state.active = Some("scene:the-lantern".into());
    assert_eq!(status("next", &trace), "PASS");
    trace[2].state = frame("").state;
    trace[1].state.active = Some("scene:the-crossing".into());
    assert_eq!(status("back", &trace), "PASS");
    trace[1].state.focus_mode = true;
    assert_eq!(status("quiet", &trace), "PASS");
    trace[2].preset = "vim".into();
    assert_eq!(status("quiet", &trace), "REVIEW");
}

#[test]
fn outline_scope_alone_does_not_prove_the_scene_table_is_visible() {
    let run = Run::new("standard", "table");
    let mut trace = [frame(""), frame("done")];
    let check = |trace: &[Record]| report::evaluate(std::path::Path::new("."), &run, trace, &[]).unwrap().0;
    trace[1].state.active = Some("section:chapter-1".into());
    assert_eq!(check(&trace), "FAIL");
    trace[1].state.active = Some("manuscript:outline".into());
    assert_eq!(check(&trace), "REVIEW");
    trace[1].state.scene_table = Some(false);
    assert_eq!(check(&trace), "FAIL");
    trace[1].state.scene_table = Some(true);
    assert_eq!(check(&trace), "PASS");
}

#[test]
fn opening_issues_with_a_spelling_filter_does_not_show_all_feedback() {
    let run = Run::new("standard", "feedback");
    let mut trace = [frame(""), frame("done")];
    let check = |trace: &[Record]| report::evaluate(std::path::Path::new("."), &run, trace, &[]).unwrap().0;
    trace[1].state.active = Some("view:issues".into());
    trace[1].state.project_issues = Some(false);
    assert_eq!(check(&trace), "FAIL");
    trace[1].state.project_issues = Some(true);
    assert_eq!(check(&trace), "PASS");
}

#[test]
fn cannot_reuse_an_existing_folder_and_file_changes_refute_a_claimed_success() {
    let temp = tempfile::tempdir().unwrap();
    let dir = folder(Some(&temp.path().join("run"))).unwrap();
    let run = Run::new("standard", "next");
    let book = prepare(&dir, &run, run.validate().unwrap()).unwrap().unwrap();
    let file = book.join("manuscript/scenes/untitled-scene.html");
    fs::write(&file, "unintended change").unwrap();
    assert!(folder(Some(&dir)).is_err());
    assert_eq!(fs::read_to_string(file).unwrap(), "unintended change");
    report::finish(&dir).unwrap();
    let changed: Vec<String> = serde_json::from_slice(&fs::read(dir.join("changes.json")).unwrap()).unwrap();
    assert_eq!(changed, ["book/manuscript/scenes/untitled-scene.html"]);
    let mut trace = [frame(""), frame("done")];
    trace[1].state.active = Some("scene:the-lantern".into());
    assert_eq!(
        report::evaluate(std::path::Path::new("."), &run, &trace, &changed)
            .unwrap()
            .0,
        "FAIL"
    );
}

#[test]
fn replay_preserves_text_and_notes_but_never_supplies_observer_state_as_input() {
    let dir = tempfile::tempdir().unwrap();
    let records = ["", "expect a menu", "text a b  ", "incomplete"].map(|line| {
        serde_json::json!({"frame": null, "line": line, "state": {"active": "secret"}, "inputs": 0, "preset":"vim"})
            .to_string()
    });
    fs::write(dir.path().join("trace.jsonl"), records.join("\n")).unwrap();
    assert_eq!(report::script(dir.path()).unwrap(), "\nexpect a menu\ntext a b  ");
}

#[test]
fn opening_line_is_checked_on_disk_including_the_other_fields() {
    use longhand_core::{Project, Slug};

    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let run = Run::new("standard", "first-line");
    let book = prepare(dir, &run, run.validate().unwrap()).unwrap().unwrap();
    let trace = [frame(""), frame("done")];
    let status = || report::evaluate(dir, &run, &trace, &[]).unwrap().0;
    assert_eq!(status(), "FAIL");
    let mut project = Project::open(&book).unwrap();
    let id = Slug::new("untitled-scene").unwrap();
    project.save_document_prose(&id, "It was raining.").unwrap();
    assert_eq!(status(), "PASS");
    project.rename_document(&id, "Rain").unwrap();
    assert_eq!(status(), "FAIL");
}
