//! Review Codex edits on Done (and on binder rename): autosaves during Edit
//! mode, field-level updates, Select all / Select none, stale-scene checks,
//! and one-checkpoint History commits.

use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use longhand_core::{Project, Slug};

use super::{AUTOSAVE_DELAY, head_summary, init, open_with_root};
use crate::binder::BinderRef;
use crate::bottom_panel::Tab;
use crate::sheet::SheetMode;
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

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

fn finish_edit(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    ws.update_in(cx, |ws, window, cx| {
        let crate::workspace::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
        sheet.update(cx, |sheet, cx| sheet.set_mode(SheetMode::View, window, cx));
    });
    cx.run_until_parked();
}

fn rename_and_hit_done(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    run(cx, "ctrl-1 f2 ctrl-a");
    cx.simulate_input("Mara K");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| assert_eq!(ws.cards[&slug("mara-calder")].name, "Mara Calder", "codex entries must not autosave"));
    assert!(cx.debug_bounds("mention-preview").is_none(), "no dialog before Save");
    cx.simulate_input("ader");
    finish_edit(ws, cx);
    assert!(cx.debug_bounds("mention-preview").is_some(), "hitting Save opens the review dialog");
}

#[gpui::test]
fn done_opens_review_and_subset_applies_in_one_checkpoint(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    rename_and_hit_done(&ws, cx);
    // Rows: 0=Diff(Last name), 1=Book(Harbour), 2=Scene(Untitled), 3=Hit0, 4=Hit1, 5=Scene(Dock), 6=Hit2.
    // Uncheck Hit1 (row 4) and apply.
    run(cx, "down down down down space ctrl-enter");
    assert!(cx.debug_bounds("mention-preview").is_none());
    let p = Project::open(&root).unwrap();
    let id = slug("mara-calder");
    let scene = slug("untitled-scene");
    let dock = slug("dock");
    let prose = p.scene(&dock).unwrap().prose();
    assert_eq!(p.scene(&scene).unwrap().prose(), OPEN.replacen("Calder", "Kader", 1));
    assert_eq!(prose, CLOSED.replace("Calder", "Kader"));
    assert_eq!(p.entity(&id).unwrap().prose(), "Mara Calder in the Codex.");
    assert_eq!(p.mentions().entities_in(&scene), [(id.clone(), 2)]);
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
fn select_all_and_none_toggle_every_occurrence(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    rename_and_hit_done(&ws, cx);
    // Toggle all off ("a"), then verify ctrl-enter does nothing while 0 selected.
    run(cx, "a ctrl-enter");
    assert!(cx.debug_bounds("mention-preview").is_some(), "cannot apply when 0 occurrences selected");
    // Toggle all back on ("a") and apply all 3.
    run(cx, "a ctrl-enter");
    assert!(cx.debug_bounds("mention-preview").is_none());
    let p = Project::open(&root).unwrap();
    assert_eq!(p.scene(&slug("untitled-scene")).unwrap().prose(), OPEN.replace("Calder", "Kader"));
    assert_eq!(p.scene(&slug("dock")).unwrap().prose(), CLOSED.replace("Calder", "Kader"));
}

#[gpui::test]
fn stale_scene_blocks_entire_batch_then_review_again(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    rename_and_hit_done(&ws, cx);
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
}

#[gpui::test]
fn find_in_project_opens_search_for_old_spelling(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    rename_and_hit_done(&ws, cx);
    run(cx, "f");
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.bottom_panel.read(cx).tab(), Tab::Search);
        assert_eq!(ws.search.panel.read(cx).query_text(cx), "Mara Calder");
    });
    assert_eq!(Project::open(&root).unwrap().scene(&slug("untitled-scene")).unwrap().prose(), OPEN);
}

#[gpui::test]
fn editing_an_alias_in_place_updates_occurrences_on_done(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    ws.update_in(cx, |ws, window, cx| {
        let crate::workspace::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
        sheet.update(cx, |sheet, cx| sheet.focus_fields(window, cx));
    });
    // Step past First name and Last name to Aliases.
    run(cx, "tab tab ctrl-a");
    cx.simulate_input("Kit");
    finish_edit(&ws, cx);
    assert!(cx.debug_bounds("mention-preview").is_some());
    run(cx, "ctrl-enter");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.scene(&slug("dock")).unwrap().prose(), "“*Mara Calder*!” said Kit.");
    assert_eq!(p.scene(&slug("untitled-scene")).unwrap().prose(), OPEN);
}

#[gpui::test]
fn the_other_panes_changed_match_invalidates_the_review(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    rename_and_hit_done(&ws, cx);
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
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    let id = p.create_entity(&slug("character"), "Mara Calder").unwrap();
    let first = slug("untitled-scene");
    p.save_scene_prose(&first, OPEN).unwrap();
    let chapter = p.structure.sections[0].id.clone();
    let loose = p.create_scene(&chapter, "Loose").unwrap();
    p.save_scene_prose(&loose, OPEN).unwrap();
    p.place_scene(&loose, None).unwrap();
    p.convert_to_series("Harbour").unwrap();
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
    rename_and_hit_done(&ws, cx);
    // Rows: 0=Diff, 1=Book(Harbour), 2=Scene(first), ...
    // Toggle Harbour on then toggle first scene off, leaving only Open Water selected.
    run(cx, "down space down space ctrl-enter");
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.scene(&scene).unwrap().prose(), CLOSED.replace("Calder", "Kader"));
    assert_eq!(p.scene(&first).unwrap().prose(), OPEN);
    assert_eq!(p.scene(&loose).unwrap().prose(), OPEN);
}

#[gpui::test]
fn field_link_to_birthdate_updates_when_born_changes_on_done(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let mut p = Project::create(&root, "Harbour").unwrap();
    let id = p.create_entity(&slug("character"), "Michael Reinford").unwrap();
    let mut meta = p.entity(&id).unwrap().meta().clone();
    meta.set_field("born", Some(serde_json::json!("1990-04-10")));
    p.save_entity(meta, "").unwrap();
    let scene = slug("untitled-scene");
    let prose = "Michael was born on April 10.";
    p.save_scene_prose(&scene, prose).unwrap();
    let mut notes = p.annotations(&scene);
    let at = prose.find("April 10").unwrap();
    let mut link = Annotation::new(Kind::Link, AUTHOR_HUMAN);
    link.target = Some(id.clone());
    link.field = Some("born".into());
    notes.add(link, Some(at..at + "April 10".len()), prose);
    p.set_annotations(&scene, notes).unwrap();

    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    ws.update_in(cx, |ws, window, cx| {
        ws.open_entity(id.clone(), true, window, cx);
        let crate::workspace::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
        sheet.update(cx, |sheet, cx| sheet.set_mode(SheetMode::Edit, window, cx));
    });
    cx.run_until_parked();
    // Modify `born` on disk/project and hit Done via sheet edit.
    ws.update_in(cx, |ws, window, cx| {
        let mut meta = ws.project.entity(&id).unwrap().meta().clone();
        meta.set_field("born", Some(serde_json::json!("1990-06-03")));
        ws.project.save_entity(meta, "").unwrap();
        ws.codex_changed(cx);
        let crate::workspace::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
        sheet.update(cx, |sheet, cx| {
            // Keep sheet's meta in sync before hitting Done so save_now writes the new born date.
            sheet.set_field_for_test("born", Some(serde_json::json!("1990-06-03")), cx);
            sheet.set_mode(SheetMode::View, window, cx);
        });
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("mention-preview").is_some(), "changing born opens review for linked date");
    run(cx, "ctrl-enter");
    assert_eq!(Project::open(&root).unwrap().scene(&scene).unwrap().prose(), "Michael was born on June 3.");
}

#[gpui::test]
fn dismissing_rename_dialog_returns_to_editing_without_saving(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    run(cx, "ctrl-1 f2 ctrl-a");
    cx.simulate_input("Mara Kader");
    cx.run_until_parked();
    // Click Save (ctrl-s) -> rename dialog opens before saving to disk.
    run(cx, "ctrl-s");
    assert!(cx.debug_bounds("mention-preview").is_some(), "Save opens the review dialog");
    assert_eq!(
        Project::open(&root).unwrap().entity(&slug("mara-calder")).unwrap().meta().name,
        "Mara Calder",
        "must not write to disk before review resolves"
    );
    ws.read_with(cx, |ws, cx| {
        let crate::workspace::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
        assert_eq!(sheet.read(cx).mode(), SheetMode::Edit, "stays in Edit mode while review is open");
    });

    // Dismiss the dialog (Escape / close button `x`).
    run(cx, "escape");
    assert!(cx.debug_bounds("mention-preview").is_none(), "dialog closed");
    assert_eq!(
        Project::open(&root).unwrap().entity(&slug("mara-calder")).unwrap().meta().name,
        "Mara Calder",
        "dismissing must not save the codex entry"
    );
    ws.read_with(cx, |ws, cx| {
        let crate::workspace::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
        assert_eq!(sheet.read(cx).mode(), SheetMode::Edit, "returns to Edit mode");
        assert!(!ws.pane.is_saved(), "remains marked unsaved");
    });

    // Hitting Save again still opens the review dialog with the original baseline.
    run(cx, "ctrl-s");
    assert!(cx.debug_bounds("mention-preview").is_some(), "baseline preserved after dismissing");
}

#[gpui::test]
fn leaving_unsaved_codex_entry_prompts_save_or_discard(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    run(cx, "ctrl-1 f2 ctrl-a");
    cx.simulate_input("Mara Kader");
    cx.run_until_parked();

    // Cancel keeps editing with unsaved edits intact.
    ws.read_with(cx, |ws, _| assert!(!ws.pane.is_saved()));
    ws.update_in(cx, |ws, window, cx| {
        assert!(!ws.save_to_leave(cx), "unsaved codex entry must block silent exit");
        ws.ask_to_leave(|_, _| {}, window, cx);
    });
    cx.run_until_parked();
    let cancel = cx.debug_bounds("leave-cancel").expect("Cancel button");
    cx.simulate_click(cancel.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        Project::open(&root).unwrap().entity(&slug("mara-calder")).unwrap().meta().name,
        "Mara Calder",
        "Cancel must not save"
    );

    // Discard drops unsaved edits.
    ws.update_in(cx, |ws, window, cx| {
        ws.ask_to_leave(|_, _| {}, window, cx);
    });
    cx.run_until_parked();
    let discard = cx.debug_bounds("leave-discard").expect("Discard button");
    cx.simulate_click(discard.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        Project::open(&root).unwrap().entity(&slug("mara-calder")).unwrap().meta().name,
        "Mara Calder",
        "Discard must not save"
    );
    ws.read_with(cx, |ws, _| assert!(ws.pane.is_saved(), "Discard clears unsaved state"));

    // Save triggers the actual Codex save control: since "Mara Calder" is
    // linked in the manuscript, the rename review dialog opens first.
    let left_flag = std::rc::Rc::new(std::cell::Cell::new(false));
    let left_for_cb = left_flag.clone();
    run(cx, "ctrl-1 f2 ctrl-a");
    cx.simulate_input("Mara Hale");
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| {
        ws.ask_to_leave(move |_, _| left_for_cb.set(true), window, cx);
    });
    cx.run_until_parked();
    let save = cx.debug_bounds("leave-save").expect("Save button");
    cx.simulate_click(save.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("mention-preview").is_some(), "Save on exit opens rename review dialog");
    assert!(!left_flag.get(), "must not exit while rename review is open");
    assert_eq!(
        Project::open(&root).unwrap().entity(&slug("mara-calder")).unwrap().meta().name,
        "Mara Calder",
        "must not write to disk before rename review resolves"
    );

    // Dismissing the rename review dialog cancels exit and keeps edits unsaved.
    run(cx, "escape");
    assert!(cx.debug_bounds("mention-preview").is_none());
    assert!(!left_flag.get(), "dismissing rename review cancels exit");
    assert_eq!(
        Project::open(&root).unwrap().entity(&slug("mara-calder")).unwrap().meta().name,
        "Mara Calder"
    );

    // Trying to leave again and confirming the rename review saves and continues exit.
    let left_for_cb = left_flag.clone();
    ws.update_in(cx, |ws, window, cx| {
        ws.ask_to_leave(move |_, _| left_for_cb.set(true), window, cx);
    });
    cx.run_until_parked();
    let save = cx.debug_bounds("leave-save").expect("Save button");
    cx.simulate_click(save.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("mention-preview").is_some());
    run(cx, "ctrl-enter");
    assert!(left_flag.get(), "confirming rename review completes exit");
    assert_eq!(
        Project::open(&root).unwrap().entity(&slug("mara-calder")).unwrap().meta().name,
        "Mara Hale",
        "Save writes edits to disk"
    );
    ws.read_with(cx, |ws, _| assert!(ws.pane.is_saved()));
}

#[gpui::test]
fn saving_from_leave_prompt_returns_entry_to_view_mode(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    // Enter Edit mode and make a prose edit (no rename dialog needed).
    cx.simulate_keystrokes("ctrl-alt-p");
    cx.run_until_parked();
    cx.simulate_input("Extra note. ");
    cx.run_until_parked();
    let edited = ws.read_with(cx, |ws, cx| {
        let crate::workspace::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
        assert_eq!(sheet.read(cx).mode(), SheetMode::Edit);
        sheet.clone()
    });

    // Navigate to another file not open in the other pane; prompt appears; click Save.
    let mara = BinderRef::Entity(slug("mara-calder"));
    let scene = BinderRef::Scene(slug("dock"));
    ws.update_in(cx, |ws, window, cx| ws.open_item(scene.clone(), true, window, cx));
    cx.run_until_parked();
    let save = cx.debug_bounds("leave-save").expect("Save button");
    cx.simulate_click(save.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.pane.target(), Some(&scene));
        assert_eq!(edited.read(cx).mode(), SheetMode::View);
        assert!(ws.project.entity(&slug("mara-calder")).unwrap().prose().contains("Extra note."));
    });

    // Returning to the saved entry must show View (read) mode.
    ws.update_in(cx, |ws, window, cx| ws.open_item(mara, true, window, cx));
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        let crate::workspace::Doc::Entity(sheet) = &ws.pane.open.as_ref().unwrap().doc else { panic!() };
        assert_eq!(sheet.read(cx).mode(), SheetMode::View, "saved entry must reopen in View mode");
    });
}
