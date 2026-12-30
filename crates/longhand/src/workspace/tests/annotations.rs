//! Annotations end to end: made with the keys and prompts, saved with the
//! scene, anchored again on reopening; suggestions applied; link overrides
//! reaching the mention index; orphans placed from the inspector.

mod suggesting;

use std::fs;
use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::annotation::{Kind, Status};
use longhand_core::{Project, Slug};

use super::{init, open_with_root as open};
use crate::inspector::{AnnotationRequest, InspectorEvent};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

const SCENE: &str = "manuscript/scenes/untitled-scene.html";
const NOTES: &str = "annotations/untitled-scene.jsonl";
const PROSE: &str = "Mara walked to Dockside. Mara's hands were cold.";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with Mara and a scene that names her twice.
fn project(dir: &tempfile::TempDir) -> PathBuf {
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(
        root.join("codex/characters/mara-voss.md"),
        "---\nid: mara-voss\ntype: character\nname: Mara Voss\naliases: [Mara]\n---\n\nA smuggler's daughter.\n",
    )
    .unwrap();
    fs::write(root.join(SCENE), format!("<html><head><template id='longhand'>id: untitled-scene\ntitle: Untitled scene\n</template></head><body><p>{PROSE}\n</p></body></html>")).unwrap();
    root
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn select(workspace: &Entity<Workspace>, range: std::ops::Range<usize>, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        editor.update(cx, |editor, cx| editor.state().update(cx, |s, cx| s.set_selected_range(range, cx)));
    });
    cx.run_until_parked();
}

fn text(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).text(cx))
}

/// An annotation as the tests look at it: id, kind, status, range, body.
type Row = (String, Kind, Status, Option<std::ops::Range<usize>>, String);

/// Every annotation of the open scene.
fn annotations(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<Row> {
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        let all = editor.read(cx).annotations();
        all.iter().map(|(a, r)| (a.id.clone(), a.kind.clone(), a.status, r.cloned(), a.body.clone())).collect()
    })
}

fn notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string()))
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

#[gpui::test]
fn draft_marks_can_be_found_by_passage_after_reopening(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let original = {
        let (ws, cx) = open(cx, &root, UiStateStore::none());
        let original = text(&ws, cx);
        for range in [0..4, 15..23] {
            select(&ws, range, cx);
            cx.dispatch_action(crate::editor::annotations::MarkAsTodo);
            cx.run_until_parked();
            run(cx, "enter");
        }
        run(cx, "ctrl-s");
        ws.update(cx, |ws, cx| ws.shutdown(cx));
        original
    };
    let (ws, cx) = open(cx, &root, UiStateStore::none());
    run(cx, "ctrl-shift-p");
    cx.simulate_input("todo");
    run(cx, "enter");
    assert_eq!(crate::picker::testing::rows(cx), ["“Mara”", "“Dockside”"]);
    cx.simulate_input("Dockside");
    run(cx, "enter");
    ws.read_with(cx, |ws, cx| assert_eq!(ws.scene_editor().unwrap().read(cx).cursor(cx), 15));
    assert_eq!(text(&ws, cx), original);
}

#[gpui::test]
fn a_comment_follows_edits_and_is_anchored_after_reopening(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let id = {
        let (workspace, cx) = open(cx, &root, UiStateStore::none());
        select(&workspace, 15..23, cx); // "Dockside"
        run(cx, "ctrl-alt-m");
        cx.simulate_input("Where is this?");
        run(cx, "ctrl-enter");
        assert_eq!(notice(&workspace, cx), None);
        let all = annotations(&workspace, cx);
        assert_eq!(all.len(), 1);
        let (id, kind, _, range, body) = all[0].clone();
        assert_eq!((kind, range, body.as_str()), (Kind::Comment, Some(15..23), "Where is this?"));

        // Typing before it moves it.
        select(&workspace, 0..0, cx);
        cx.simulate_input("Then ");
        cx.run_until_parked();
        assert_eq!(annotations(&workspace, cx)[0].3, Some(20..28));

        // A reply, with the cursor in the comment.
        select(&workspace, 22..22, cx);
        run(cx, "ctrl-alt-r");
        cx.simulate_input("The old quarter.");
        run(cx, "ctrl-enter");
        let all = annotations(&workspace, cx);
        assert_eq!(all.len(), 2);
        assert_eq!((all[1].1.clone(), all[1].3.clone()), (Kind::Comment, None), "a reply has no range of its own");

        // The inspector lists it live, with its reply.
        let list = workspace.read_with(cx, |ws, cx| ws.annotation_list(cx)).unwrap();
        assert_eq!(list.open.len(), 1);
        assert_eq!((list.open[0].excerpt.as_str(), list.open[0].replies), ("Dockside", 1));

        run(cx, "ctrl-s");
        let saved = fs::read_to_string(root.join(NOTES)).unwrap();
        assert!(saved.contains(r#""quote":"Dockside""#) && saved.contains(r#""hint":20"#), "{saved}");
        assert!(fs::read_to_string(root.join(SCENE)).unwrap().contains("Then Mara walked"));
        workspace.update(cx, |ws, cx| ws.shutdown(cx));
        id
    };

    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let all = annotations(&workspace, cx);
    let comment = all.iter().find(|a| a.0 == id).expect("loaded");
    assert_eq!(comment.3, Some(20..28));
    assert_eq!(&text(&workspace, cx)[20..28], "Dockside");
    run(cx, "ctrl-alt-h");
    let marks = workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).marks());
    assert_eq!(marks.len(), 1, "its mark is set once marks are shown");
}

#[gpui::test]
fn suggestions_apply_as_one_undo_step_and_block_changed_text(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    select(&workspace, 43..47, cx); // "cold"
    run(cx, "ctrl-alt-shift-m");
    // The prompt starts with the text, selected, so typing replaces it.
    cx.simulate_input("numb");
    run(cx, "ctrl-enter");
    let (id, kind, ..) = annotations(&workspace, cx)[0].clone();
    assert_eq!(kind, Kind::Suggestion);

    select(&workspace, 44..44, cx);
    run(cx, "ctrl-alt-a");
    assert_eq!(text(&workspace, cx), "Mara walked to Dockside. Mara's hands were numb.\n");
    assert_eq!(annotations(&workspace, cx)[0].2, Status::Applied);
    run(cx, "ctrl-s");
    assert!(fs::read_to_string(root.join(NOTES)).unwrap().contains(r#""status":"applied""#));
    run(cx, "ctrl-z");
    assert_eq!(text(&workspace, cx), format!("{PROSE}\n"), "one undo restores the text");
    assert_eq!(annotations(&workspace, cx)[0].2, Status::Open, "and the suggestion");
    run(cx, "ctrl-s");
    let saved = fs::read_to_string(root.join(NOTES)).unwrap();
    assert!(!saved.contains("status") && saved.contains(r#""quote":"cold""#), "{saved}");
    run(cx, "ctrl-y");
    assert_eq!(text(&workspace, cx), "Mara walked to Dockside. Mara's hands were numb.\n");
    assert_eq!(annotations(&workspace, cx)[0].2, Status::Applied, "redo applies it again");
    run(cx, "ctrl-z");

    // A suggestion whose text was edited since stays pending.
    workspace.update(cx, |ws, cx| ws.annotated_editor(cx).unwrap().update(cx, |e, cx| e.remove_annotation(&id, cx)));
    select(&workspace, 15..23, cx);
    run(cx, "ctrl-alt-shift-m");
    cx.simulate_input("the docks");
    run(cx, "ctrl-enter");
    select(&workspace, 20..20, cx);
    cx.simulate_input("x"); // "Docksxide"
    cx.run_until_parked();
    select(&workspace, 17..17, cx);
    run(cx, "ctrl-alt-a");
    assert!(text(&workspace, cx).contains("Docksxide"));
    run(cx, "enter");
    assert!(text(&workspace, cx).contains("Docksxide"));
    assert_eq!(annotations(&workspace, cx)[0].2, Status::Open);
}

#[gpui::test]
fn dont_link_here_unlinks_the_name_and_the_mention_after_saving(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let mentions = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.scene_info(&slug("untitled-scene"), cx).unwrap().mentions)
    };
    assert_eq!(mentions(&workspace, cx), vec![(slug("mara-voss"), 2)]);
    select(&workspace, 1..1, cx);
    run(cx, "ctrl-alt-shift-k");
    let linked = workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).mention_at(1));
    assert_eq!(linked, None, "the editor stops linking it at once");
    run(cx, "ctrl-s");
    assert_eq!(mentions(&workspace, cx), vec![(slug("mara-voss"), 1)], "the mention index follows on save");
    assert!(fs::read_to_string(root.join(NOTES)).unwrap().contains(r#""kind":"no-link""#));

    // "Link selection to entity…" picks the entity, then the field (Whole entry default).
    select(&workspace, 15..23, cx); // "Dockside"
    run(cx, "ctrl-alt-k");
    cx.simulate_input("Mara");
    run(cx, "enter");
    run(cx, "enter");
    let linked = workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).mention_at(17));
    assert_eq!(linked, Some(slug("mara-voss")));
    run(cx, "ctrl-s");
    assert_eq!(mentions(&workspace, cx), vec![(slug("mara-voss"), 2)]);
}

#[gpui::test]
fn undo_keeps_duplicate_quotes_separate_and_leaves_the_orphan_unplaced(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    fs::create_dir_all(root.join("annotations")).unwrap();
    let second = PROSE.rfind("Mara").unwrap();
    let data = [("first", "Mara", 0), ("second", "Mara", second), ("lost", "Gone", 0)]
        .map(|(id, quote, hint)| serde_json::json!({
            "id": id, "kind": "comment", "body": id, "anchor": {"quote": quote, "hint": hint}
        }).to_string()).join("\n");
    fs::write(root.join(NOTES), data).unwrap();
    let check = |ws: &Entity<Workspace>, cx: &mut VisualTestContext| {
        let all = annotations(ws, cx);
        for (id, range) in [("first", Some(0..4)), ("second", Some(second..second + 4)), ("lost", None)] {
            assert_eq!(all.iter().find(|a| a.0 == id).unwrap().3, range, "{id}");
        }
    };
    {
        let (ws, cx) = open(cx, &root, UiStateStore::none());
        check(&ws, cx);
        select(&ws, 0..second, cx);
        run(cx, "backspace");
        assert!(text(&ws, cx).starts_with("Mara's"));
        run(cx, "ctrl-z ctrl-s");
        check(&ws, cx);
        ws.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let (ws, cx) = open(cx, &root, UiStateStore::none());
    check(&ws, cx);
}

#[gpui::test]
fn orphans_are_placed_from_the_inspector(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    fs::create_dir_all(root.join("annotations")).unwrap();
    fs::write(
        root.join(NOTES),
        concat!(
            r#"{"id":"a1","kind":"comment","author":"agent:claude","anchor":{"quote":"the harbourmaster","hint":3},"body":"Cut?"}"#,
            "\n",
            r#"{"id":"b2","kind":"comment","anchor":{"quote":"hands","hint":32},"body":"Gloves?"}"#,
            "\n",
        ),
    )
    .unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let list = workspace.read_with(cx, |ws, cx| ws.annotation_list(cx)).unwrap();
    assert_eq!(list.orphaned.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), vec!["a1"]);
    assert_eq!(list.orphaned[0].author, "claude (agent)");
    assert_eq!(list.open.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), vec!["b2"]);

    let inspector = workspace.read_with(cx, |ws, _| ws.inspector.clone());
    let request = |cx: &mut VisualTestContext, request: AnnotationRequest| {
        inspector.update(cx, |_, cx| cx.emit(InspectorEvent::Annotation(request)));
        cx.run_until_parked();
    };
    select(&workspace, 15..23, cx);
    request(cx, AnnotationRequest::Place("a1".into()));
    let a1 = annotations(&workspace, cx).into_iter().find(|a| a.0 == "a1").unwrap();
    assert_eq!(a1.3, Some(15..23));
    let list = workspace.read_with(cx, |ws, cx| ws.annotation_list(cx)).unwrap();
    assert!(list.orphaned.is_empty());
    assert_eq!(list.open.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), vec!["a1", "b2"], "text order");

    // Jumping from the inspector puts the cursor there.
    request(cx, AnnotationRequest::Jump("b2".into()));
    assert_eq!(workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).cursor(cx)), 32);

    // So does the annotation picker.
    select(&workspace, 0..0, cx);
    run(cx, "ctrl-shift-o");
    cx.simulate_input("Cut");
    run(cx, "enter");
    assert_eq!(workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).cursor(cx)), 15);

    // Someone else's comment: deleting it asks first.
    request(cx, AnnotationRequest::Delete("a1".into()));
    assert!(annotations(&workspace, cx).iter().any(|a| a.0 == "a1"), "not without asking");
    run(cx, "enter");
    run(cx, "ctrl-s");
    let saved = fs::read_to_string(root.join(NOTES)).unwrap();
    assert!(!saved.contains("a1") && saved.contains("b2"), "{saved}");
}

fn dialog_open(cx: &mut VisualTestContext) -> bool {
    cx.update(gpui_kit::component::WindowExt::has_active_dialog)
}

#[gpui::test]
fn comments_take_several_lines(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    {
        let (workspace, cx) = open(cx, &root, UiStateStore::none());
        select(&workspace, 15..23, cx); // "Dockside"
        run(cx, "ctrl-alt-m");
        cx.simulate_input("Where is this?");
        // Enter starts a new line; Ctrl+Enter submits.
        run(cx, "enter");
        assert!(dialog_open(cx), "Enter doesn't submit");
        cx.simulate_input("The map says east.");
        run(cx, "enter enter");
        cx.simulate_input("Check chapter 2.");
        run(cx, "ctrl-enter");
        assert!(!dialog_open(cx));
        let body = "Where is this?\nThe map says east.\n\nCheck chapter 2.";
        assert_eq!(annotations(&workspace, cx)[0].4, body);
        // Escape cancels, newlines and all.
        select(&workspace, 0..4, cx);
        run(cx, "ctrl-alt-m");
        cx.simulate_input("Two");
        run(cx, "enter");
        cx.simulate_input("lines");
        run(cx, "escape");
        assert!(!dialog_open(cx));
        assert_eq!(annotations(&workspace, cx).len(), 1);
        run(cx, "ctrl-s");
        let saved = fs::read_to_string(root.join(NOTES)).unwrap();
        assert_eq!(saved.lines().count(), 1, "one record, one line: {saved}");
        assert!(saved.contains(r#"Where is this?\nThe map says east.\n\nCheck chapter 2."#), "{saved}");
        workspace.update(cx, |ws, cx| ws.shutdown(cx));
    }

    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let all = annotations(&workspace, cx);
    assert_eq!(all[0].4, "Where is this?\nThe map says east.\n\nCheck chapter 2.");
    // The inspector sums it up by its first line; the card shows it all.
    let list = workspace.read_with(cx, |ws, cx| ws.annotation_list(cx)).unwrap();
    assert_eq!(list.open[0].summary, "Where is this?");
    let id = all[0].0.clone();
    workspace.update_in(cx, |ws, window, cx| ws.jump_to_annotation(&id, window, cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let card = cx.debug_bounds("annotation-card").expect("the card is drawn");
    assert!(card.size.height > gpui::px(90.), "tall enough for three lines and a gap: {card:?}");
}

#[gpui::test]
fn deleting_a_thread_asks_first(cx: &mut TestAppContext) {
    use crate::editor::annotations::DeleteAnnotation;
    let (_dir, _root, workspace, cx) = setup(cx);
    select(&workspace, 15..23, cx);
    run(cx, "ctrl-alt-m");
    cx.simulate_input("Where is this?");
    run(cx, "ctrl-enter");
    select(&workspace, 17..17, cx);
    run(cx, "ctrl-alt-r");
    cx.simulate_input("The old quarter.");
    run(cx, "ctrl-enter");
    assert_eq!(annotations(&workspace, cx).len(), 2);

    // Cancelled: nothing goes.
    cx.dispatch_action(DeleteAnnotation);
    cx.run_until_parked();
    assert!(dialog_open(cx), "a thread with replies asks");
    run(cx, "escape");
    assert!(!dialog_open(cx));
    assert_eq!(annotations(&workspace, cx).len(), 2);

    // Confirmed: the comment and its reply go.
    cx.dispatch_action(DeleteAnnotation);
    cx.run_until_parked();
    assert!(dialog_open(cx));
    run(cx, "enter");
    assert!(annotations(&workspace, cx).is_empty());

    // The writer's own comment without replies goes at once.
    select(&workspace, 0..4, cx);
    run(cx, "ctrl-alt-m");
    cx.simulate_input("Mine");
    run(cx, "ctrl-enter");
    select(&workspace, 1..1, cx);
    cx.dispatch_action(DeleteAnnotation);
    cx.run_until_parked();
    assert!(!dialog_open(cx));
    assert!(annotations(&workspace, cx).is_empty());
}

#[gpui::test]
fn annotates_a_scene_directly_in_continuous_draft(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    use crate::editor::annotations::{AddComment, MarkAsTodo, ReplyToComment};

    let (_dir, root, workspace, cx) = setup(cx);
    // Add a second scene in the same chapter so Continuous draft mounts two inline editors.
    let chapter = workspace.read_with(cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    let second = workspace.update(cx, |ws, _| {
        let id = ws.project.create_scene(&chapter, "Harbour").unwrap();
        ws.project.save_scene_prose(&id, "The harbour lights blinked in the fog.").unwrap();
        id
    });

    // Open the chapter in Continuous draft and focus the second scene's inline editor.
    workspace.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Section(chapter), true, window, cx));
    cx.run_until_parked();
    assert_eq!(second.as_str(), "harbour");
    let bounds = cx.debug_bounds("reading-scene-harbour").expect("second scene rendered");
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    cx.run_until_parked();

    // Comment on "harbour" at the caret in the second scene.
    select(&workspace, 6..6, cx);
    cx.dispatch_action(AddComment);
    cx.run_until_parked();
    cx.simulate_input("Check the lighting.");
    run(cx, "ctrl-enter");
    assert_eq!(notice(&workspace, cx), None);

    // Reply to the comment and mark another passage as TODO.
    select(&workspace, 6..6, cx);
    cx.dispatch_action(ReplyToComment);
    cx.run_until_parked();
    cx.simulate_input("Confirmed.");
    run(cx, "ctrl-enter");
    assert_eq!(notice(&workspace, cx), None);

    select(&workspace, 12..18, cx);
    cx.dispatch_action(MarkAsTodo);
    cx.run_until_parked();
    cx.simulate_input("Describe the fog");
    run(cx, "enter");
    assert_eq!(notice(&workspace, cx), None);

    let all = annotations(&workspace, cx);
    assert_eq!(all.len(), 3);
    assert_eq!((all[0].1.clone(), all[0].3.clone()), (Kind::Comment, Some(4..11)));
    assert_eq!((all[1].1.clone(), all[1].3.clone()), (Kind::Comment, None));
    assert_eq!((all[2].1.clone(), all[2].3.clone()), (Kind::Todo, Some(12..18)));

    // Inspector lists the active inline scene's annotations live.
    let list = workspace.read_with(cx, |ws, cx| ws.annotation_list(cx)).unwrap();
    assert_eq!(list.open.len(), 2);

    // Saving writes the annotations to the second scene's file, not the first's.
    run(cx, "ctrl-s");
    let saved = fs::read_to_string(root.join(format!("annotations/{second}.jsonl"))).unwrap();
    assert!(saved.contains(r#""quote":"harbour""#), "{saved}");
    assert!(saved.contains("Describe the fog"), "{saved}");
    assert!(!root.join(NOTES).exists(), "first scene was not touched");
}
