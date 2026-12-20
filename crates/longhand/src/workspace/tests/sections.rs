//! The manuscript's levels in the workspace: sections inside sections in
//! the binder, making, moving and deleting them, and changing the levels in
//! Project settings.

use std::fs;
use std::path::Path;

use gpui::{Entity, SharedString, TestAppContext, VisualTestContext};
use longhand_core::Slug;
use longhand_core::structure::schema::LevelChange;

use super::{head_summary, setup_with_root};
use crate::binder::{self, BinderRef};
use crate::settings::SettingsView;
use crate::settings::registry::{self, Scope};
use crate::workspace::Workspace;

const LEVEL: &str = "manuscript.level";

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

/// The manuscript's container sections as `id` or `id in parent`, in order.
fn sections(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.read_with(cx, |ws, _| {
        let levels = ws.project.levels();
        let sections = ws.project.structure.sections.iter().filter(|s| !levels.is_leaf(&s.level));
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

/// Project settings at the Schemas page.
fn manuscript_page(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<SettingsView> {
    cx.simulate_keystrokes("ctrl-k ,");
    cx.run_until_parked();
    let view = workspace.read_with(cx, |ws, _| ws.novel_settings_view()).expect("Project settings are open");
    view.update_in(cx, |view, window, cx| view.show_page("Schemas", window, cx));
    cx.run_until_parked();
    view
}

fn change(view: &Entity<SettingsView>, change: LevelChange, cx: &mut VisualTestContext) {
    let setting = registry::find(Scope::Novel, LEVEL).unwrap();
    view.update_in(cx, |view, window, cx| view.change_levels(setting, change, window, cx));
    cx.run_until_parked();
}

fn level_names(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.read_with(cx, |ws, _| ws.project.levels().iter().map(|l| l.name.clone()).collect())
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

    // A new scene in an empty part needs a chapter there, and gets one.
    cx.simulate_keystrokes("ctrl-n");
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
fn renaming_and_options_change_the_levels(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let view = manuscript_page(&workspace, cx);
    view.read_with(cx, |view, _| assert_eq!(view.visible().first().map(|s| s.key), Some(LEVEL)));

    // Renaming Part to Act applies at once and derives the new ID.
    change(&view, LevelChange::Rename { level: slug("part"), name: "Act".into() }, cx);
    assert_eq!(level_names(&workspace, cx), ["Act", "Chapter", "Scene"]);
    let saved = fs::read_to_string(root.join("longhand.toml")).unwrap();
    assert!(saved.contains("name = \"Act\""), "{saved}");

    // The menus name the primary chapter level.
    change(&view, LevelChange::Rename { level: slug("chapter"), name: "Sequence".into() }, cx);
    cx.update(|_, cx| assert_eq!(crate::commands::new_section(cx).as_ref(), "New sequence"));

    // A duplicate sibling name is refused, in the row.
    change(&view, LevelChange::Add { parent: None, name: "act".into() }, cx);
    view.read_with(cx, |view, _| {
        let error = view.error(LEVEL).expect("refused").to_string();
        assert!(error.contains("already a level"), "{error}");
    });
    assert_eq!(level_names(&workspace, cx), ["Act", "Sequence", "Scene"]);
}

#[gpui::test]
fn a_change_to_the_sections_asks_and_is_one_commit(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let view = manuscript_page(&workspace, cx);

    // Marking Part as Manuscript wraps Chapter 1 into Part 1 (asks first).
    change(&view, LevelChange::Manuscript { level: slug("part"), on: true }, cx);
    assert_eq!(sections(&workspace, cx).len(), 1, "changed without asking");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!workspace.read_with(cx, |ws, _| ws.project.levels().has_manuscripts()), "cancelled");

    change(&view, LevelChange::Manuscript { level: slug("part"), on: true }, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.project.levels().has_manuscripts()));
    assert_eq!(sections(&workspace, cx), ["part-1", "chapter-1 in part-1"]);
    assert_eq!(head_summary(&root), "Changed the manuscript's levels to Part › Chapter › Scene");
    // The commit before it does not have part-1 yet.
    let repo = gix::open(&root).unwrap();
    let head = repo.head_commit().unwrap();
    let before = head.parent_ids().next().unwrap().object().unwrap().into_commit();
    let entry = before.tree().unwrap().lookup_entry_by_path("manuscript/structure.toml").unwrap().unwrap();
    assert!(!String::from_utf8_lossy(&entry.object().unwrap().data).contains("part-1"));
}

#[gpui::test]
fn the_name_field_renames_its_level(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(920.)));
    let view = manuscript_page(&workspace, cx);
    let bounds = cx.debug_bounds("schema-level:part").expect("part row in schema tree").center();
    cx.simulate_mouse_down(bounds, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.simulate_mouse_up(bounds, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.run_until_parked();
    // Level above/below and Replace buttons are gone.
    assert!(cx.debug_bounds("level-add-above").is_none());
    assert!(cx.debug_bounds("level-add-below").is_none());
    assert!(cx.debug_bounds("level-replace").is_none());
    change(&view, LevelChange::Rename { level: slug("part"), name: "Book".into() }, cx);
    assert_eq!(level_names(&workspace, cx), ["Book", "Chapter", "Scene"]);
}

#[gpui::test]
fn a_section_where_the_levels_dont_allow_it_is_marked(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let before = workspace.read_with(cx, |ws, _| ws.binder_rows.get().cloned().expect("drawn binder"));
    write_structure(
        &root,
        "[[section]]\nlevel = \"chapter\"\nid = \"chapter-1\"\ntitle = \"C\"\nscenes = [\"untitled-scene\"]\n\n\
         [[section]]\nlevel = \"part\"\nid = \"one\"\nin = \"chapter-1\"\ntitle = \"One\"\n",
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
    cx.simulate_input("levels");
    // Enter moves to the search hit; Enter again opens the unified Schemas page.
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.novel_settings_view()).is_some(), "Enter doesn't close the dialog");
    assert!(cx.debug_bounds("schema-level:part").is_some(), "opened the unified Schemas tree");

    // Add a new empty leaf level from the tree's + button, then delete it.
    let add = cx.debug_bounds("tree-add-top-level").unwrap().center();
    cx.simulate_mouse_down(add, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.simulate_mouse_up(add, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_input("Appendix");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(level_names(&workspace, cx), ["Part", "Chapter", "Scene", "Appendix"]);

    let delete = cx.debug_bounds("level-delete").unwrap().center();
    cx.simulate_mouse_down(delete, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.simulate_mouse_up(delete, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(level_names(&workspace, cx), ["Part", "Chapter", "Scene"]);
    assert!(workspace.read_with(cx, |ws, _| ws.novel_settings_view()).is_some(), "the settings stay open");
}
