//! Changes made to the project folder outside the app (agents, editors,
//! git): the workspace follows them. These call `refresh_from_disk`, what
//! the folder watcher calls after a quiet spell, directly; the watcher
//! itself is tested in `workspace/external/tests.rs`.

use std::fs;
use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind, Status};
use longhand_core::{Project, Slug};

use super::super::{AUTOSAVE_DELAY, Doc};
use super::{init, open_with_root as open};
use crate::binder::BinderRef;
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

const SCENE: &str = "manuscript/scenes/untitled-scene.html";
const NOTES: &str = "annotations/untitled-scene.jsonl";
const MARA: &str = "codex/characters/mara-voss.md";
const PROSE: &str = "Mara walked to Dockside. Mara's hands were cold.";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with Mara and a scene that names her, with the scene open.
fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(
        root.join(MARA),
        "---\nid: mara-voss\ntype: character\nname: Mara Voss\naliases: [Mara]\n---\n\nA smuggler's daughter.\n",
    )
    .unwrap();
    fs::write(root.join(SCENE), format!("<html><head><template id='longhand'>id: untitled-scene\ntitle: Untitled scene\n</template></head><body><p>{PROSE}\n</p></body></html>")).unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn refresh(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
}

fn open_mara(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(slug("mara-voss"), true, window, cx));
    cx.run_until_parked();
}

fn sheet_prose(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, cx| match ws.pane.open.as_ref().map(|o| &o.doc) {
        Some(Doc::Entity(sheet)) => sheet.read(cx).prose(cx),
        _ => panic!("no sheet open"),
    })
}

fn cursor(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> usize {
    workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).cursor(cx))
}

fn set_cursor(workspace: &Entity<Workspace>, offset: usize, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.prose_editor(cx).unwrap();
        editor.update(cx, |editor, cx| editor.set_cursor(offset, window, cx));
    });
    cx.run_until_parked();
}

fn save_state(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, _| format!("{:?}", ws.pane.save_state))
}

/// The open scene's annotations in the editor: `(author, body, status)`.
fn editor_notes(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<(String, String, Status)> {
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.scene_editor().unwrap().read(cx);
        editor.annotations().iter().map(|(a, _)| (a.author.clone(), a.body.clone(), a.status)).collect()
    })
}

/// Comment on `range` in the open scene's editor, as the writer would.
fn comment_in_editor(workspace: &Entity<Workspace>, range: std::ops::Range<usize>, body: &str, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| {
        let editor = ws.scene_editor().unwrap().clone();
        let mut annotation = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
        annotation.body = body.into();
        editor.update(cx, |editor, cx| editor.add_annotation(annotation, Some(range), cx));
    });
    cx.run_until_parked();
}

/// An agent's comment on "Dockside", as one JSONL line.
fn agent_note(id: &str, body: &str) -> String {
    format!(
        "{{\"id\":\"{id}\",\"kind\":\"comment\",\"author\":\"agent:claude\",\"anchor\":{{\"quote\":\"Dockside\",\"prefix\":\"Mara walked to \",\"hint\":15}},\"body\":\"{body}\"}}\n"
    )
}

#[gpui::test]
fn an_entity_edited_outside_reloads_its_clean_sheet_in_place(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    open_mara(&workspace, cx);
    set_cursor(&workspace, 6, cx);

    let text = fs::read_to_string(root.join(MARA)).unwrap();
    fs::write(root.join(MARA), text.replace("A smuggler's daughter.", "A smuggler's eldest daughter.")).unwrap();
    refresh(&workspace, cx);

    assert_eq!(sheet_prose(&workspace, cx), "A smuggler's eldest daughter.\n");
    assert_eq!(cursor(&workspace, cx), 6, "cursor kept");
    assert_eq!(save_state(&workspace, cx), "Saved");

    // A name changed outside: links and cards follow.
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    fs::write(root.join(MARA), text.replace("aliases: [Mara]", "aliases: [Mara, Voss]")).unwrap();
    refresh(&workspace, cx);
    workspace.read_with(cx, |ws, _| assert_eq!(ws.linker.find("Voss").len(), 1));
}

#[gpui::test]
fn an_entity_edited_outside_with_unsaved_edits_is_a_conflict(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    open_mara(&workspace, cx);
    cx.simulate_keystrokes("ctrl-alt-p");
    cx.run_until_parked();
    set_cursor(&workspace, 0, cx);
    cx.simulate_input("Mine. ");
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Pending");

    let theirs = fs::read_to_string(root.join(MARA)).unwrap().replace("A smuggler's", "An agent's");
    fs::write(root.join(MARA), &theirs).unwrap();
    refresh(&workspace, cx);
    assert_eq!(save_state(&workspace, cx), "Conflict");

    // Autosave doesn't write over theirs, even though the project now holds
    // their version (so the on-disk check alone would let it through).
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    cx.simulate_input("More. ");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), theirs);
    assert_eq!(sheet_prose(&workspace, cx), "Mine. More. A smuggler's daughter.\n");

    // Keep mine writes over the file.
    workspace.update(cx, |ws, cx| ws.keep_open(cx));
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Saved");
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(text.ends_with("\nMine. More. A smuggler's daughter.\n"), "{text}");
    refresh(&workspace, cx);
    assert_eq!(save_state(&workspace, cx), "Saved", "our own write is no change");

    // Keep mine finished editing. Start another edit before testing Reload.
    workspace.read_with(cx, |ws, cx| {
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|open| &open.doc) else { panic!() };
        assert!(sheet.read(cx).is_view_mode());
    });
    cx.simulate_keystrokes("ctrl-alt-p");
    cx.run_until_parked();
    cx.simulate_input("Again. ");
    fs::write(root.join(MARA), &theirs).unwrap();
    refresh(&workspace, cx);
    assert_eq!(save_state(&workspace, cx), "Conflict");
    workspace.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
    cx.run_until_parked();
    assert_eq!(sheet_prose(&workspace, cx), "An agent's daughter.\n");
    assert_eq!(save_state(&workspace, cx), "Saved");
}

#[gpui::test]
fn the_open_scene_edited_outside(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    set_cursor(&workspace, 10, cx);
    fs::write(root.join(SCENE), format!("<html><head><template id='longhand'>id: untitled-scene\ntitle: Untitled scene\n</template></head><body><p>{PROSE} Then rain.\n</p></body></html>")).unwrap();
    refresh(&workspace, cx);
    let text = workspace.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).text(cx));
    assert_eq!(text, format!("{PROSE} Then rain.\n"));
    assert_eq!(cursor(&workspace, cx), 10);

    // Deleted: closed, and said so.
    fs::remove_file(root.join(SCENE)).unwrap();
    refresh(&workspace, cx);
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.pane.open.is_none());
        let notice = ws.notice.as_ref().unwrap();
        assert!(notice.contains("untitled-scene was deleted outside Longhand"), "{notice}");
        let binder = ws.binder.read(cx);
        let labels: Vec<String> = (0..).map_while(|ix| binder.entry(ix).map(|e| e.item().label.to_string())).collect();
        assert!(!labels.contains(&"Untitled scene".to_owned()), "{labels:?}");
    });
}

#[gpui::test]
fn an_annotation_added_outside_merges_with_unsaved_ones(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    comment_in_editor(&workspace, 0..4, "Full name?", cx);
    assert_eq!(save_state(&workspace, cx), "Pending");

    fs::write(root.join(NOTES), agent_note("ag01", "Which dock?")).unwrap();
    refresh(&workspace, cx);
    let notes = editor_notes(&workspace, cx);
    assert_eq!(
        notes,
        [
            ("agent:claude".into(), "Which dock?".into(), Status::Open),
            ("human".into(), "Full name?".into(), Status::Open)
        ]
    );
    let range = workspace.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).annotations().range("ag01"));
    assert_eq!(range, Some(15..23), "placed in the prose");

    // Saved: both in the file, and nothing more to merge.
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let file = fs::read_to_string(root.join(NOTES)).unwrap();
    assert!(file.contains("ag01") && file.contains("Full name?"), "{file}");
    refresh(&workspace, cx);
    assert_eq!(editor_notes(&workspace, cx).len(), 2);

    // The agent resolves its comment while the writer types before it: the
    // resolve arrives, and the range stays exact.
    set_cursor(&workspace, 0, cx);
    cx.simulate_input("So. ");
    cx.run_until_parked();
    let file = fs::read_to_string(root.join(NOTES)).unwrap();
    let resolved: String = file
        .lines()
        .map(|line| {
            let mut v: serde_json::Value = serde_json::from_str(line).unwrap();
            if v["id"] == "ag01" {
                v["status"] = "resolved".into();
            }
            format!("{v}\n")
        })
        .collect();
    fs::write(root.join(NOTES), &resolved).unwrap();
    refresh(&workspace, cx);
    let notes = editor_notes(&workspace, cx);
    assert_eq!(notes[0].2, Status::Resolved, "{resolved}");
    let range = workspace.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).annotations().range("ag01"));
    assert_eq!(range, Some(19..27));
}

#[gpui::test]
fn an_annotation_written_between_refreshes_merges_on_save(cx: &mut TestAppContext) {
    // The agent writes just before autosave, and the watcher hasn't fired
    // yet: the save merges instead of overwriting, and the editor takes
    // the agent's comment in.
    let (_dir, root, workspace, cx) = setup(cx);
    comment_in_editor(&workspace, 0..4, "Full name?", cx);
    fs::write(root.join(NOTES), agent_note("ag01", "Which dock?")).unwrap();
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let file = fs::read_to_string(root.join(NOTES)).unwrap();
    assert!(file.contains("ag01") && file.contains("Full name?"), "{file}");
    assert_eq!(editor_notes(&workspace, cx).len(), 2);

    // The next save keeps it too.
    cx.simulate_input("x");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let file = fs::read_to_string(root.join(NOTES)).unwrap();
    assert!(file.contains("ag01"), "{file}");
    refresh(&workspace, cx);
    assert_eq!(editor_notes(&workspace, cx).len(), 2);
}

#[gpui::test]
fn a_new_entity_appears_in_the_binder(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    fs::write(root.join("codex/characters/reyes.md"), "---\nid: reyes\ntype: character\nname: Captain Reyes\n---\n").unwrap();
    refresh(&workspace, cx);
    workspace.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::Entity(slug("reyes")), cx));
    workspace.read_with(cx, |ws, cx| {
        let selected = ws.binder.read(cx).selected_item().map(|i| i.label.to_string());
        assert_eq!(selected.as_deref(), Some("Captain Reyes"));
        assert!(ws.linker.has_entity(&slug("reyes")));
        assert!(ws.cards.contains_key(&slug("reyes")));
    });
}
