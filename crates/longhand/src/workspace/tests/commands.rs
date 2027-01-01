//! The command palette, the manuscript and entity pickers, and command-line
//! aliases.

use std::fs;

use gpui::TestAppContext;
use longhand_core::{Project, Slug};

use super::{SCENE, editor_text, setup_with_root};

#[gpui::test]
fn command_palette_runs_commands_and_remembers_them(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    workspace.read_with(cx, |ws, _| assert!(ws.show_binder));
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_input("tog bind");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert!(!ws.show_binder, "the command ran");
        assert_eq!(ws.recent_commands, ["workspace::ToggleBinder"]);
    });

    // Focus is back in the editor.
    cx.simulate_input("Prose.");
    assert_eq!(editor_text(&workspace, cx), "Prose.");

    // The recent command comes first, so Enter runs it again.
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.show_binder));
}

#[gpui::test]
fn manuscript_picker_opens_folders_and_documents_without_hints(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let (folder, document) = workspace.update(cx, |ws, cx| {
        let folder = ws.project.new_folder("Fragments", None, None, None).unwrap();
        let document = ws.project.new_document("Postcard", Some(&folder), None, None, "", |_| {}).unwrap();
        ws.refresh_binder(cx);
        (folder, document)
    });
    for (query, target) in [
        ("Fragments", crate::binder::BinderRef::Section(folder)),
        ("Postcard", crate::binder::BinderRef::Document(document)),
    ] {
        cx.simulate_keystrokes("ctrl-p");
        cx.run_until_parked();
        cx.simulate_input(query);
        cx.run_until_parked();
        assert_eq!(crate::picker::testing::rows(cx).first().map(String::as_str), Some(query));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        workspace.read_with(cx, |ws, _| assert!(ws.is_open(&target), "{query}"));
    }
}

#[gpui::test]
fn manuscript_picker_opens_the_document(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    workspace.update(cx, |ws, cx| {
        let id = Slug::new("untitled-scene").unwrap();
        ws.project.rename_document(&id, "Dockside").unwrap();
        ws.refresh_binder(cx);
    });
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id().unwrap().as_str(), "untitled-scene-2"));

    cx.simulate_keystrokes("ctrl-p");
    cx.run_until_parked();
    cx.simulate_input("dock");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id().unwrap().as_str(), "untitled-scene"));
    cx.simulate_input("Typed.");
    assert_eq!(editor_text(&workspace, cx), "Typed.", "the picked scene has focus");

    // Recent toggles back to the previous scene.
    cx.simulate_keystrokes("ctrl-r enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id().unwrap().as_str(), "untitled-scene-2"));
}

#[gpui::test]
fn entity_picker_reveals_the_entity_in_the_binder(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(
        root.join("codex/characters/mara-voss.md"),
        "---\nid: mara-voss\ntype: character\nname: Mara Voss\naliases: [the Voss girl]\n---\n",
    )
    .unwrap();
    workspace.update(cx, |ws, cx| {
        ws.project = Project::open(&root).unwrap();
        ws.refresh_binder(cx);
    });
    cx.simulate_keystrokes("ctrl-shift-e");
    cx.run_until_parked();
    cx.simulate_input("voss girl");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let selected = ws.binder.read(cx).selected_item().map(|i| i.id.clone());
        assert_eq!(selected.as_deref(), Some("entity:mara-voss"));
    });
}

#[gpui::test]
fn command_line_aliases_win(cx: &mut TestAppContext) {
    let (_dir, root, _workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Unsaved.");
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.simulate_input(":w");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(fs::read_to_string(root.join(SCENE)).unwrap().contains("Unsaved.</p>"), ":w saved");
}
