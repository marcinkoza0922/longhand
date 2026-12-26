//! Previous edits survive reopening and can be decided individually.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{TestAppContext, VisualTestContext};
use longhand_core::Project;

use super::{init, open_with_root as open};
use crate::ui_state::UiStateStore;

const SCENE: &str = "manuscript/scenes/untitled-scene.html";
const NOTES: &str = "annotations/untitled-scene.jsonl";
const HARBOUR_NOTES: &str = "annotations/harbour.jsonl";
const PROSE: &str = "Nobody was waiting. The tide was out.";

/// A project with two scenes (`untitled-scene`, then `harbour`).
fn project(dir: &tempfile::TempDir) -> PathBuf {
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.create_scene(&chapter, "Harbour").unwrap();
    let root = project.root().to_path_buf();
    fs::write(root.join(SCENE), format!("<html><head><template id='longhand'>id: untitled-scene\ntitle: Untitled scene\n</template></head><body><p>{PROSE}\n</p></body></html>")).unwrap();
    fs::write(
        root.join("manuscript/scenes/harbour.html"),
        "<html><head><template id='longhand'>id: harbour\ntitle: Harbour\n</template></head><body><p>The sea was grey.\n</p></body></html>",
    )
    .unwrap();
    root
}

/// A pass in `longhand.toml`, and a mark of it in each scene.
fn with_marks(root: &Path) {
    let manifest = root.join("longhand.toml");
    let toml = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        format!("{toml}\n[[revision.passes]]\nid = \"dialogue\"\nname = \"Dialogue\"\ncolor = \"thread-2\"\n"),
    )
    .unwrap();
    let mark = |id: &str, quote: &str, hint: usize, original: &str| {
        format!(
            r#"{{"id":"{id}","kind":"revision","author":"human","created":"2026-12-13T10:00:00Z","anchor":{{"quote":"{quote}","hint":{hint}}},"pass":"dialogue","original":"{original}"}}"#
        ) + "\n"
    };
    fs::create_dir_all(root.join("annotations")).unwrap();
    fs::write(root.join(NOTES), mark("m1", "tide", 24, "sea")).unwrap();
    fs::write(root.join(HARBOUR_NOTES), mark("m2", "grey", 13, "blue")).unwrap();
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}


#[gpui::test]
fn keeping_one_previous_edit_leaves_the_other_scene_intact(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    with_marks(&root);
    let (ws, cx) = open(cx, &root, UiStateStore::none());
    cx.dispatch_action(crate::workspace::revision::ToggleRevisionMarks);
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        editor.update(cx, |editor, cx| editor.reveal_annotation("m1", window, cx));
    });
    run(cx, "ctrl-alt-a ctrl-s");
    ws.update(cx, |ws, cx| ws.save_now(cx));
    let reopened = Project::open(&root).unwrap();
    assert!(reopened.annotations(&longhand_core::Slug::new("untitled-scene").unwrap()).revision_marks().is_empty());
    assert_eq!(reopened.annotations(&longhand_core::Slug::new("harbour").unwrap()).revision_marks().len(), 1);
    assert!(fs::read_to_string(root.join("longhand.toml")).unwrap().contains("revision.passes"));
}

#[gpui::test]
fn reverting_a_previous_edit_from_issues_restores_the_prose_and_undo(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    with_marks(&root);
    let (ws, cx) = open(cx, &root, UiStateStore::none());
    run(cx, "ctrl-shift-r");
    ws.update_in(cx, |ws, window, cx| {
        let key = longhand_core::review::ReviewKey::Scene(longhand_core::Slug::new("untitled-scene").unwrap(), "m1".into());
        ws.issues().unwrap().update(cx, |page, cx| page.reveal_key(&key, window, cx));
    });
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| {
        let row = ws.issues().unwrap().read(cx).row().unwrap().clone();
        ws.decide_feedback(&row, false, window, cx);
    });
    cx.run_until_parked();
    ws.update(cx, |ws, cx| ws.save_now(cx));
    let scene = longhand_core::Slug::new("untitled-scene").unwrap();
    let p = Project::open(&root).unwrap();
    assert!(p.scene(&scene).unwrap().prose().contains("The sea was out."));
    assert!(p.annotations(&scene).revision_marks().is_empty());
    run(cx, "ctrl-z ctrl-s");
    let p = Project::open(&root).unwrap();
    assert!(p.scene(&scene).unwrap().prose().contains(PROSE));
    assert_eq!(p.annotations(&scene).revision_marks().len(), 1);
}
