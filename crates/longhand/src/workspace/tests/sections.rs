//! Binder creation, moves and role fields.

use std::fs;
use std::path::Path;

use gpui::{Entity, SharedString, TestAppContext, VisualTestContext};
use longhand_core::Slug;

use super::setup_with_root;
use crate::binder::{self, BinderRef};
use crate::workspace::Workspace;


fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

/// The manuscript's container sections as `id` or `id in parent`, in order.
fn sections(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.read_with(cx, |ws, _| {
        let levels = ws.project.levels();
        let sections = ws.project.structure.sections.iter().filter(|s| !s.is_file(levels));
        sections.map(|s| s.parent.as_ref().map_or_else(|| s.id.to_string(), |p| format!("{} in {p}", s.id))).collect()
    })
}

fn selected(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<SharedString> {
    workspace.read_with(cx, |ws, cx| ws.binder.read(cx).selected_item().map(|i| i.id.clone()))
}

fn select(workspace: &Entity<Workspace>, id: &str, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::Section(slug(id)), cx));
    cx.run_until_parked();
}

/// Pick `level` in New section… and accept the suggested title.
fn new_section(level: &str, cx: &mut VisualTestContext) {
    cx.dispatch_action(crate::workspace::NewSectionOfLevel);
    cx.run_until_parked();
    cx.simulate_input(level);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

fn write_structure(root: &Path, text: &str) {
    fs::write(root.join("manuscript/structure.toml"), text).unwrap();
}

#[gpui::test]
fn a_part_is_made_and_chapters_move_into_it(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    new_section("part", cx);
    assert_eq!(sections(&workspace, cx), ["chapter-1", "part-1"]);
    assert_eq!(selected(&workspace, cx).as_deref(), Some("section:part-1"), "an empty part is selected");

    cx.dispatch_action(crate::workspace::NewSection);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(sections(&workspace, cx), ["chapter-1", "part-1", "chapter-2 in part-1"]);

    select(&workspace, "chapter-1", cx);
    cx.dispatch_action(crate::workspace::MoveTo);
    cx.run_until_parked();
    cx.simulate_input("part 1");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(sections(&workspace, cx), ["part-1", "chapter-2 in part-1", "chapter-1 in part-1"]);

    // The binder nests them, and counts add up.
    let tree = workspace.read_with(cx, |ws, _| binder::items(&ws.project, "", &Default::default(), false));
    let part = &tree[0].children[0];
    assert_eq!(part.id.as_ref(), "section:part-1");
    let inside: Vec<&str> = part.children.iter().map(|c| c.id.as_ref()).collect();
    assert_eq!(inside, ["section:chapter-2", "section:chapter-1"]);
    cx.simulate_keystrokes("ctrl-2");
    cx.simulate_input("One two three.");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let counts = ws.word_counts(cx);
        assert_eq!(counts.by_item.get("section:part-1"), Some(&3));
        assert_eq!(counts.chapter, Some(("Chapter".to_owned(), 3)));
    });
}

#[gpui::test]
fn deleting_a_part_keeps_its_chapters(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    write_structure(
        &root,
        "[[section]]\nlevel = \"part\"\nid = \"one\"\ntitle = \"One\"\n\n\
         [[section]]\nlevel = \"chapter\"\nid = \"chapter-1\"\nin = \"one\"\ntitle = \"C\"\nscenes = [\"untitled-scene\"]\n",
    );
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    assert_eq!(sections(&workspace, cx), ["one", "chapter-1 in one"]);
    cx.simulate_keystrokes("ctrl-1");
    select(&workspace, "one", cx);
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert_eq!(sections(&workspace, cx).len(), 2, "deleted without asking");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(sections(&workspace, cx), ["chapter-1"]);
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.structure.scenes_in(&slug("chapter-1")).count(), 1));
}

#[gpui::test]
fn free_folders_and_documents_in_a_chapter(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-1");
    select(&workspace, "chapter-1", cx);
    cx.dispatch_action(crate::workspace::NewManuscriptFolder);
    cx.run_until_parked();
    cx.simulate_input("Letters");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(sections(&workspace, cx), ["chapter-1", "letters in chapter-1"]);
    cx.dispatch_action(crate::workspace::NewDocument);
    cx.run_until_parked();
    cx.simulate_input("Home");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let project = longhand_core::Project::open(&root).unwrap();
    let item = project.structure.section_of(&slug("home")).unwrap();
    assert_eq!(item.parent, Some(slug("letters")));
    assert_eq!(item.level, slug("document"));
    assert_eq!(item.hint, None);
}

#[gpui::test]
fn a_section_with_missing_parent_is_marked(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let before = workspace.read_with(cx, |ws, _| ws.binder_rows.get().cloned().expect("drawn binder"));
    write_structure(
        &root,
        "[[section]]\nlevel = \"folder\"\nid = \"chapter-1\"\ntitle = \"C\"\n\n\
         [[section]]\nlevel = \"folder\"\nid = \"one\"\nin = \"missing-parent\"\ntitle = \"One\"\n",
    );
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    workspace.read_with(cx, |ws, _| {
        let after = ws.binder_rows.get().expect("redrawn binder");
        assert!(!std::rc::Rc::ptr_eq(&before, after), "refresh must discard stale row labels");
        let marked: Vec<SharedString> = ws.misplaced_sections().into_keys().collect();
        assert_eq!(marked, ["section:one"]);
    });
}

#[gpui::test]
fn the_page_works_from_the_keyboard(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(920.)));
    cx.simulate_keystrokes("ctrl-k ,");
    cx.run_until_parked();
    cx.simulate_input("manuscript fields");
    // Enter moves to the search hit; Enter again opens the unified Schemas page.
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.novel_settings_view()).is_some(), "Enter doesn't close the dialog");
    assert!(cx.debug_bounds("schema-codex").is_some(), "opened the Codex Schemas tree");
    assert!(cx.debug_bounds("schema-codex:character").is_some());
    assert!(cx.debug_bounds("schema-level:folder").is_none());
    assert!(cx.debug_bounds("schema-level:document").is_none());
    assert!(cx.debug_bounds("tree-add-top-level").is_none());
}
