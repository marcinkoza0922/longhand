//! Search stays attached to the current scene and replaces only confirmed edits.
//! See docs/spec/editor.md#edit-024.

use super::*;
use crate::binder::BinderRef;
use crate::editor::ProseEditor;

fn open_item(ws: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    ws.update_in(cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    cx.run_until_parked();
}

fn draft(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    let section = ws.read_with(cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    open_item(ws, BinderRef::Section(section), cx);
}

fn child(ws: &Entity<Workspace>, id: &str, cx: &mut VisualTestContext) -> Entity<ProseEditor> {
    ws.read_with(cx, |ws, cx| ws.pane.open.as_ref().unwrap().editor_for_document(&slug(id), cx).unwrap())
}

fn search(ws: &Entity<Workspace>, query: &str, with: &str, cx: &mut VisualTestContext) {
    run(cx, "ctrl-f");
    let panel = panel(ws, cx);
    cx.update(|window, cx| {
        panel.update(cx, |p, cx| {
            p.set_show_replace(true, cx);
            p.set_query(query, window, cx);
            p.set_replacement(with, window, cx);
        })
    });
    settle(cx);
}

#[gpui::test]
fn file_search_follows_navigation_and_rejects_an_old_confirmation(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    // Same count and offsets. Comparing the numbers alone would change Dockside.
    cx.simulate_input(DOCKSIDE);
    search(&ws, "calder", "Kader", cx);
    let before = ws.read_with(cx, |ws, cx| ws.replacement_plan(cx).unwrap());
    assert!(before.prompt().1.contains("Untitled scene"));
    open_item(&ws, BinderRef::Document(slug("dockside")), cx);
    settle(cx);
    assert_eq!(panel(&ws, cx).read_with(cx, |p, _| p.results().docs[0].title.clone()), "Dockside");
    ws.update_in(cx, |ws, window, cx| {
        assert!(ws.replacement_plan(cx).unwrap().prompt().1.contains("Dockside"));
        ws.replace_confirmed(&before, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(open_document(&ws, cx).1, DOCKSIDE);
    assert_eq!(Project::open(root).unwrap().document(&slug("dockside")).unwrap().prose(), DOCKSIDE);
}

#[gpui::test]
fn scope_and_query_changes_count_before_the_search_delay(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    cx.simulate_input("Calder waited.");
    search(&ws, "calder", "Kader", cx);
    assert_eq!(summary(&ws, cx), "1 match in 1 scene");
    ws.update_in(cx, |ws, window, cx| {
        ws.search.panel.update(cx, |p, cx| p.set_entire_project(true, window, cx));
        let plan = ws.replacement_plan(cx).unwrap();
        assert_eq!(plan.prompt().0, "Replace 3 matches in 2 scenes?");
        ws.search.panel.update(cx, |p, cx| p.set_query("waited", window, cx));
        assert_eq!(ws.replacement_plan(cx).unwrap().prompt().0, "Replace 1 match in 1 scene?");
        ws.replace_confirmed(&plan, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(open_document(&ws, cx).1, "Calder waited.");
}

#[gpui::test]
fn title_changes_use_history_and_undo_reverts_only_prose(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    cx.simulate_input("One untitled page.");
    search(&ws, "untitled", "published", cx);
    ws.update_in(cx, |ws, window, cx| {
        let plan = ws.replacement_plan(cx).unwrap();
        let (_, detail) = plan.prompt();
        assert!(detail.contains("History to restore") && detail.contains("prose"), "{detail}");
        ws.replace_confirmed(&plan, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(open_document(&ws, cx).1, "One published page.");
    assert_eq!(head_summary(&root), "Replace “untitled” with “published”: 2 in 1 scene");
    run(cx, "escape ctrl-z");
    assert_eq!(open_document(&ws, cx).1, "One untitled page.");
    assert_eq!(Project::open(root).unwrap().document(&slug("untitled-scene")).unwrap().meta().title, "Published scene");
}

#[gpui::test]
fn draft_find_and_replace_include_live_children_and_survive_the_next_save(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    draft(&ws, cx);
    let first = child(&ws, "untitled-scene", cx);
    let second = child(&ws, "dockside", cx);
    first.update_in(cx, |e, window, cx| e.focus_at(0, window, cx));
    cx.run_until_parked();
    cx.simulate_input("Calder sails.");
    search(&ws, "calder", "Kaderly", cx);
    assert_eq!(summary(&ws, cx), "1 match in 1 scene");
    ws.update_in(cx, |ws, window, cx| {
        ws.search.panel.update(cx, |p, cx| p.set_entire_project(true, window, cx));
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(head_summary(&root), "Replace “calder” with “Kaderly”: 3 in 2 scenes");
    assert_eq!(first.read_with(cx, |ed, cx| ed.text(cx)), "Kaderly sails.");
    assert!(second.read_with(cx, |ed, cx| ed.text(cx)).starts_with("Kaderly came in. KADERLY!"));
    let saved = Project::open(&root).unwrap();
    let prose = saved.document(&slug("dockside")).unwrap().prose();
    assert!(prose.starts_with("Kaderly came in. KADERLY!"));
    let notes = saved.annotations(&slug("dockside"));
    let range = notes.iter().next().unwrap().1.unwrap().clone();
    assert_eq!(&prose[range], "the harbourmaster");
    first.update_in(cx, |e, window, cx| e.focus_at(0, window, cx));
    cx.run_until_parked();
    cx.simulate_input("Today, ");
    run(cx, "ctrl-s");
    assert_eq!(Project::open(&root).unwrap().document(&slug("untitled-scene")).unwrap().prose(), "Today, Kaderly sails.");
    second.update_in(cx, |e, window, cx| e.focus_at(0, window, cx));
    cx.run_until_parked();
    run(cx, "ctrl-z ctrl-s");
    assert_eq!(Project::open(&root).unwrap().document(&slug("dockside")).unwrap().prose(), DOCKSIDE);
}

#[gpui::test]
fn returning_to_a_cached_draft_cannot_revive_replaced_text(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    draft(&ws, cx);
    open_item(&ws, BinderRef::Document(slug("dockside")), cx);
    search(&ws, "calder", "Kader", cx);
    ws.update_in(cx, |ws, window, cx| ws.replace_all(window, cx));
    cx.run_until_parked();
    draft(&ws, cx);
    let editor = child(&ws, "dockside", cx);
    assert!(editor.read_with(cx, |ed, cx| ed.text(cx)).starts_with("Kader came in. KADER!"));
}

#[gpui::test]
fn both_panes_keep_the_same_replacement_when_a_scene_is_also_in_draft(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    draft(&ws, cx);
    let inline = child(&ws, "dockside", cx);
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(BinderRef::Document(slug("dockside")), window, cx));
    cx.run_until_parked();
    search(&ws, "calder", "Kader", cx);
    ws.update_in(cx, |ws, window, cx| ws.replace_all(window, cx));
    cx.run_until_parked();
    let revised = "Kader came in. KADER! said the harbourmaster.";
    assert_eq!(open_document(&ws, cx).1, revised);
    assert_eq!(inline.read_with(cx, |ed, cx| ed.text(cx)), revised);
    assert_eq!(Project::open(root).unwrap().document(&slug("dockside")).unwrap().prose(), revised);
}

#[gpui::test]
fn suggesting_documents_are_excluded_before_confirmation(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    cx.simulate_input("Calder waited.");
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::suggesting::Suggesting);
    cx.run_until_parked();
    search(&ws, "calder", "Kader", cx);
    run(cx, "ctrl-alt-enter");
    assert!(!cx.update(gpui_kit::component::WindowExt::has_active_dialog));
    ws.update_in(cx, |ws, window, cx| {
        assert!(ws.notice.as_ref().unwrap().contains("Editing"));
        ws.search.panel.update(cx, |p, cx| p.set_entire_project(true, window, cx));
        let plan = ws.replacement_plan(cx).unwrap();
        let (title, detail) = plan.prompt();
        assert_eq!(title, "Replace 2 matches in 1 scene?");
        assert!(detail.contains("Dockside") && detail.contains("Suggesting"));
        ws.replace_confirmed(&plan, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(open_document(&ws, cx).1, "Calder waited.");
    assert!(ws.read_with(cx, |ws, _| ws.project.document(&slug("dockside")).unwrap().prose().starts_with("Kader")));
}

#[gpui::test]
fn replacing_one_match_in_a_later_draft_child_keeps_its_editor(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(960.)));
    draft(&ws, cx);
    let second = child(&ws, "dockside", cx);
    let row = cx.debug_bounds("reading-editor-dockside").unwrap();
    cx.simulate_click(row.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    assert_eq!(ws.read_with(cx, |ws, cx| ws.document_at(cx)), Some(slug("dockside")));
    search(&ws, "calder", "Kader", cx);
    assert_eq!(summary(&ws, cx), "2 matches in 1 scene");
    run(cx, "ctrl-shift-enter");
    settle(cx);
    assert_eq!(summary(&ws, cx), "1 match in 1 scene");
    assert_eq!(second, child(&ws, "dockside", cx));
    run(cx, "escape ctrl-s");
    let project = Project::open(root).unwrap();
    assert_eq!(project.document(&slug("dockside")).unwrap().prose(), "Kader came in. CALDER! said the harbourmaster.");
}

#[gpui::test]
fn a_title_only_confirmation_does_not_offer_editor_undo(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    search(&ws, "untitled", "Arrival", cx);
    let (_, detail) = ws.read_with(cx, |ws, cx| ws.replacement_plan(cx).unwrap().prompt());
    assert!(detail.contains("History") && detail.contains("titles"), "{detail}");
    assert!(!detail.to_lowercase().contains("undo"), "{detail}");
}
