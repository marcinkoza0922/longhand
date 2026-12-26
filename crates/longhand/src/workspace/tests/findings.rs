//! Findings end to end: noted from the selection, followed and saved with
//! the scene's prose, dismissed, resolved and deleted, gone to from the
//! view and from one another, placed again, and changed from outside.

use std::fs;
use std::ops::Range;
use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_kit::component::WindowExt as _;
use longhand_core::issue::{IssueKind, IssueStatus};
use longhand_core::{Project, Slug};

use super::{init, open_with_root};
use crate::binder::{BinderRef, StoryView};
use crate::inspector::{FindingAction, InspectorEvent, PassagePlace, Subject};
use crate::ui_state::UiStateStore;
use crate::workspace::{
    AUTOSAVE_DELAY, AddToFinding, DeleteFinding, DismissFinding, Doc, NewFinding, ReopenFinding, ResolveFinding,
    Workspace, findings,
};

const FIRST: &str = "The tide was out. She left.";
const SECOND: &str = "The tide was in. He stayed.";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// Two scenes, and an open contradiction with a passage in each.
fn project(dir: &tempfile::TempDir) -> (PathBuf, Slug) {
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let dock = project.create_scene(&chapter, "Dock").unwrap();
    let first = slug("untitled-scene");
    project.save_scene_prose(&first, FIRST).unwrap();
    project.save_scene_prose(&dock, SECOND).unwrap();
    let passages = [(first, 0..16, "Low water".to_owned()), (dock, 0..15, String::new())];
    let id = project
        .create_finding(IssueKind::Contradiction, "The tide is in and out", "agent:claude", &passages, vec![])
        .unwrap();
    (project.root().to_path_buf(), id)
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Slug, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let (root, id) = project(&dir);
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    (dir, root, id, workspace, cx)
}

fn open(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    cx.run_until_parked();
}

fn select(workspace: &Entity<Workspace>, range: Range<usize>, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        editor.update(cx, |editor, cx| editor.state().update(cx, |s, cx| s.set_selected_range(range, cx)));
    });
    cx.run_until_parked();
}

fn save(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
}

fn act(cx: &mut VisualTestContext, action: impl gpui::Action) {
    cx.dispatch_action(action);
    cx.run_until_parked();
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn status(workspace: &Entity<Workspace>, id: &Slug, cx: &mut VisualTestContext) -> (IssueStatus, Option<String>) {
    workspace.read_with(cx, |ws, _| {
        let finding = ws.project.finding(id).unwrap().finding();
        (finding.status, finding.reason.clone())
    })
}

/// The open scene and the selection in it.
fn place(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<(String, Range<usize>)> {
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx)?;
        Some((ws.open_scene_id()?.to_string(), editor.read(cx).selection(cx)))
    })
}

fn notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string()).unwrap_or_default())
}

/// Every finding's passages in the open editor.
fn in_editor(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<(String, Option<Range<usize>>)> {
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        editor.read(cx).finding_passages().iter().map(|p| (p.finding.to_string(), p.range.clone())).collect()
    })
}

fn subject(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Subject {
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_inspector(window, cx);
        ws.inspector.read(cx).subject().clone()
    })
}

fn ask(workspace: &Entity<Workspace>, action: FindingAction, cx: &mut VisualTestContext) {
    let inspector = workspace.read_with(cx, |ws, _| ws.inspector.clone());
    inspector.update(cx, |_, cx| cx.emit(InspectorEvent::Finding(action)));
    cx.run_until_parked();
}

#[gpui::test]
fn noting_a_finding_asks_for_its_kind_and_summary(cx: &mut TestAppContext) {
    let (_dir, root, _, workspace, cx) = setup(cx);
    // Typed and not saved yet: the passage is where the writer sees it.
    cx.simulate_input("Night. ");
    select(&workspace, 25..33, cx); // "She left"
    act(cx, NewFinding);
    cx.simulate_input("loose");
    run(cx, "enter");
    cx.simulate_input("Where does she go?");
    run(cx, "ctrl-enter");
    assert_eq!(notice(&workspace, cx), "");
    let text = fs::read_to_string(root.join("issues/where-does-she-go.toml")).unwrap();
    for part in ["kind = \"loose-end\"", "Where does she go?", "She left", "human"] {
        assert!(text.contains(part), "{part} in {text}");
    }
    let placed = in_editor(&workspace, cx);
    assert!(placed.contains(&("where-does-she-go".into(), Some(25..33))), "marked at once: {placed:?}");

    // The same text can be added to another finding.
    act(cx, AddToFinding);
    cx.simulate_input("tide");
    run(cx, "enter");
    workspace.read_with(cx, |ws, _| {
        let tide = ws.project.findings().into_iter().find(|f| f.finding().summary.contains("tide")).unwrap();
        assert_eq!(tide.finding().passages.len(), 3);
    });
}

#[gpui::test]
fn passages_are_saved_with_the_prose(cx: &mut TestAppContext) {
    let (_dir, root, id, workspace, cx) = setup(cx);
    select(&workspace, 0..0, cx);
    cx.simulate_input("At noon the sea was low. ");
    save(cx);
    assert_eq!(in_editor(&workspace, cx), [(id.to_string(), Some(25..41))]);
    // Edited inside, so nothing in the file but the saved anchor says where
    // it is now.
    select(&workspace, 34..37, cx);
    cx.simulate_input("had gone right");
    save(cx);
    let project = Project::open(&root).unwrap();
    let placed = project.finding(&id).unwrap();
    let range = placed.range(0).cloned().unwrap();
    assert_eq!(&project.scene(&slug("untitled-scene")).unwrap().prose()[range], "The tide had gone right out");
    assert!(placed.passage_changed(0) && placed.finding().status.is_open(), "changed, and still open");
}

#[gpui::test]
fn the_writer_decides_from_the_text_and_the_view(cx: &mut TestAppContext) {
    let (_dir, _root, id, workspace, cx) = setup(cx);
    // Nothing under the cursor.
    select(&workspace, 20..20, cx);
    act(cx, ResolveFinding);
    assert!(notice(&workspace, cx).starts_with("Select a finding to resolve"), "{}", notice(&workspace, cx));
    assert_eq!(status(&workspace, &id, cx).0, IssueStatus::Open);

    select(&workspace, 5..5, cx);
    act(cx, DismissFinding);
    cx.simulate_input("Two harbours");
    run(cx, "enter");
    assert_eq!(status(&workspace, &id, cx), (IssueStatus::Dismissed, Some("Two harbours".into())));

    // Closed, so not in the text any more: from the view.
    open(&workspace, BinderRef::Finding(id.clone()), cx);
    act(cx, ReopenFinding);
    assert_eq!(status(&workspace, &id, cx), (IssueStatus::Open, None));
    act(cx, ResolveFinding);
    assert_eq!(status(&workspace, &id, cx).0, IssueStatus::Resolved);
}

#[gpui::test]
fn deleting_one_asks_first(cx: &mut TestAppContext) {
    let (_dir, root, id, workspace, cx) = setup(cx);
    let file = root.join(format!("issues/{id}.toml"));
    open(&workspace, BinderRef::Finding(id.clone()), cx);
    for (answer, left) in [("escape", true), ("enter", false)] {
        act(cx, DeleteFinding);
        assert!(cx.update(|window, cx| window.has_active_dialog(cx)), "it asks");
        run(cx, answer);
        assert_eq!(file.exists(), left);
    }
    assert!(workspace.read_with(cx, |ws, _| ws.project.finding(&id).is_none()));
}

#[gpui::test]
fn passages_open_in_their_scenes(cx: &mut TestAppContext) {
    let (_dir, _root, id, workspace, cx) = setup(cx);
    open(&workspace, BinderRef::View(StoryView::Issues), cx);
    run(cx, "enter");
    assert_eq!(place(&workspace, cx), Some(("untitled-scene".into(), 0..16)), "the first passage, selected");
    let focused = workspace.update_in(cx, |ws, window, cx| {
        ws.annotated_editor(cx).unwrap().read(cx).is_focused(window, cx)
    });
    assert!(focused, "with the keyboard in the editor");

    // Through the passages across scenes, and round.
    act(cx, findings::NextFindingPassage);
    assert_eq!(place(&workspace, cx), Some(("dock".into(), 0..15)));
    act(cx, findings::NextFindingPassage);
    assert_eq!(place(&workspace, cx), Some(("untitled-scene".into(), 0..16)));
    act(cx, findings::PreviousFindingPassage);
    assert_eq!(place(&workspace, cx), Some(("dock".into(), 0..15)));
    select(&workspace, 20..20, cx);
    act(cx, findings::PreviousFindingPassage);
    assert_eq!(place(&workspace, cx), Some(("dock".into(), 0..15)), "the one before the cursor");

    ask(&workspace, FindingAction::OpenPassage(id, 0), cx);
    assert_eq!(place(&workspace, cx), Some(("untitled-scene".into(), 0..16)));
}

#[gpui::test]
fn a_passage_that_lost_its_text_is_placed_again(cx: &mut TestAppContext) {
    let (_dir, _root, id, workspace, cx) = setup(cx);
    select(&workspace, 0..18, cx);
    run(cx, "backspace");
    save(cx);
    let Subject::Scene(info) = subject(&workspace, cx) else { panic!("a scene is open") };
    assert_eq!(info.findings.len(), 1);
    assert_eq!((info.findings[0].row.place, info.findings[0].row.changed), (PassagePlace::Orphaned, true));

    ask(&workspace, FindingAction::OpenPassage(id.clone(), 0), cx);
    assert!(notice(&workspace, cx).contains("text is gone"), "{}", notice(&workspace, cx));
    select(&workspace, 0..8, cx); // "She left"
    ask(&workspace, FindingAction::Place(id.clone(), 0), cx);
    assert_eq!(in_editor(&workspace, cx), [(id.to_string(), Some(0..8))]);
    let Subject::Scene(info) = subject(&workspace, cx) else { panic!("a scene is open") };
    assert_eq!((info.findings[0].row.place, info.findings[0].row.changed), (PassagePlace::Placed, true));
}

#[gpui::test]
fn issues_shows_the_selected_issue_without_inspector_duplication(cx: &mut TestAppContext) {
    let (_dir, _root, id, workspace, cx) = setup(cx);
    open(&workspace, BinderRef::View(StoryView::Issues), cx);
    assert!(matches!(subject(&workspace,cx),Subject::None));
    workspace.read_with(cx,|ws,cx|{
        let page=ws.issues().unwrap();
        let row=page.read(cx).row().unwrap();
        assert_eq!(row.summary.key,longhand_core::review::ReviewKey::Issue(id));
        assert_eq!(row.author,"claude (agent)");
        assert_eq!(row.labels,["Untitled scene","Dock"]);
        assert_eq!(row.summary.locations[0].excerpt,"The tide was out");
        assert_eq!(row.summary.locations[1].excerpt,"The tide was in");
        assert!(row.evidence.iter().any(|e|e=="Low water"));
    });
}

#[gpui::test]
fn changes_from_outside_keep_the_editors_places(cx: &mut TestAppContext) {
    let (_dir, root, id, workspace, cx) = setup(cx);
    // Unsaved edits before the passage, and an agent adds a finding.
    select(&workspace, 0..0, cx);
    cx.simulate_input("Dusk. ");
    let mut other = Project::open(&root).unwrap();
    let passage = (slug("untitled-scene"), 18..26, String::new()); // "She left"
    let new = other.create_finding(IssueKind::LooseEnd, "Why leave", "agent:x", &[passage], vec![]).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    let mut placed = in_editor(&workspace, cx);
    placed.sort_by_key(|(_, range)| range.as_ref().map(|r| r.start));
    assert_eq!(placed, [(id.to_string(), Some(6..22)), (new.to_string(), Some(24..32))]);
    save(cx);
    let project = Project::open(&root).unwrap();
    assert_eq!(project.finding(&new).unwrap().range(0), Some(&(24..32)));

    // Deleted there: gone from the text too.
    fs::remove_file(root.join(format!("issues/{id}.toml"))).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(in_editor(&workspace, cx).len(), 1);
}

#[gpui::test]
fn hiding_findings_is_remembered(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let (root, _) = project(&dir);
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let (workspace, cx) = open_with_root(cx, &root, store.clone());
    let marks = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).marks().len())
    };
    act(cx, crate::workspace::marks::ToggleCleanPage);
    assert_eq!(marks(&workspace, cx), 1);
    act(cx, findings::ToggleFindingMarks);
    assert_eq!(marks(&workspace, cx), 0);
    assert!(store.load().marks.hide_findings);
    act(cx, findings::ToggleFindingMarks);
    assert_eq!(marks(&workspace, cx), 1);
}

#[gpui::test]
fn the_view_follows_decisions_and_the_binder_the_view(cx: &mut TestAppContext) {
    let (_dir, _root, id, workspace, cx) = setup(cx);
    let second = workspace.update(cx, |ws, cx| {
        let passage = (slug("dock"), 17..26, String::new());
        let id = ws.project.create_finding(IssueKind::Other, "He stays", "human", &[passage], vec![]).unwrap();
        ws.story_changed(cx);
        id
    });
    open(&workspace, BinderRef::Finding(id.clone()), cx);
    let shown = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| {
            let Some(Doc::Issues(view)) = ws.pane.open.as_ref().map(|open| &open.doc) else { panic!("the findings are open") };
            let in_binder = ws.binder.read(cx).selected_item().and_then(|item| BinderRef::parse(&item.id));
            (view.read(cx).selected(), in_binder)
        })
    };
    let finding = |id: &Slug| Some(BinderRef::Finding(id.clone()));
    assert_eq!(shown(&workspace, cx), (finding(&id), None), "Findings lives outside the binder tree");
    act(cx, ResolveFinding);
    assert_eq!(shown(&workspace, cx), (finding(&second), None), "on to the next finding");
}
