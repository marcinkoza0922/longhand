//! The binder with the pointer: the **+** of its rows, and dragging them.
mod combine;
use std::path::PathBuf;

use gpui::{Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px};
use longhand_core::note::NotePath;
use longhand_core::{Project, Slug};

use super::super::AUTOSAVE_DELAY;
use super::{init, open_with_root as open};
use crate::binder::BinderRef;
use crate::picker::testing::rows;
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

/// Two parts of chapters, characters in groups, and notes in folders.
fn project(dir: &tempfile::TempDir) -> PathBuf {
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let manifest = root.join("longhand.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let levels = "\n[[manuscript.levels]]\nid = \"part\"\nname = \"Part\"\nrequired = true\n\
                  \n[[manuscript.levels]]\nid = \"chapter\"\nname = \"Chapter\"\nrequired = true\n";
    std::fs::write(&manifest, format!("{text}{levels}")).unwrap();
    let mut structure = String::new();
    for (level, id, parent, scenes) in [
        ("part", "one", None, vec![]),
        ("chapter", "alpha", Some("one"), vec!["a1", "a2"]),
        ("chapter", "beta", Some("one"), vec!["b1"]),
        ("part", "two", None, vec![]),
        ("chapter", "gamma", Some("two"), vec!["c1"]),
    ] {
        let parent = parent.map_or_else(String::new, |p| format!("in = \"{p}\"\n"));
        structure += &format!(
            "[[section]]\nlevel = \"{level}\"\nid = \"{id}\"\n{parent}title = \"{id}\"\nscenes = {scenes:?}\n\n"
        );
        for scene in scenes {
            let text = format!("<html><head><template id='longhand'>id: {scene}\ntitle: {scene}\n</template></head><body><p>Text of {scene}.\n</p></body></html>");
            std::fs::write(root.join(format!("manuscript/scenes/{scene}.html")), text).unwrap();
        }
    }
    std::fs::remove_file(root.join("manuscript/scenes/untitled-scene.html")).unwrap();
    std::fs::write(root.join("manuscript/structure.toml"), structure).unwrap();
    let mut project = Project::open(&root).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    project.create_entity(&slug("character-main"), "Mara").unwrap();
    project.create_entity(&slug("character-minor"), "Tobin").unwrap();
    let folder = project.create_note_folder(None, "Act two").unwrap();
    project.create_note(Some(&folder), "Flood", None).unwrap();
    project.create_note(None, "Ideas", None).unwrap();
    root
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_resize(gpui::size(px(1280.), px(1000.)));
    cx.run_until_parked();
    (dir, root, workspace, cx)
}

fn expand(workspace: &Entity<Workspace>, row: &str, cx: &mut VisualTestContext) {
    let row = row.to_owned().into();
    workspace.update(cx, |ws, cx| ws.binder.update(cx, |tree, cx| tree.expand(&row, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn a_row_menu_never_previews_its_document(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    let menu = |cx: &mut VisualTestContext| {
        let at = in_row("scene:a2", 0.5, cx);
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
    };
    menu(cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.open_scene_id(), Some(&slug("a1")));
        assert_eq!(ws.target(cx), Some(BinderRef::Scene(slug("a1"))));
    });
    menu(cx);
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.open_scene_id(), Some(&slug("a2")));
        assert!(ws.is_beside(&BinderRef::Scene(slug("a1"))));
    });
}

#[gpui::test]
fn deleting_from_a_row_menu_confirms_the_clicked_scene(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    let file = root.join("manuscript/scenes/a2.html");
    let at = in_row("scene:a2", 0.5, cx);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    click("menu-item-Delete…", cx);
    assert!(file.exists() && cx.debug_bounds("dialog-0").is_some());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!file.exists());
    ws.read_with(cx, |ws, _| assert_eq!(ws.open_scene_id(), Some(&slug("a1"))));
    click("undo-binder", cx);
    assert!(file.exists());
}

#[gpui::test]
fn leaving_an_inspector_draft_with_the_mouse_targets_the_original_scene(cx: &mut TestAppContext) {
    let (_dir, root, _ws, cx) = setup(cx);
    cx.update(|window, _| window.activate_window());
    cx.simulate_keystrokes("ctrl-alt-i");
    cx.run_until_parked();
    for field in ["inspector-more", "inspector-time"] {
        let at = cx.debug_bounds(field).unwrap().center();
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
    }
    let times = || {
        let project = Project::open(&root).unwrap();
        ["a1", "a2"].map(|id| project.scene(&slug(id)).unwrap().meta().time.clone())
    };
    cx.simulate_input("2025-01-01");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(times(), [None, None], "an incomplete value is still a draft");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert!(times()[0].is_some() && times()[1].is_none());
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("2025-02-02");
    let other = in_row("scene:a2", 0.5, cx);
    cx.simulate_click(other, Modifiers::none());
    cx.run_until_parked();
    let saved = times();
    assert_eq!(saved[0].as_ref().map(|t| crate::story::time_text::format(t, |_| false)).as_deref(), Some("2025-02-02"));
    assert!(saved[1].is_none());
}

/// A place in the row with this binder id, `down` it from 0 to 1.
fn in_row(row: &str, down: f32, cx: &mut VisualTestContext) -> Point<Pixels> {
    let name: &'static str = Box::leak(format!("binder-row-{row}").into_boxed_str());
    let bounds = cx.debug_bounds(name).unwrap_or_else(|| panic!("{row} is drawn"));
    point(bounds.left() + px(60.), bounds.top() + bounds.size.height * down)
}

/// Take row `from` and hold it over `to`, at `down` its height.
fn drag(from: &str, to: &str, down: f32, cx: &mut VisualTestContext) -> Point<Pixels> {
    let (start, end) = (in_row(from, 0.5, cx), in_row(to, down, cx));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(start + point(px(6.), px(0.)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    end
}

fn drag_and_drop(from: &str, to: &str, down: f32, cx: &mut VisualTestContext) {
    let end = drag(from, to, down, cx);
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

/// What shows where the row would land: a line, or a row lit.
fn marks(cx: &mut VisualTestContext) -> (bool, bool) {
    (cx.debug_bounds("binder-drop-line").is_some(), cx.debug_bounds("binder-drop-into").is_some())
}

fn manuscript(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, _| {
        let (levels, structure) = (ws.project.levels(), &ws.project.structure);
        let sections = structure.sections.iter().filter(|s| !s.is_file(levels)).map(|s| {
            let scenes: Vec<&str> = structure.direct_children(Some(&s.id)).into_iter()
                .filter_map(|ix| structure.sections.get(ix)).filter(|c| c.is_file(levels))
                .flat_map(|c| c.scenes.iter().map(Slug::as_str)).collect();
            let parent = s.parent.as_ref().map_or_else(String::new, |p| format!("{p}/"));
            format!("{parent}{}({})", s.id, scenes.join(" "))
        });
        sections.collect::<Vec<_>>().join(" ")
    })
}

const AS_MADE: &str = "one() one/alpha(a1 a2) one/beta(b1) two() two/gamma(c1)";

#[gpui::test]
fn scenes_are_dragged_within_and_between_chapters(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    assert_eq!(manuscript(&workspace, cx), AS_MADE);
    drag_and_drop("scene:a1", "scene:a2", 0.8, cx);
    assert_eq!(manuscript(&workspace, cx), "one() one/alpha(a2 a1) one/beta(b1) two() two/gamma(c1)");
    drag_and_drop("scene:a1", "scene:c1", 0.2, cx);
    assert_eq!(manuscript(&workspace, cx), "one() one/alpha(a2) one/beta(b1) two() two/gamma(a1 c1)");
    drag_and_drop("scene:c1", "section:beta", 0.5, cx);
    assert_eq!(manuscript(&workspace, cx), "one() one/alpha(a2) one/beta(b1 c1) two() two/gamma(a1)");
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().id.as_ref(), "scene:c1", "what moved is selected");
    });
    drag_and_drop("scene:a1", "section:one", 0.5, cx);
    assert_eq!(manuscript(&workspace, cx), "one(a1) one/alpha(a2) one/beta(b1 c1) two() two/gamma()");
}

#[gpui::test]
fn an_unplaced_scene_is_dragged_into_the_manuscript(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| {
        ws.project.place_scene(&slug("b1"), None).unwrap();
        ws.structure_changed(cx);
    });
    cx.run_until_parked();
    drag_and_drop("scene:b1", "scene:a2", 0.2, cx);
    assert_eq!(manuscript(&workspace, cx), "one() one/alpha(a1 b1 a2) one/beta() two() two/gamma(c1)");
}

#[gpui::test]
fn sections_are_dragged_freely_in_the_binder(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    // Into another folder: at its end.
    drag_and_drop("section:alpha", "section:two", 0.5, cx);
    assert_eq!(manuscript(&workspace, cx), "one() one/beta(b1) two() two/gamma(c1) two/alpha(a1 a2)");
    // Before a sibling folder.
    drag_and_drop("section:alpha", "section:beta", 0.2, cx);
    assert_eq!(manuscript(&workspace, cx), AS_MADE);
    // Any folder can also be placed before a top-level folder with its children.
    drag_and_drop("section:two", "section:one", 0.2, cx);
    assert_eq!(manuscript(&workspace, cx), "two() two/gamma(c1) one() one/alpha(a1 a2) one/beta(b1)");
}

#[gpui::test]
fn nothing_shows_where_nothing_would_happen(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    for (from, to, down) in [
        ("scene:a1", "scene:a1", 0.5),          // itself
        ("scene:a1", "scene:a2", 0.2),          // where it is
        ("section:one", "section:alpha", 0.5),  // inside itself
        ("section:gamma", "section:two", 0.5),  // the last in it already
        ("section:alpha", "section:beta", 0.2), // where it is
    ] {
        let end = drag(from, to, down, cx);
        assert_eq!(marks(cx), (false, false), "{from} on {to}");
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(manuscript(&workspace, cx), AS_MADE, "{from} on {to}");
    }
}

#[gpui::test]
fn a_line_or_a_lit_row_shows_the_place_and_escape_cancels(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let end = drag("scene:a1", "scene:b1", 0.8, cx);
    assert_eq!(marks(cx), (true, false));
    let chapter = in_row("section:beta", 0.5, cx);
    cx.simulate_mouse_move(chapter, MouseButton::Left, Modifiers::default());
    assert_eq!(marks(cx), (false, true));
    cx.simulate_mouse_move(point(px(700.), px(300.)), MouseButton::Left, Modifiers::default());
    assert_eq!(marks(cx), (false, false), "out of the binder");
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    assert_eq!(marks(cx), (true, false), "and back");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(marks(cx), (false, false));
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(manuscript(&workspace, cx), AS_MADE);
}

#[gpui::test]
fn a_click_moves_nothing(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let at = in_row("scene:b1", 0.5, cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(at + point(px(1.), px(1.)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(at + point(px(1.), px(1.)), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(manuscript(&workspace, cx), AS_MADE);
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_scene_id(), Some(&slug("b1")), "it opens the scene"));
}

#[gpui::test]
fn with_a_filter_rows_are_only_dropped_into_others(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_keystrokes("ctrl-1 ctrl-f");
    cx.simulate_input("a");
    cx.run_until_parked();
    let end = drag("scene:a1", "scene:a2", 0.8, cx);
    assert_eq!(marks(cx), (false, false));
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    drag_and_drop("scene:a1", "section:gamma", 0.5, cx);
    assert_eq!(manuscript(&workspace, cx), "one() one/alpha(a2) one/beta(b1) two() two/gamma(c1 a1)");
}

#[gpui::test]
fn entries_and_notes_are_dragged_into_types_and_folders(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    click("binder-tab-codex", cx);
    expand(&workspace, "type:character", cx);
    let kind = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.project.entity(&slug("mara")).unwrap().meta().kind.clone())
    };
    // On an entry of a subtype, as on the subtype's own row.
    drag_and_drop("entity:mara", "entity:tobin", 0.5, cx);
    assert_eq!(kind(&workspace, cx), slug("character-minor"));
    drag_and_drop("entity:mara", "type:character-main", 0.5, cx);
    assert_eq!(kind(&workspace, cx), slug("character-main"));
    drag_and_drop("entity:mara", "type:character", 0.5, cx);
    assert_eq!(kind(&workspace, cx), slug("character"));
    drag_and_drop("entity:mara", "type:location", 0.5, cx);
    assert_eq!(kind(&workspace, cx), slug("location"));

    click("binder-tab-notes", cx);
    drag_and_drop("note:Ideas.md", "note-folder:Act two", 0.5, cx);
    assert!(root.join("notes/Act two/Ideas.md").is_file());
    expand(&workspace, "note-folder:Act two", cx);
    drag_and_drop("note:Act two/Flood.md", "group:notes", 0.5, cx);
    assert!(root.join("notes/Flood.md").is_file());
}

#[gpui::test]
fn resting_on_a_folded_row_opens_it(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    click("binder-tab-notes", cx);
    let shown = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        let row = BinderRef::Note(NotePath::new("Act two/Flood.md").unwrap()).id();
        workspace.read_with(cx, |ws, cx| ws.binder.read(cx).index_of(&row).is_some())
    };
    drag("note:Ideas.md", "note-folder:Act two", 0.5, cx);
    assert!(!shown(&workspace, cx), "not at once");
    cx.executor().advance_clock(AUTOSAVE_DELAY.max(std::time::Duration::from_secs(1)));
    cx.run_until_parked();
    assert!(shown(&workspace, cx));
}

#[gpui::test]
fn the_list_scrolls_near_its_edges(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_resize(gpui::size(px(1280.), px(330.)));
    cx.run_until_parked();
    let scrolled = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.binder.read(cx).scroll_handle().0.borrow().base_handle.offset().y)
    };
    let before = scrolled(&workspace, cx);
    let list = cx.debug_bounds("binder-rows").unwrap();
    drag("scene:a1", "scene:a2", 0.5, cx);
    cx.simulate_mouse_move(point(px(80.), list.bottom() - px(5.)), MouseButton::Left, Modifiers::default());
    for _ in 0..200 {
        cx.executor().advance_clock(std::time::Duration::from_millis(16));
        cx.run_until_parked();
    }
    assert!(scrolled(&workspace, cx) < before - px(50.), "{:?}", scrolled(&workspace, cx));
}

/// Click the **+** of a row, whatever is selected.
fn add_to(row: &str, cx: &mut VisualTestContext) {
    let name: &'static str = Box::leak(format!("binder-add-{row}").into_boxed_str());
    // It shows with the pointer on the row.
    let over = in_row(row, 0.5, cx);
    cx.simulate_mouse_move(over, None, Modifiers::default());
    cx.run_until_parked();
    let at = cx.debug_bounds(name).unwrap_or_else(|| panic!("{row} has a +")).center();
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn the_plus_of_a_row_adds_to_that_row(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    // Every manuscript folder offers plain documents and folders.
    add_to("section:beta", cx); click("menu-item-New document…", cx); cx.simulate_keystrokes("enter"); cx.run_until_parked();
    assert_eq!(manuscript(&workspace, cx), "one() one/alpha(a1 a2) one/beta(b1 untitled-scene) two() two/gamma(c1)");
    add_to("section:one", cx); click("menu-item-New folder…", cx); answer("Chapter 4", cx);
    let made = "one() one/alpha(a1 a2) one/beta(b1 untitled-scene) one/chapter-4() two() two/gamma(c1)";
    assert_eq!(manuscript(&workspace, cx), made);

    // A subtype of a type: an entry in it.
    click("binder-tab-codex", cx);
    expand(&workspace, "type:character", cx);
    add_to("type:character-minor", cx);
    answer("Hale", cx);
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.project.entity(&slug("hale")).unwrap().meta().kind, slug("character-minor"));
    });

    // A folder: a menu, since there is a choice.
    click("binder-tab-notes", cx);
    add_to("note-folder:Act two", cx);
    cx.simulate_keystrokes("down enter"); cx.run_until_parked();
    answer("Storm", cx);
    assert!(root.join("notes/Act two/Storm.md").is_file());
}

#[gpui::test]
fn rows_that_hold_nothing_have_no_plus(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    for name in ["binder-add-scene:a1", "binder-add-note:Ideas.md"] {
        assert!(cx.debug_bounds(name).is_none(), "{name}");
    }
    assert!(cx.debug_bounds("binder-add").is_none(), "only rows have a +");
    for name in ["binder-title", "binder-novel-settings", "binder-hide"] {
        assert!(cx.debug_bounds(name).is_some(), "{name}");
    }
}

fn answer(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(text); cx.simulate_keystrokes("enter"); cx.run_until_parked();
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let at = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}")).center();
    cx.simulate_click(at, Modifiers::none()); cx.run_until_parked();
}

fn check_entry(ws: &Entity<Workspace>, id: &str, kind: &str, cx: &mut VisualTestContext) {
    ws.update_in(cx, |ws, window, cx| {
        let id = slug(id);
        let meta = ws.project.entity(&id).unwrap_or_else(|| panic!("missing {id}, {:?}", ws.notice)).meta();
        assert_eq!(meta.kind, slug(kind));
        assert_eq!(ws.pane.target(), Some(&BinderRef::Entity(id)));
        assert!(ws.prose_editor(cx).unwrap().read(cx).text_focused(window, cx));
    });
}

#[gpui::test]
fn codex_plus_offers_all_types_and_calendar_whatever_is_open(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    click("binder-tab-codex", cx);
    expand(&ws, "type:character", cx);
    add_to("type:character-minor", cx);
    answer("Fox", cx);
    add_to("group:codex", cx);
    let choices = rows(cx);
    assert!(choices.contains(&"Concept".into()) && choices.contains(&"Calendar".into()), "{choices:?}");
    assert!(cx.debug_bounds("picker-create").is_some());
    assert!(cx.debug_bounds("kbd:Ctrl+N").is_some());
    answer("Concept", cx);
    answer("The Tide", cx);
    check_entry(&ws, "the-tide", "concept", cx);

    add_to("group:codex", cx);
    assert_eq!(rows(cx).first().unwrap(), "Concept");
    cx.simulate_input("Loc");
    cx.run_until_parked();
    let filtered = rows(cx);
    click("picker-create", cx);
    cx.simulate_input("Abandoned");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(rows(cx), filtered);
    assert!(!root.join("codex/types/abandoned.toml").exists());
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    answer("Ship", cx);
    answer("The Gull", cx);
    check_entry(&ws, "the-gull", "concept-ship", cx);

    add_to("group:codex", cx);
    assert_eq!(rows(cx).get(..2), Some(&["Concept".to_owned(), "Concept › Ship".to_owned()][..]));
    answer("Calendar", cx);
    cx.simulate_keystrokes("enter"); cx.run_until_parked();
    answer("Tide Reckoning", cx);
    assert!(root.join("codex/calendars/tide-reckoning.toml").is_file());
    ws.update_in(cx, |ws, window, cx| {
        let open = ws.pane.open.as_ref().unwrap();
        assert_eq!(open.target, BinderRef::Calendar(slug("tide-reckoning")));
        let crate::workspace::Doc::Calendar(editor) = &open.doc else { panic!("no calendar editor") };
        assert!(editor.read(cx).is_focused(window, cx));
        assert!(ws.binder.read(cx).index_of(&crate::binder::CALENDARS.id()).is_some());
    });
}

#[gpui::test]
fn codex_context_menu_starts_the_same_picker_in_a_blank_novel(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = super::setup_with_root(cx);
    click("binder-tab-codex", cx);
    let at = in_row("group:codex", 0.5, cx);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("menu-item-New type…").is_none() && cx.debug_bounds("menu-item-New calendar…").is_none());
    assert!(cx.debug_bounds("menu-item-Show empty types").is_some());
    click("menu-item-New entry…", cx);
    assert_eq!(rows(cx), [
        "Character", "Character › Main", "Character › Minor", "Character › Supporting",
        "Concept", "Creature", "Culture", "Event", "Faction", "Institution", "Item",
        "Language", "Location", "Magic", "Plant", "Polity", "Race", "Technology", "Vehicle", "Calendar",
    ]);
    click("picker-create", cx);
    for (a, b, slug) in [("Spell", "The Fog", "the-fog"), ("Boat", "Ferry", "ferry")] {
        if slug == "ferry" { add_to("group:codex", cx); }
        answer(a, cx);
        answer(b, cx);
        check_entry(&ws, slug, &format!("concept-{}", a.to_lowercase()), cx);
    }
}
