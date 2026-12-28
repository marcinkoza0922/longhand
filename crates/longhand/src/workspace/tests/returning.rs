//! Coming back to a scene, a cut and a transition after saving the book.

use std::fs;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use gpui_kit::component::WindowExt as _;
use longhand_core::annotation::Kind;
use longhand_core::manuscript::{Book, BookOptions};
use longhand_core::{Project, Slug};

use super::{SCENE, editor_text, init, manuscript, open_with_root, select, setup_with_root};
use crate::binder::BinderRef;
use crate::ui_state::UiStateStore;
use crate::workspace::cuts::SaveSceneVersion;
use crate::workspace::reminders::{DismissReminder, JumpToReminder};
use crate::workspace::{MoveToCuts, Workspace};

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let point = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
    cx.simulate_mouse_down(point, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn cursor(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> usize {
    ws.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).cursor(cx))
}

#[gpui::test]
fn reminder_follows_edits_and_leaves_a_copy_after_dismissal(cx: &mut TestAppContext) {
    let (_dir, root, ws, window) = setup_with_root(cx);
    window.simulate_input("Mara opened it.");
    select(&ws, 5..5, window);
    keys(window, "ctrl-k j");
    assert!(window.update(|window, cx| window.has_active_dialog(cx)));
    window.simulate_input("Why the letter?");
    keys(window, "enter");
    assert!(window.debug_bounds("reminder").is_some());
    assert!(window.debug_bounds("status-reminder-badge").is_some());
    select(&ws, 0..0, window);
    window.simulate_input("Été. ");
    keys(window, "ctrl-s");
    let inbox = root.join("notes/Inbox.md");
    let entry = fs::read_to_string(&inbox).unwrap();
    assert!(entry.contains("Reminder\n\nWhy the letter?"), "{entry}");
    assert!(!fs::read_to_string(root.join(SCENE)).unwrap().contains("Why"));
    let saved = Project::open(&root).unwrap();
    let book = Book::from_project(&saved, None, &BookOptions::default()).unwrap();
    assert!(!longhand_core::export::markdown(&book).contains("Why the letter?"));
    let (ws, window) = open_with_root(cx, &root, UiStateStore::none());
    // Reopening a project with an active reminder opens to it and shows a read-only modal.
    assert!(window.update(|window, cx| window.has_active_dialog(cx)));
    assert!(window.debug_bounds("reminder").is_some());
    assert!(window.debug_bounds("status-reminder-badge").is_some());
    // Closing hides the modal while keeping the reminder active.
    keys(window, "escape");
    assert!(!window.update(|window, cx| window.has_active_dialog(cx)));
    assert!(window.debug_bounds("reminder").is_some());
    assert!(window.debug_bounds("status-reminder-badge").is_some());
    window.dispatch_action(JumpToReminder);
    window.run_until_parked();
    assert_eq!(cursor(&ws, window), "Été. Mara ".len());
    window.dispatch_action(DismissReminder);
    keys(window, "ctrl-s");
    assert!(window.debug_bounds("reminder").is_none());
    assert!(window.debug_bounds("status-reminder-badge").is_none());
    assert_eq!(fs::read_to_string(inbox).unwrap(), entry);
    assert_eq!(editor_text(&ws, window), "Été. Mara opened it.");
    let project = Project::open(&root).unwrap();
    assert!(project.annotations(&Slug::new("untitled-scene").unwrap()).is_empty());
}

#[gpui::test]
fn transition_edits_stay_in_the_chapter_and_undo_in_their_own_scene(cx: &mut TestAppContext) {
    init(cx);
    let mut book = manuscript::start(cx, &[("untitled-scene", "She left.\n\n[^1]: Wait."), ("harbour", "At dawn.")]);
    let chapter = book.workspace.read_with(book.cx, |ws, _| ws.project.structure.sections[0].id.clone());
    book.click(format!("binder-section:{chapter}").leak());
    book.double_click("reading-scene-untitled-scene");
    assert!(book.cx.debug_bounds("reading-previous").is_none());
    assert!(book.cx.debug_bounds("reading-next").is_some());
    book.keys("end");
    book.type_text(" No one knew.");
    book.click("reading-next");
    assert!(book.cx.debug_bounds("reading-next").is_none(), "don't cross the chapter boundary");
    assert!(book.cx.debug_bounds("reading-previous").is_some());
    assert_eq!(cursor(&book.workspace, book.cx), 0);
    book.type_text("Later. ");
    book.keys("ctrl-k [");
    assert_eq!(editor_text(&book.workspace, book.cx), "She left. No one knew.\n\n[^1]: Wait.");
    assert_eq!(cursor(&book.workspace, book.cx), "She left. No one knew.".len());
    book.keys("ctrl-z");
    assert_eq!(editor_text(&book.workspace, book.cx), "She left.\n\n[^1]: Wait.");
    book.keys("ctrl-k ]");
    assert_eq!(editor_text(&book.workspace, book.cx), "Later. At dawn.");
    book.keys("ctrl-k r");
    assert_eq!(book.at().0, Some(BinderRef::Section(chapter)));
    assert!(book.cx.debug_bounds("reading").is_some());
    book.workspace.read_with(book.cx, |ws, _| {
        assert_eq!(ws.project.scene(&Slug::new("harbour").unwrap()).unwrap().prose(), "Later. At dawn.");
    });
}

fn comment(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<std::ops::Range<usize>> {
    ws.read_with(cx, |ws, cx| {
        let notes = ws.annotated_editor(cx).unwrap().read(cx).annotations();
        let (note, range) = notes.iter().find(|(a, _)| a.kind == Kind::Comment).unwrap();
        assert_eq!(note.body, "Keep this image.");
        range.cloned()
    })
}

#[gpui::test]
fn passage_survives_reopen_and_restores_the_comment_and_italics(cx: &mut TestAppContext) {
    let (_dir, root, ws, window) = setup_with_root(cx);
    window.simulate_input("The *red* door.");
    select(&ws, 5..8, window);
    keys(window, "ctrl-alt-m");
    window.simulate_input("Keep this image.");
    keys(window, "ctrl-enter");
    select(&ws, 4..10, window);
    window.dispatch_action(MoveToCuts);
    keys(window, "ctrl-s");
    assert_eq!(editor_text(&ws, window), "The door.");
    assert_eq!(comment(&ws, window), None);
    let saved = Project::open(&root).unwrap();
    let scene = Slug::new("untitled-scene").unwrap();
    assert_eq!(saved.scene_word_count(&scene), 2);
    assert!(!fs::read_to_string(root.join(SCENE)).unwrap().contains("red"));
    let book = Book::from_project(&saved, None, &BookOptions::default()).unwrap();
    let export = longhand_core::export::markdown(&book);
    assert!(export.contains("The door.") && !export.contains("*red*"), "{export}");
    let (ws, window) = open_with_root(cx, &root, UiStateStore::none());
    keys(window, "ctrl-k c enter");
    click(window, "restore-cut");
    assert_eq!(editor_text(&ws, window), "The *red* door.");
    assert_eq!(comment(&ws, window), Some(5..8));
    keys(window, "ctrl-z");
    assert_eq!(editor_text(&ws, window), "The door.");
    assert_eq!(comment(&ws, window), None);
}

#[gpui::test]
fn named_versions_compare_and_restore_without_overwriting_the_only_copy(cx: &mut TestAppContext) {
    let (_dir, root, ws, window) = setup_with_root(cx);
    window.simulate_input("First ending.");
    window.dispatch_action(SaveSceneVersion);
    window.run_until_parked();
    window.simulate_input("Original ending");
    keys(window, "enter ctrl-a");
    window.simulate_input("Second ending.");
    keys(window, "ctrl-k c enter");
    keys(window, "home shift-right shift-right shift-right shift-right shift-right");
    click(window, "copy-cut");
    assert_eq!(window.read_from_clipboard().unwrap().text().unwrap(), "First");
    assert_eq!(editor_text(&ws, window), "Second ending.");
    click(window, "restore-cut");
    assert_eq!(editor_text(&ws, window), "First ending.");
    keys(window, "ctrl-s");
    let project = Project::open(&root).unwrap();
    let notes = project.annotations(&Slug::new("untitled-scene").unwrap());
    let versions: Vec<_> = notes.iter().filter_map(|(a, _)| a.cut_text()).collect();
    assert_eq!(versions, ["First ending.", "Second ending."]);
    keys(window, "ctrl-z");
    assert_eq!(editor_text(&ws, window), "Second ending.");
}

#[gpui::test]
fn a_stale_comparison_cannot_replace_new_prose(cx: &mut TestAppContext) {
    let (_dir, _root, ws, window) = setup_with_root(cx);
    window.simulate_input("The boat sank.");
    select(&ws, 4..9, window);
    window.dispatch_action(MoveToCuts);
    keys(window, "ctrl-k c enter");
    ws.update_in(window, |ws, window, cx| {
        let edit = (0..3, "The".to_owned(), "They".to_owned());
        ws.annotated_editor(cx).unwrap().update(cx, |editor, cx| assert!(editor.replace_matches(&[edit], window, cx)));
    });
    window.run_until_parked();
    click(window, "restore-cut");
    assert_eq!(editor_text(&ws, window), "They sank.");
}

#[gpui::test]
fn a_failed_save_never_removes_the_selected_words(cx: &mut TestAppContext) {
    let (_dir, root, ws, window) = setup_with_root(cx);
    window.simulate_input("Do not lose this ending.");
    keys(window, "ctrl-s");
    let file = root.join("annotations/untitled-scene.jsonl");
    fs::create_dir_all(file).unwrap();
    select(&ws, 7..12, window);
    window.dispatch_action(MoveToCuts);
    window.run_until_parked();
    assert_eq!(editor_text(&ws, window), "Do not lose this ending.");
    assert!(fs::read_to_string(root.join(SCENE)).unwrap().contains("Do not lose this ending."));
}

#[gpui::test]
fn undo_the_cut_reanchors_a_comment_and_deletes_the_cut(cx: &mut TestAppContext) {
    let (_dir, _root, ws, window) = setup_with_root(cx);
    window.simulate_input("The boat sank.");
    select(&ws, 4..8, window);
    keys(window, "ctrl-alt-m");
    window.simulate_input("Keep this image.");
    keys(window, "ctrl-enter");
    select(&ws, 4..9, window);
    window.dispatch_action(MoveToCuts);
    window.run_until_parked();
    assert_eq!(editor_text(&ws, window), "The sank.");
    assert_eq!(comment(&ws, window), None);
    ws.read_with(window, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        assert_eq!(editor.annotations().iter().find_map(|(a, _)| a.cut_text()), Some("boat "));
    });
    keys(window, "ctrl-z");
    assert_eq!(editor_text(&ws, window), "The boat sank.");
    assert_eq!(comment(&ws, window), Some(4..8));
    ws.read_with(window, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        assert_eq!(editor.annotations().iter().find_map(|(a, _)| a.cut_text()), None);
    });
    keys(window, "ctrl-y");
    assert_eq!(editor_text(&ws, window), "The sank.");
    assert_eq!(comment(&ws, window), None);
    ws.read_with(window, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        assert_eq!(editor.annotations().iter().find_map(|(a, _)| a.cut_text()), Some("boat "));
    });
}

#[gpui::test]
fn web_inbox_reminders_preserve_saved_excerpts(cx: &mut TestAppContext) {
    let (_dir, root, ws, window) = setup_with_root(cx);
    let header = concat!(
        "```longhand-web-v1\r\n",
        "{\"url\":\"https://example.test/map\"}\r\n",
        "{\"id\":\"612c7b5e-8d98-4217-a2c8-7d88a708fb61\",\"text\":\"Harbor\",\"url\":\"https://example.test\"}\r\n",
        "```\r\n"
    );
    let file = root.join("notes/Inbox.md");
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(&file, header).unwrap();
    let path = longhand_core::note::NotePath::new("Inbox.md").unwrap();
    ws.update(window, |ws, _| { ws.project.refresh(); });
    window.simulate_input("Mara opened it.");
    for open in [false, true] {
        if open {
            ws.update_in(window, |ws, window, cx| ws.open_to_side(BinderRef::Note(path.clone()), window, cx));
            window.run_until_parked();
            window.dispatch_action(crate::workspace::pane::FocusOtherPane);
            window.run_until_parked();
        }
        select(&ws, 5..5, window);
        keys(window, "ctrl-k j");
        window.simulate_input("Check the map");
        keys(window, "enter");
        let saved = fs::read_to_string(&file).unwrap();
        assert!(saved.starts_with(header) && saved.ends_with("Check the map\n"), "{saved}");
        window.dispatch_action(DismissReminder);
        keys(window, "ctrl-s");
    }
}
