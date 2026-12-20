//! Leaf schema levels as text files, automatic leaf-to-parent conversion,
//! combined editable parent views, and scoped binder context menus.

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};
use longhand_core::levels::Levels;
use longhand_core::{Project, Slug};

use super::{AUTOSAVE_DELAY, init, open_with_root, setup_with_root};
use crate::binder::BinderRef;
use crate::ui_state::UiStateStore;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let center = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
    cx.simulate_mouse_down(center, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(center, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn right_click_row(cx: &mut VisualTestContext, row: &'static str) {
    let bounds = cx.debug_bounds(row).unwrap_or_else(|| panic!("missing {row}"));
    let at = point(bounds.left() + px(60.), bounds.center().y);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn combined_parent_view_edits_multiple_children_and_saves_each_file(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let ch1 = project.chapters().next().unwrap().id.clone();
    let first = project.structure.scenes().next().unwrap().clone();
    project.save_scene_prose(&first, "First draft.").unwrap();
    let second = project.create_scene_with(&ch1, 1, "Second", "Second draft.", |_| {}).unwrap();
    let ch2 = project.create_section(&slug("chapter"), "Empty Chapter", None).unwrap();
    // Make ch2 genuinely empty so we also exercise the empty-parent CTA.
    for id in project.structure.scenes_in(&ch2).cloned().collect::<Vec<_>>() {
        project.delete_scene(&id).unwrap();
    }
    let root = project.root().to_path_buf();

    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    cx.simulate_resize(size(px(1400.), px(960.)));
    cx.run_until_parked();

    // Clicking a parent section opens its combined editable view with inline editors for all children.
    click(cx, "binder-row-section:chapter-1");
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.pane.target(), Some(&BinderRef::Section(ch1.clone())));
    });
    assert!(cx.debug_bounds("reading-editor-untitled-scene").is_some(), "first child editor mounted");
    assert!(cx.debug_bounds("reading-editor-second").is_some(), "second child editor mounted");

    // Edit the first child directly in place, then edit the second child in the same pane.
    click(cx, "reading-editor-untitled-scene");
    cx.simulate_keystrokes("end");
    cx.simulate_input(" One.");
    cx.run_until_parked();

    click(cx, "reading-editor-second");
    cx.simulate_keystrokes("end");
    cx.simulate_input(" Two.");
    cx.run_until_parked();

    // Live word count reflects both unsaved inline edits immediately.
    ws.read_with(cx, |ws, cx| {
        let counts = ws.word_counts(cx);
        assert_eq!(counts.by_item.get("section:chapter-1"), Some(&6));
        assert_eq!(counts.manuscript, 6);
    });

    // Autosave writes each child's changes back to its own file.
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.scene(&first).unwrap().prose(), "First draft. One.");
    assert_eq!(reopened.scene(&second).unwrap().prose(), "Second draft. Two.");

    // Opening an empty parent shows the "New <child>" button and creates a child inside it.
    let ch2_row: &'static str = Box::leak(format!("binder-row-section:{ch2}").into_boxed_str());
    click(cx, ch2_row);
    assert!(cx.debug_bounds("reading-empty-new").is_some(), "empty parent offers a New child button");
    click(cx, "reading-empty-new");
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.structure.scenes_in(&ch2).count(), 1, "created a child text file inside the empty parent");
}

#[gpui::test]
fn adding_a_child_to_a_leaf_level_in_schemas_converts_its_text_files_to_folders(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let levels = Levels::from_chain(&["Anthology", "Story"], None);
    let mut project = Project::create_with_levels(dir.path().join("anthology"), "Anthology", levels).unwrap();
    let first = project.structure.scenes().next().unwrap().clone();
    project.rename_scene(&first, "The Lantern").unwrap();
    project.save_scene_prose(&first, "A light on the cliff.").unwrap();
    let root = project.root().to_path_buf();

    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    cx.simulate_resize(size(px(1400.), px(960.)));
    ws.update_in(cx, |ws, w, cx| ws.open_novel_settings(Some("Schemas"), None, w, cx));
    cx.run_until_parked();

    // Add a child level "Part" under the leaf level "Story".
    click(cx, "tree-add-level:story");
    cx.simulate_input("Section");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    // Confirm the conversion dialog if shown.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    let reopened = Project::open(&root).unwrap();
    assert!(!reopened.levels().is_leaf(&slug("story")), "Story is now a parent folder level");
    assert!(reopened.levels().is_leaf(&slug("section")), "Section is the new leaf text-file level");
    let story = reopened.structure.sections.iter().find(|s| s.level == slug("story")).unwrap();
    assert_eq!(story.title, "The Lantern");
    assert!(story.scenes.is_empty(), "parent Story holds child Section text files, not direct scenes");
    let child_scenes: Vec<_> = reopened.structure.scenes_in(&story.id).cloned().collect();
    assert_eq!(child_scenes.len(), 1);
    assert_eq!(reopened.scene(&child_scenes[0]).unwrap().prose(), "A light on the cliff.");
}

#[gpui::test]
fn binder_context_menus_scope_new_items_and_omit_change_id(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(1000.)));
    ws.update(cx, |ws, cx| {
        ws.project.create_section(&slug("part"), "Part 1", None).unwrap();
        ws.structure_changed(cx);
        ws.binder.update(cx, |tree, cx| tree.expand(&"type:character".into(), cx));
    });
    cx.run_until_parked();

    // Project root: only top-level Part (direct child), no Change ID.
    right_click_row(cx, "binder-row-group:manuscript");
    assert!(cx.debug_bounds("menu-item-New part").is_some());
    assert!(cx.debug_bounds("menu-item-New chapter").is_none());
    assert!(cx.debug_bounds("menu-item-New scene").is_none());
    assert!(cx.debug_bounds("menu-item-Change ID…").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // Part row: only Chapter (direct child), no Part/Scene, no Change ID, no Move up/down.
    right_click_row(cx, "binder-row-section:part-1");
    assert!(cx.debug_bounds("menu-item-New chapter").is_some());
    assert!(cx.debug_bounds("menu-item-New part").is_none());
    assert!(cx.debug_bounds("menu-item-New scene").is_none());
    assert!(cx.debug_bounds("menu-item-Change ID…").is_none());
    assert!(cx.debug_bounds("menu-item-Move up").is_none());
    assert!(cx.debug_bounds("menu-item-Move down").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // Chapter row: only Scene (direct child), no Part/Chapter, no Change ID.
    right_click_row(cx, "binder-row-section:chapter-1");
    assert!(cx.debug_bounds("menu-item-New scene").is_some());
    assert!(cx.debug_bounds("menu-item-New part").is_none());
    assert!(cx.debug_bounds("menu-item-New chapter").is_none());
    assert!(cx.debug_bounds("menu-item-Change ID…").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // Scene row: lean menu without Change ID, Move up/down, or template clutter.
    right_click_row(cx, "binder-row-scene:untitled-scene");
    assert!(cx.debug_bounds("menu-item-Rename…").is_some());
    assert!(cx.debug_bounds("menu-item-Delete…").is_some());
    assert!(cx.debug_bounds("menu-item-Change ID…").is_none());
    assert!(cx.debug_bounds("menu-item-Move up").is_none());
    assert!(cx.debug_bounds("menu-item-Change template…").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // Codex type & subtype rows: scoped "New <type>…", no Change ID, no "New type…".
    let tab = cx.debug_bounds("binder-tab-codex").unwrap().center();
    cx.simulate_mouse_down(tab, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(tab, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    ws.update(cx, |ws, cx| ws.binder.update(cx, |tree, cx| tree.expand(&"type:character".into(), cx)));
    cx.run_until_parked();
    right_click_row(cx, "binder-row-type:character");
    assert!(cx.debug_bounds("menu-item-New character…").is_some());
    assert!(cx.debug_bounds("menu-item-New type…").is_none());
    assert!(cx.debug_bounds("menu-item-Change ID…").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    right_click_row(cx, "binder-row-type:character-main");
    assert!(cx.debug_bounds("menu-item-New main…").is_some());
    assert!(cx.debug_bounds("menu-item-New type…").is_none());
    assert!(cx.debug_bounds("menu-item-Change ID…").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
}
