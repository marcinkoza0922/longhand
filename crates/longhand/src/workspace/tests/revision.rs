//! Revision passes end to end: started by name with the keys, kept in
//! `longhand.toml` and UI state, marks saved with the scene and found again
//! on reopening; the status bar; accepting a pass across the manuscript;
//! deleting a pass; the inspector and the annotation picker.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use longhand_core::Project;

use super::{init, open_with_root as open};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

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

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn text(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).text(cx))
}

fn set_cursor(workspace: &Entity<Workspace>, at: usize, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        editor.update(cx, |editor, cx| editor.state().update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    });
    cx.run_until_parked();
}

/// The open scene's revision marks: (text now, original, pass).
fn marks(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<(String, String, String)> {
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        let text = editor.text(cx);
        (editor.annotations().iter())
            .filter(|(a, _)| a.is_revision())
            .map(|(a, r)| {
                let now = r.map_or(String::new(), |r| text[r.clone()].to_owned());
                (now, a.original.clone().unwrap_or_default(), a.pass.clone().unwrap_or_default())
            })
            .collect()
    })
}

fn dialog_open(cx: &mut VisualTestContext) -> bool {
    cx.update(gpui_kit::component::WindowExt::has_active_dialog)
}

#[gpui::test]
fn a_pass_started_by_name_marks_edits_and_is_remembered(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let state = dir.path().join("state/ui.toml");
    {
        let (workspace, cx) = open(cx, &root, UiStateStore::at(state.clone()));
        draw(cx);
        assert!(cx.debug_bounds("revision-pass").is_none(), "no pass, nothing in the status bar");

        // Ctrl+K P, a new name, Enter: a pass with the first color.
        run(cx, "ctrl-k p");
        assert!(dialog_open(cx), "the picker");
        cx.simulate_input("Pass 2 – dialogue");
        run(cx, "enter");
        let toml = fs::read_to_string(root.join("longhand.toml")).unwrap();
        assert!(toml.contains("[[revision.passes]]"), "{toml}");
        assert!(toml.contains("name = \"Pass 2 – dialogue\"") && toml.contains("color = \"thread-1\""), "{toml}");
        let id = workspace.read_with(cx, |ws, _| ws.revision_pass().map(str::to_owned)).expect("active");
        assert_eq!(id, "pass-2-dialogue");
        draw(cx);
        assert!(cx.debug_bounds("revision-pass").is_some(), "the status bar names it");

        // Typing is marked; saving writes the mark.
        workspace.update_in(cx,|ws,w,cx|ws.open_scene(longhand_core::Slug::new("untitled-scene").unwrap(),true,w,cx));
        set_cursor(&workspace, PROSE.len(), cx);
        cx.simulate_input(" Not yet.");
        assert_eq!(marks(&workspace, cx), vec![(" Not yet.".into(), String::new(), id.clone())]);
        run(cx, "ctrl-s");
        let saved = fs::read_to_string(root.join(NOTES)).unwrap();
        assert!(saved.contains(r#""kind":"revision""#) && saved.contains(&format!(r#""pass":"{id}""#)), "{saved}");

        // The inspector lists it under its pass; the annotation picker finds it.
        let list = workspace.read_with(cx, |ws, cx| ws.annotation_list(cx)).unwrap();
        assert_eq!(list.revisions.len(), 1);
        assert_eq!((list.revisions[0].name.as_str(), list.revisions[0].rows.len()), ("Pass 2 – dialogue", 1));
        set_cursor(&workspace, 0, cx);
        run(cx, "ctrl-alt-h");
        run(cx, "ctrl-shift-o");
        cx.simulate_input("Not yet");
        run(cx, "enter");
        let cursor = workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).cursor(cx));
        assert_eq!(cursor, PROSE.len());
        workspace.update(cx, |ws, cx| ws.shutdown(cx));
    }

    // Reopened: the pass is still active, the mark found again.
    let (workspace, cx) = open(cx, &root, UiStateStore::at(state));
    assert_eq!(
        workspace.read_with(cx, |ws, _| ws.revision_pass().map(str::to_owned)).as_deref(),
        Some("pass-2-dialogue")
    );
    assert_eq!(marks(&workspace, cx), vec![(" Not yet.".into(), String::new(), "pass-2-dialogue".into())]);

    // Clicking the status bar's pass opens the picker; Stop ends marking.
    draw(cx);
    let label = cx.debug_bounds("revision-pass").unwrap();
    cx.simulate_click(label.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(dialog_open(cx));
    run(cx, "escape");
    cx.dispatch_action(super::super::revision::StopRevisionPass);
    cx.run_until_parked();
    set_cursor(&workspace, 0, cx);
    cx.simulate_input("So. ");
    assert_eq!(marks(&workspace, cx).len(), 1, "not marked without a pass");
    draw(cx);
    assert!(cx.debug_bounds("revision-pass").is_none());
}

#[gpui::test]
fn accepting_a_pass_clears_its_marks_everywhere(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    with_marks(&root);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    assert_eq!(marks(&workspace, cx), vec![("tide".into(), "sea".into(), "dialogue".into())]);

    cx.dispatch_action(super::super::revision::AcceptAllMarksOfPass);
    cx.run_until_parked();
    run(cx, "enter"); // the pass
    assert!(dialog_open(cx), "asks first");
    run(cx, "enter"); // Accept all
    assert!(marks(&workspace, cx).is_empty());
    assert_eq!(text(&workspace, cx), format!("{PROSE}\n"), "the text stays");
    assert!(!fs::read_to_string(root.join(HARBOUR_NOTES)).unwrap_or_default().contains("m2"), "the other scene's too");

    // The open scene's accept is an undo step.
    run(cx, "ctrl-z");
    assert_eq!(marks(&workspace, cx).len(), 1);
}

#[gpui::test]
fn deleting_a_pass_accepts_its_marks_and_stops_it(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    with_marks(&root);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update(cx, |ws, cx| ws.set_active_pass(Some("dialogue".into()), cx));

    cx.dispatch_action(super::super::revision::DeleteRevisionPass);
    cx.run_until_parked();
    run(cx, "enter");
    assert!(dialog_open(cx), "asks first");
    run(cx, "enter");
    assert!(marks(&workspace, cx).is_empty());
    assert!(!fs::read_to_string(root.join("longhand.toml")).unwrap().contains("revision.passes"));
    assert!(!fs::read_to_string(root.join(HARBOUR_NOTES)).unwrap_or_default().contains("m2"));
    assert_eq!(workspace.read_with(cx, |ws, _| ws.revision_pass().map(str::to_owned)), None, "no longer active");
}

#[gpui::test]
fn a_new_pass_takes_the_next_free_color_and_can_be_renamed(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    with_marks(&root);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update_in(cx, |ws, window, cx| ws.start_new_pass("Pacing", window, cx));
    let passes = workspace.read_with(cx, |ws, _| ws.pass_infos());
    assert_eq!(
        passes.iter().map(|p| (p.id.as_str(), p.color.as_str())).collect::<Vec<_>>(),
        vec![("dialogue", "thread-2"), ("pacing", "thread-1")]
    );

    // Rename: pick the pass (the active one is first), then a new name.
    cx.dispatch_action(super::super::revision::RenameRevisionPass);
    cx.run_until_parked();
    run(cx, "enter");
    run(cx, "ctrl-a");
    cx.simulate_input("Tempo");
    run(cx, "enter");
    let toml = fs::read_to_string(root.join("longhand.toml")).unwrap();
    assert!(toml.contains("name = \"Tempo\"") && toml.contains("id = \"pacing\""), "{toml}");

    // Typing the name of a pass that exists picks it rather than making one.
    run(cx, "ctrl-k p");
    cx.simulate_input("dialogue");
    run(cx, "enter");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.revision_pass().map(str::to_owned)).as_deref(), Some("dialogue"));
    assert_eq!(workspace.read_with(cx, |ws, _| ws.pass_infos().len()), 2);
}
