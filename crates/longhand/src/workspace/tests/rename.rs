//! Review a sheet rename through autosave, cancellation, selection and
//! History. Exercise both live editors and scenes changed outside the app.

use std::fs;
use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use longhand_core::{Project, Slug};

use super::{AUTOSAVE_DELAY, head_summary, init, open_with_root};
use crate::binder::BinderRef;
use crate::bottom_panel::Tab;
use crate::ui_state::UiStateStore;
use crate::workspace::{ReviewMentions, Workspace};

const OPEN: &str = "Mara Calder’s hat. Mara Calder came in.";
const CLOSED: &str = "“*Mara Calder*!” said Cal.";

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let mut p = Project::create(&root, "Harbour").unwrap();
    let id = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    let mut meta = p.entity(&id).unwrap().meta().clone();
    meta.aliases = vec!["Cal".into()];
    p.save_entity(meta, "Mara Calder in the Codex.").unwrap();
    p.save_scene_prose(&slug("untitled-scene"), OPEN).unwrap();
    let chapter = p.structure.sections[0].id.clone();
    let closed = p.create_scene(&chapter, "Dock").unwrap();
    p.save_scene_prose(&closed, CLOSED).unwrap();
    let mut notes = p.annotations(&closed);
    let at = CLOSED.find("said").unwrap();
    notes.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(at..at + 4), CLOSED);
    notes.add(Annotation::version("First", CLOSED.into()), Some(0..0), CLOSED);
    p.set_annotations(&closed, notes).unwrap();
    let pass = p.add_revision_pass("Names").unwrap();
    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    ws.update_in(cx, |ws, window, cx| {
        ws.set_active_pass(Some(pass.to_string()), cx);
        ws.open_to_side(BinderRef::Entity(id), window, cx);
    });
    cx.run_until_parked();
    (dir, root, ws, cx)
}

fn rename(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    run(cx, "ctrl-1 f2 ctrl-a");
    cx.simulate_input("Mara K");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| assert_eq!(ws.cards[&slug("mara-calder")].name, "Mara K"));
    assert!(cx.debug_bounds("rename-offer").is_none());
    cx.simulate_input("ader");
    run(cx, "enter");
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.cards[&slug("mara-calder")].name, "Mara Kader");
        assert_eq!(ws.renames.len(), 1);
    });
    assert!(cx.debug_bounds("rename-offer").is_some());
}

fn review(cx: &mut VisualTestContext) {
    cx.dispatch_action(ReviewMentions);
    cx.run_until_parked();
    assert!(cx.debug_bounds("mention-preview").is_some());
}

#[gpui::test]
fn original_links_survive_autosaves_and_cancel_then_subset_is_one_checkpoint(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    rename(&ws, cx);
    review(cx);
    run(cx, "escape");
    let p = Project::open(&root).unwrap();
    let id = slug("mara-calder");
    let scene = slug("untitled-scene");
    assert_eq!(p.entity(&id).unwrap().meta().name, "Mara Kader");
    assert_eq!(p.scene(&scene).unwrap().prose(), OPEN);
    review(cx);
    // Full name, alias, book, first scene, two hits. Leave the second one.
    run(cx, "down down down down down space ctrl-enter");
    assert!(cx.debug_bounds("mention-preview").is_none());
    assert!(cx.debug_bounds("rename-offer").is_none());
    let p = Project::open(&root).unwrap();
    let dock = slug("dock");
    let prose = p.scene(&dock).unwrap().prose();
    assert_eq!(p.scene(&scene).unwrap().prose(), OPEN.replacen("Calder", "Kader", 1));
    assert_eq!(prose, CLOSED.replace("Calder", "Kader"));
    assert_eq!(p.entity(&id).unwrap().prose(), "Mara Calder in the Codex.");
    assert_eq!(p.mentions().entities_in(&scene), [(id.clone(), 1)]);
    assert_eq!(p.mentions().entities_in(&dock), [(id, 2)]);
    let notes = p.annotations(&dock);
    let (_, place) = notes.iter().find(|(a, _)| a.kind == Kind::Comment).unwrap();
    assert_eq!(&prose[place.unwrap().clone()], "said");
    assert_eq!(notes.iter().find_map(|(a, _)| a.cut_text()), Some(CLOSED));
    assert_eq!(notes.count_pass("names"), 1);
    assert_eq!(p.annotations(&scene).count_pass("names"), 1);
    assert_eq!(head_summary(&root), "Update mentions of “Mara Kader”: 2 in 2 scenes");
    ws.update_in(cx, |ws, window, cx| ws.open_scene(scene.clone(), true, window, cx));
    run(cx, "ctrl-z ctrl-s");
    assert_eq!(Project::open(&root).unwrap().scene(&scene).unwrap().prose(), OPEN);
}

#[gpui::test]
fn stale_scene_blocks_entire_batch_then_review_again(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    rename(&ws, cx);
    review(cx);
    let mut outside = Project::open(&root).unwrap();
    let dock = slug("dock");
    outside.save_scene_prose(&dock, "A different passage.").unwrap();
    run(cx, "ctrl-enter");
    assert!(cx.debug_bounds("mentions-stale").is_some());
    let scene = slug("untitled-scene");
    assert_eq!(Project::open(&root).unwrap().scene(&scene).unwrap().prose(), OPEN);
    run(cx, "r");
    assert!(cx.debug_bounds("mention-preview").is_some());
    run(cx, "ctrl-enter");
    let saved = Project::open(&root).unwrap();
    assert_eq!(saved.scene(&scene).unwrap().prose(), OPEN.replace("Calder", "Kader"));
    assert_eq!(saved.scene(&dock).unwrap().prose(), "A different passage.");
    ws.read_with(cx, |ws, _| assert!(ws.renames.is_empty()));
}

#[gpui::test]
fn outside_rename_offers_review_and_find_without_editing_prose(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    let mut outside = Project::open(&root).unwrap();
    let path = outside.entity_path(&slug("mara-calder")).unwrap();
    let original = fs::read_to_string(&path).unwrap();
    fs::write(path, original.replace("Mara Calder", "Maria Winter")).unwrap();
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("rename-offer").is_some());
    review(cx);
    run(cx, "f");
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.bottom_panel.read(cx).tab(), Tab::Search);
        assert_eq!(ws.search.panel.read(cx).query_text(cx), "Mara Calder");
    });
    outside.reload_scene(&slug("untitled-scene")).unwrap();
    assert_eq!(outside.scene(&slug("untitled-scene")).unwrap().prose(), OPEN);
}

#[gpui::test]
fn alias_only_needs_an_explicit_mapping(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    ws.update_in(cx, |ws, window, cx| {
        let crate::workspace::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
        sheet.update(cx, |sheet, cx| sheet.focus_fields(window, cx));
    });
    run(cx, "ctrl-a");
    cx.simulate_input("Kit");
    run(cx, "tab");
    review(cx);
    run(cx, "ctrl-enter");
    assert!(cx.debug_bounds("mention-preview").is_some(), "an alias has no automatic replacement");
    run(cx, "down space");
    cx.simulate_input("Kit");
    run(cx, "enter");
    run(cx, "ctrl-enter");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.scene(&slug("dock")).unwrap().prose(), "“*Mara Calder*!” said Kit.");
    assert_eq!(p.scene(&slug("untitled-scene")).unwrap().prose(), OPEN);
}

#[gpui::test]
fn the_other_panes_changed_match_invalidates_the_review(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    rename(&ws, cx);
    review(cx);
    ws.update_in(cx, |ws, window, cx| {
        let open = ws.beside.as_ref().unwrap().open.as_ref().unwrap();
        open.prose(cx).unwrap().update(cx, |editor, cx| {
            assert!(editor.replace_matches(&[(0..11, "Mara Calder".into(), "She".into())], window, cx));
        });
    });
    cx.run_until_parked();
    run(cx, "ctrl-enter");
    assert!(cx.debug_bounds("mentions-stale").is_some());
    let p = Project::open(&root).unwrap();
    assert_eq!(p.scene(&slug("dock")).unwrap().prose(), CLOSED);
    assert_eq!(p.scene(&slug("untitled-scene")).unwrap().prose(), OPEN.replacen("Mara Calder", "She", 1));
}

#[gpui::test]
fn active_sequel_is_selected_and_unplaced_scenes_are_separate(cx: &mut TestAppContext) {
    use longhand_core::structure::schema::LevelChange;

    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    let id = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    let first = slug("untitled-scene");
    p.save_scene_prose(&first, OPEN).unwrap();
    let chapter = p.structure.sections[0].id.clone();
    let loose = p.create_scene(&chapter, "Loose").unwrap();
    p.save_scene_prose(&loose, OPEN).unwrap();
    p.structure.sections[0].scenes.retain(|s| s != &loose);
    p.save_structure().unwrap();
    p.change_levels(&LevelChange::Series { title: "Harbour".into() }).unwrap();
    let second = p.create_section(&slug("manuscript"), "Open Water", None).unwrap();
    let chapter = p.create_section(&slug("chapter"), "Chapter 1", Some(&second)).unwrap();
    let scene = p.create_scene(&chapter, "Departure").unwrap();
    p.save_scene_prose(&scene, CLOSED).unwrap();
    let (ws, cx) = open_with_root(cx, dir.path(), UiStateStore::none());
    ws.update_in(cx, |ws, window, cx| {
        ws.open_scene(scene.clone(), true, window, cx);
        ws.open_entity(id, true, window, cx);
    });
    cx.run_until_parked();
    rename(&ws, cx);
    review(cx);
    // Add the whole first book then clear its first scene.
    run(cx, "down space down space ctrl-enter");
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.scene(&scene).unwrap().prose(), CLOSED.replace("Calder", "Kader"));
    assert_eq!(p.scene(&first).unwrap().prose(), OPEN);
    assert_eq!(p.scene(&loose).unwrap().prose(), OPEN);
}
