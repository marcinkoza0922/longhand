//! Leaf schema levels as text files, automatic leaf-to-parent conversion,
//! combined editable parent views, and scoped binder context menus.

use gpui::{Modifiers, MouseButton, MouseMoveEvent, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px, size};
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
fn draft_marks_the_document_at_the_reading_position(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let folder = project.chapters().next().unwrap().id.clone();
    let first = project.structure.documents().next().unwrap().clone();
    let prose = "A line of prose.\n\n".repeat(60);
    project.save_document_prose(&first, &prose).unwrap();
    project.insert_document_with(&folder, 1, "Second", &prose, |_| {}).unwrap();
    let (ws, cx) = open_with_root(cx, project.root(), UiStateStore::none());
    cx.update(|window, cx| {
        window.activate_window();
        cx.set_reduce_motion(true);
    });
    cx.simulate_resize(size(px(1400.), px(960.)));
    cx.run_until_parked();

    click(cx, "binder-row-section:chapter-1");
    cx.simulate_keystrokes("ctrl-2");
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-draft-scene:untitled-scene").is_some());
    assert!(cx.debug_bounds("binder-row-scene:second").is_some());
    let page = cx.debug_bounds("reading").unwrap();
    let position = point(page.left() + px(12.), page.center().y);
    cx.simulate_event(MouseMoveEvent { position, ..Default::default() });
    cx.update(|_, cx| cx.set_reduce_motion(false));
    // First scroll within the long document to bring the next one into the list's
    // measurement range. Then leave a quarter of the viewport above its start.
    for remaining in [0.9, 0.25] {
        let first_bounds = cx.debug_bounds("reading-editor-untitled-scene").unwrap();
        cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), page.top() + page.size.height * remaining - first_bounds.bottom())),
            ..Default::default()
        });
    }
    assert!(cx.debug_bounds("binder-draft-scene:second").is_some());
    assert!(cx.debug_bounds("binder-draft-scene:untitled-scene").is_some(), "the old dot fades out as the new one appears");
    cx.executor().advance_clock(std::time::Duration::from_millis(150));
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
    assert!(cx.debug_bounds("binder-draft-scene:untitled-scene").is_none());
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.pane.target(), Some(&BinderRef::Section(folder)));
        assert_eq!(ws.binder.read(cx).selected_item().map(|item| item.id.as_ref()), Some("section:chapter-1"));
    });

    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.simulate_resize(size(px(1400.), px(600.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-draft-scene:untitled-scene").is_some(), "a shorter viewport moves the reading position back into the first document");
    assert!(cx.debug_bounds("binder-draft-scene:second").is_none());
    cx.simulate_resize(size(px(1400.), px(960.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-draft-scene:second").is_some());
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    assert!(cx.debug_bounds("binder-draft-scene:untitled-scene").is_some());
    assert!(cx.debug_bounds("binder-draft-scene:second").is_none());
    click(cx, "pane-view-outline");
    assert!(cx.debug_bounds("binder-draft-scene:untitled-scene").is_none());
}

#[gpui::test]
fn combined_parent_view_edits_multiple_children_and_saves_each_file(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let ch1 = project.chapters().next().unwrap().id.clone();
    let first = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&first, "First draft.").unwrap();
    let second = project.insert_document_with(&ch1, 1, "Second", "Second draft.", |_| {}).unwrap();
    let outside = project.create_section(&slug("chapter"), "Outside", None).unwrap();
    project.insert_document_with(&outside, 0, "Elsewhere", "Outside.", |_| {}).unwrap();
    let ch2 = project.create_section(&slug("chapter"), "Empty Chapter", None).unwrap();
    // Make ch2 genuinely empty so we also exercise the empty-parent CTA.
    for id in project.structure.documents_in(&ch2).cloned().collect::<Vec<_>>() {
        project.delete_document(&id).unwrap();
    }
    let root = project.root().to_path_buf();

    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1400.), px(960.)));
    cx.run_until_parked();

    // Clicking a parent section opens its combined editable view with inline editors for all children.
    click(cx, "binder-row-section:chapter-1");
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.pane.target(), Some(&BinderRef::Section(ch1.clone())));
        assert_eq!(ws.binder.read(cx).selected_item().map(|i| i.id.as_ref()), Some("section:chapter-1"));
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
        assert_eq!(counts.scene, Some(3));
        assert_eq!(counts.by_item.get("section:chapter-1"), Some(&6));
        assert_eq!(counts.manuscript, 7);
        assert_eq!(counts.shown, 6);
    });

    // Autosave writes each child's changes back to its own file.
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.document(&first).unwrap().prose(), "First draft. One.");
    assert_eq!(reopened.document(&second).unwrap().prose(), "Second draft. Two.");

    // Opening an empty parent shows the "New <child>" button and creates a child inside it.
    let ch2_row: &'static str = Box::leak(format!("binder-row-section:{ch2}").into_boxed_str());
    click(cx, ch2_row);
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().map(|i| i.id.as_ref()), Some(format!("section:{ch2}").as_str()));
    });
    assert!(cx.debug_bounds("reading-empty-new").is_some(), "empty parent offers a New child button");

    // Reopening the first folder highlights the folder itself, not the last child edited in it.
    click(cx, "binder-section:chapter-1");
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().map(|i| i.id.as_ref()), Some("section:chapter-1"));
    });

    // Clicking a child editor updates the highlight; clicking the already-open folder moves it back.
    click(cx, "reading-editor-untitled-scene");
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().map(|i| i.id.as_ref()), Some("scene:untitled-scene"));
    });
    click(cx, "binder-section:chapter-1");
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().map(|i| i.id.as_ref()), Some("section:chapter-1"));
    });

    click(cx, ch2_row);
    click(cx, "reading-empty-new");
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.structure.documents_in(&ch2).count(), 1, "created a child text file inside the empty parent");
}

#[gpui::test]
fn convert_one_document_to_a_folder_preserving_its_prose(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let levels = Levels::from_chain(&["Anthology", "Story"], None);
    let mut project = Project::create_with_levels(dir.path().join("anthology"), "Anthology", levels).unwrap();
    let first = project.structure.documents().next().unwrap().clone();
    project.rename_document(&first, "The Lantern").unwrap();
    project.save_document_prose(&first, "A light on the cliff.").unwrap();
    let root = project.root().to_path_buf();

    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1400.), px(960.)));
    let id = project.structure.section_of(&first).unwrap().id.clone();
    cx.simulate_keystrokes("ctrl-1");
    ws.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::Document(first.clone()), cx));
    cx.dispatch_action(crate::workspace::MakeFolder);
    cx.run_until_parked();
    let reopened = Project::open(&root).unwrap();
    let story = reopened.structure.section(&id).unwrap();
    assert!(!story.is_file(reopened.levels()));
    assert_eq!(story.title, "The Lantern");
    assert!(story.scenes.is_empty(), "parent Story holds child Section text files, not direct scenes");
    let child_scenes: Vec<_> = reopened.structure.documents_in(&story.id).cloned().collect();
    assert_eq!(child_scenes, [first]);
    assert_eq!(reopened.document(&child_scenes[0]).unwrap().prose(), "A light on the cliff.");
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

    right_click_row(cx, "binder-row-group:manuscript");
    assert!(cx.debug_bounds("menu-item-New document…").is_some());
    assert!(cx.debug_bounds("menu-item-New folder…").is_some());
    assert!(cx.debug_bounds("menu-item-Collate…").is_some());
    assert!(cx.debug_bounds("menu-item-Change ID…").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    right_click_row(cx, "binder-row-section:part-1");
    assert!(cx.debug_bounds("menu-item-New document…").is_some());
    assert!(cx.debug_bounds("menu-item-New folder…").is_some());
    assert!(cx.debug_bounds("menu-item-Item settings…").is_some());
    assert!(cx.debug_bounds("menu-item-Exclude from draft").is_none());
    assert!(cx.debug_bounds("menu-item-Collation hint…").is_none());
    assert!(cx.debug_bounds("menu-item-Opening…").is_none());
    assert!(cx.debug_bounds("menu-item-Change ID…").is_none());
    assert!(cx.debug_bounds("menu-item-Move up").is_none());
    assert!(cx.debug_bounds("menu-item-Move down").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    right_click_row(cx, "binder-row-section:chapter-1");
    assert!(cx.debug_bounds("menu-item-New document…").is_some());
    assert!(cx.debug_bounds("menu-item-New folder…").is_some());
    assert!(cx.debug_bounds("menu-item-Change ID…").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // Scene row: lean menu without Change ID, Move up/down, or template clutter.
    right_click_row(cx, "binder-row-scene:untitled-scene");
    assert!(cx.debug_bounds("menu-item-Item settings…").is_some());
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

#[gpui::test]
fn combined_draft_recovers_all_edited_children_together(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.chapters().next().unwrap().id.clone();
    let first = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&first, "First draft.").unwrap();
    let second = project.insert_document_with(&chapter, 1, "Second", "Second draft.", |_| {}).unwrap();
    let root = project.root();
    let (ws, cx) = open_with_root(cx, root, UiStateStore::none());
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1400.), px(960.)));
    cx.run_until_parked();
    click(cx, "binder-row-section:chapter-1");
    click(cx, "reading-editor-untitled-scene");
    cx.simulate_keystrokes("end");
    cx.simulate_input(" One.");
    cx.run_until_parked();
    // Switching children normally saves the first one. Remove it before
    // switching so both children really do have unsaved edits at recovery.
    std::fs::remove_file(project.document_path(&first)).unwrap();
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| assert!(ws.pane.missing.is_some()));
    click(cx, "reading-editor-second");
    cx.simulate_keystrokes("end");
    cx.simulate_input(" Two.");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-s");
    super::toolbar::click("leave-save", cx);
    let copy = std::fs::read_dir(root).unwrap().map(|e| e.unwrap().path())
        .find(|p| p.file_name().unwrap().to_str().unwrap().starts_with("Recovered-")).unwrap();
    for (id, text) in [(&first, "First draft. One."), (&second, "Second draft. Two.")] {
        let file = std::fs::read_to_string(copy.join(format!("{id}.html"))).unwrap();
        assert!(file.contains(text), "{file}");
    }
    assert!(!project.document_path(&first).exists());
    assert_eq!(Project::open(root).unwrap().document(&second).unwrap().prose(), "Second draft.");
}
