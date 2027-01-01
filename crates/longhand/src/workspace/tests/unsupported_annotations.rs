//! Old scene annotations survive saves without becoming feedback or editor commands.

use std::fs;
use std::path::PathBuf;

use gpui::{TestAppContext, VisualTestContext};
use longhand_core::annotation::{Kind, Status};
use longhand_core::export::archive;
use longhand_core::{Project, Slug};

use super::{init, open_with_root as open};
use crate::ui_state::UiStateStore;

const PROSE: &str = "Nobody was waiting. The tide was out.";
const OLD: &str = r#"{"id":"changed","kind":"revision","author":"human","created":"2026-12-13T10:00:00Z","anchor":{"quote":"tide","hint":24},"pass":"trim","original":"sea"}
{"id":"deleted","kind":"revision","anchor":{"quote":"","hint":24,"prefix":"The ","suffix":"tide"},"original":"evening "}
{"id":"added","kind":"revision","anchor":{"quote":"Nobody","hint":0},"original":""}
{"id":"lost","kind":"revision","anchor":{"quote":"A vanished paragraph from another chapter."},"original":"Once upon a time."}
"#;
const SUGGESTION: &str = r#"{"id":"reader","kind":"suggestion","author":"human","anchor":{"quote":"tide","hint":24},"replacement":"moon"}"#;

fn project(dir: &tempfile::TempDir, extra: &str) -> (PathBuf, Slug) {
    let root = dir.path().join("novel");
    let mut project = Project::create(&root, "Novel").unwrap();
    let scene = Slug::new("untitled-scene").unwrap();
    project.save_document_prose(&scene, PROSE).unwrap();
    fs::create_dir_all(root.join("annotations")).unwrap();
    fs::write(project.annotations_path(&scene), format!("{OLD}{extra}")).unwrap();
    (root, scene)
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

// Unsupported records, even unplaced ones, never count as feedback (docs/spec/review.md#review-003).
#[gpui::test]
fn old_records_stay_private_through_edits_and_archiving(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let (root, scene) = project(&dir, "");
    let (ws, cx) = open(cx, &root, UiStateStore::none());
    run(cx, "ctrl-alt-h");
    ws.read_with(cx, |ws, cx| {
        assert!(!ws.marks.clean_page);
        assert!(ws.annotated_editor(cx).unwrap().read(cx).marks().is_empty());
        assert_eq!(ws.annotation_list(cx).unwrap(), Default::default());
        assert!(ws.project.review(None).0.is_empty());
        assert_eq!(
            fs::read_to_string(ws.project.annotations_path(&scene)).unwrap(),
            OLD
        );
    });
    run(cx, "ctrl-home");
    cx.simulate_input("Now ");
    run(cx, "ctrl-s");
    ws.update(cx, |ws, cx| ws.save_now(cx));
    let file = dir.path().join("saved.longhand.zip");
    archive::write(&root, &file, Default::default()).unwrap();
    let copy = Project::open(archive::unpack(&file, &dir.path().join("copy")).unwrap()).unwrap();
    assert!(
        copy.document(&scene)
            .unwrap()
            .prose()
            .contains(&format!("Now {PROSE}"))
    );
    let notes = copy.annotations(&scene);
    let changed = notes.get("changed").unwrap();
    assert_eq!(changed.kind, Kind::Other("revision".into()));
    assert_eq!(changed.author, "human");
    assert_eq!(changed.created, "2026-12-13T10:00:00Z");
    assert_eq!(changed.extra["pass"], "trim");
    for (id, original) in [
        ("changed", "sea"),
        ("deleted", "evening "),
        ("added", ""),
        ("lost", "Once upon a time."),
    ] {
        assert_eq!(notes.get(id).unwrap().original.as_deref(), Some(original));
    }
    assert!(copy.review(None).0.is_empty());
}

#[gpui::test]
fn shortcuts_target_only_the_overlapping_suggestion(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let (root, scene) = project(&dir, SUGGESTION);
    let (ws, cx) = open(cx, &root, UiStateStore::none());
    run(cx, "ctrl-alt-h");
    ws.update_in(cx, |ws, window, cx| {
        assert_eq!(ws.project.review(None).0.len(), 1);
        let list = ws.annotation_list(cx).unwrap();
        assert_eq!(list.open.len(), 1);
        assert_eq!(list.open[0].id, "reader");
        assert!(list.orphaned.is_empty());
        let editor = ws.annotated_editor(cx).unwrap();
        editor.update(cx, |editor, cx| editor.set_cursor(25, window, cx));
    });
    run(cx, "ctrl-alt-x ctrl-s");
    let saved = Project::open(&root).unwrap();
    assert_eq!(
        saved.annotations(&scene).get("reader").unwrap().status,
        Status::Rejected
    );
    run(cx, "ctrl-z ctrl-alt-a ctrl-s");
    let saved = Project::open(&root).unwrap();
    assert!(
        saved
            .document(&scene)
            .unwrap()
            .prose()
            .contains("The moon was out.")
    );
    assert!(saved.annotations(&scene).get("changed").is_some());
    run(cx, "ctrl-z ctrl-s");
    let saved = Project::open(&root).unwrap();
    assert!(saved.document(&scene).unwrap().prose().contains(PROSE));
    assert!(
        saved
            .annotations(&scene)
            .get("reader")
            .unwrap()
            .status
            .is_open()
    );
}

#[gpui::test]
fn retired_preferences_and_bindings_leave_other_choices_intact(cx: &mut TestAppContext) {
    init(cx);
    let state: crate::ui_state::UiState =
        toml::from_str("clean_page = false\nhide_revision_marks = true\nhide_comments = true")
            .unwrap();
    assert!(state.marks.hide_comments && !state.marks.clean_page);
    assert!(
        !toml::to_string(&state)
            .unwrap()
            .contains("hide_revision_marks")
    );
    let keys = r#"[[section]]
        [section.bindings]
        "ctrl-1" = "workspace::ToggleRevisionMarks"
        "ctrl-2" = "scene_editor::AcceptRevisionMark"
        "ctrl-3" = "scene_editor::RevertRevisionMark"
        "ctrl-4" = "workspace::ToggleCommentMarks"
    "#;
    cx.update(|cx| {
        let parsed = crate::keymap::parse("keymap.toml", keys, "space", cx);
        assert_eq!(parsed.problems.len(), 3, "{:?}", parsed.problems);
        assert_eq!(parsed.bindings.len(), 1);
    });
}
