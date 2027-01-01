//! Find and Replace in Project end to end: searching as you type over the
//! files and the open scene's unsaved text, the Search tab's keys, opening
//! a match, replacing one match (undoable) and every match (one commit,
//! annotations of closed scenes moved).

mod safety;

use std::fs;
use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use longhand_core::search::Scope;
use longhand_core::{Project, Slug};

use super::{head_summary, init, open_with_root as open};
use crate::bottom_panel::Tab;
use crate::search_panel::{SEARCH_DELAY, SearchPanel};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

const DOCKSIDE: &str = "Calder came in. CALDER! said the harbourmaster.";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with the open scene (empty, typed into by the tests) and
/// `dockside` after it, which has a comment on "the harbourmaster".
fn project(dir: &tempfile::TempDir) -> PathBuf {
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let dockside = project.append_document(&chapter, "Dockside").unwrap();
    project.save_document_prose(&dockside, DOCKSIDE).unwrap();
    let mut set = project.annotations(&dockside);
    let start = DOCKSIDE.find("the harbourmaster").unwrap();
    set.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(start..start + "the harbourmaster".len()), DOCKSIDE);
    project.set_annotations(&dockside, set).unwrap();
    project.root().to_path_buf()
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

/// Let the search that typing scheduled run.
fn settle(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(SEARCH_DELAY * 2);
    cx.run_until_parked();
}

fn panel(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<SearchPanel> {
    workspace.read_with(cx, |ws, _| ws.search.panel.clone())
}

fn summary(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    let panel = panel(workspace, cx);
    cx.read(|cx| panel.read(cx).summary(cx))
}

/// The open scene's id, its text and its selection.
fn open_document(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> (String, String, std::ops::Range<usize>) {
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.document_editor().unwrap().read(cx);
        (ws.open_document_id().unwrap().to_string(), editor.text(cx), editor.selection(cx))
    })
}

/// Type into the open scene, then Find in Project for `query`.
fn find(workspace: &Entity<Workspace>, prose: &str, query: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(prose);
    cx.run_until_parked();
    run(cx, "ctrl-shift-f");
    let panel = panel(workspace, cx);
    cx.update(|window, cx| panel.update(cx, |p, cx| p.set_query(query, window, cx)));
    settle(cx);
}

#[gpui::test]
fn searching_as_you_type_finds_unsaved_text(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input("Calder waited.");
    cx.run_until_parked();

    // Ctrl+Shift+F with the cursor on "waited": the Search tab, with the
    // word in its field and the keyboard there.
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.document_editor().unwrap().clone();
        editor.update(cx, |e, cx| e.set_cursor(9, window, cx));
    });
    run(cx, "ctrl-shift-f");
    settle(cx);
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.show_bottom_panel);
        assert_eq!(ws.bottom_panel.read(cx).tab(), Tab::Search);
    });
    let panel = panel(&workspace, cx);
    assert_eq!(cx.read(|cx| panel.read(cx).query_text(cx)), "waited");
    assert_eq!(summary(&workspace, cx), "1 match in 1 scene", "the unsaved text is searched");

    // Typing replaces the selected word; single-key bindings of the panel
    // (`s`, `d`) don't take the letters.
    run(cx, "c a l d e r s");
    run(cx, "backspace");
    assert_eq!(cx.read(|cx| panel.read(cx).query_text(cx)), "calder");
    settle(cx);
    assert_eq!(summary(&workspace, cx), "3 matches in 2 scenes", "case ignored");
    run(cx, "alt-c");
    settle(cx);
    assert_eq!(summary(&workspace, cx), "No matches", "Match case");
    run(cx, "alt-c");

    // Scopes and an invalid regular expression.
    workspace.update(cx, |ws, cx| ws.search.panel.update(cx, |p, cx| p.set_scope(Scope::Codex, cx)));
    settle(cx);
    assert_eq!(summary(&workspace, cx), "No matches");
    workspace.update(cx, |ws, cx| ws.search.panel.update(cx, |p, cx| p.set_scope(Scope::Manuscript, cx)));
    run(cx, "alt-r");
    cx.update(|window, cx| panel.update(cx, |p, cx| p.set_query("(calder", window, cx)));
    settle(cx);
    assert!(summary(&workspace, cx).starts_with("not a valid regular expression"), "{}", summary(&workspace, cx));
}

#[gpui::test]
fn enter_opens_the_match_and_f4_goes_on(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    find(&workspace, "Calder waited.", "calder", cx);

    // Down, Enter in the field: Dockside opens at its first match, and the
    // keyboard stays in the panel.
    run(cx, "down");
    run(cx, "enter");
    assert_eq!(open_document(&workspace, cx), ("dockside".into(), DOCKSIDE.into(), 0..6));
    run(cx, "down");
    run(cx, "enter");
    assert_eq!(open_document(&workspace, cx).2, 16..22, "the keyboard stayed in the results");

    // F4 from the editor wraps around to the first match.
    run(cx, "escape");
    run(cx, "f4");
    assert_eq!(open_document(&workspace, cx), ("untitled-scene".into(), "Calder waited.".into(), 0..6));
    run(cx, "shift-f4");
    assert_eq!(open_document(&workspace, cx).0, "dockside");
}

#[gpui::test]
fn replacing_one_match_in_the_open_scene_is_undoable(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    find(&workspace, "Calder waited. calder slept.", "calder", cx);
    let panel = panel(&workspace, cx);
    cx.update(|window, cx| panel.update(cx, |p, cx| p.set_replacement("kader", window, cx)));
    // Into the replacement field; Enter replaces the selected match, in
    // its case, and selects the next.
    workspace.update_in(cx, |ws, window, cx| {
        ws.search.panel.update(cx, |p, cx| {
            p.set_show_replace(true, cx);
            p.focus_replace(window, cx);
        });
    });
    cx.run_until_parked();
    run(cx, "enter");
    settle(cx);
    assert_eq!(open_document(&workspace, cx).1, "Kader waited. calder slept.");
    let selected = cx.read(|cx| panel.read(cx).selected().map(|(i, d, h)| (i, d.title.clone(), h.range.clone())));
    assert_eq!(selected, Some((0, "Untitled scene".into(), 14..20)), "the next match");
    run(cx, "enter");
    settle(cx);
    assert_eq!(open_document(&workspace, cx).1, "Kader waited. kader slept.");

    run(cx, "escape");
    run(cx, "ctrl-z");
    assert_eq!(open_document(&workspace, cx).1, "Kader waited. calder slept.", "one step undone");
}

#[gpui::test]
fn replace_all_asks_then_makes_one_commit(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    find(&workspace, "Calder waited.", "calder", cx);
    let panel = panel(&workspace, cx);
    cx.update(|window, cx| panel.update(cx, |p, cx| p.set_replacement("Kaderly", window, cx)));

    panel.update(cx, |p, cx| p.set_show_replace(true, cx));
    run(cx, "ctrl-alt-enter");
    assert!(cx.update(gpui_kit::component::WindowExt::has_active_dialog), "asks first");
    run(cx, "escape");
    assert!(!cx.update(gpui_kit::component::WindowExt::has_active_dialog));
    assert_eq!(open_document(&workspace, cx).1, "Calder waited.", "nothing replaced when cancelled");

    workspace.update_in(cx, |ws, window, cx| ws.replace_all(window, cx));
    cx.run_until_parked();
    settle(cx);
    assert_eq!(open_document(&workspace, cx).1, "Kaderly waited.", "the open scene, through its editor");
    let dockside = fs::read_to_string(root.join("manuscript/scenes/dockside.html")).unwrap();
    assert!(dockside.contains("Kaderly came in. KADERLY! said the harbourmaster.</p>"), "{dockside}");
    assert_eq!(head_summary(&root), "Replace “calder” with “Kaderly”: 3 in 2 scenes");
    assert_eq!(summary(&workspace, cx), "No matches");

    // The closed scene's comment moved with the text.
    let project = Project::open(&root).unwrap();
    let prose = project.document(&slug("dockside")).unwrap().prose().to_owned();
    let quotes: Vec<&str> =
        project.annotations(&slug("dockside")).iter().map(|(_, r)| &prose[r.unwrap().clone()]).collect();
    assert_eq!(quotes, ["the harbourmaster"]);

    // The open scene's replacement is one step to undo.
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.document_editor().unwrap().clone();
        editor.update(cx, |e, cx| e.focus(window, cx));
    });
    run(cx, "ctrl-z");
    assert_eq!(open_document(&workspace, cx).1, "Calder waited.");
}

#[gpui::test]
fn replacing_in_the_open_entity_sheet(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let mut project = Project::open(&root).unwrap();
    let mara = project.create_entity(&slug("character"), "Mara Calder").unwrap();
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.aliases = vec!["Calder".into()];
    project.save_entity(meta, "Calder runs the harbour.").unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace
        .update_in(cx, |ws, window, cx| ws.open_item(crate::binder::BinderRef::Entity(mara.clone()), true, window, cx));
    cx.run_until_parked();

    find(&workspace, "", "calder", cx);
    workspace.update(cx, |ws, cx| ws.search.panel.update(cx, |p, cx| p.set_scope(Scope::Codex, cx)));
    settle(cx);
    assert_eq!(summary(&workspace, cx), "4 matches in 1 document", "name, last name, alias and prose");
    let panel = panel(&workspace, cx);
    cx.update(|window, cx| panel.update(cx, |p, cx| p.set_replacement("Kader", window, cx)));
    workspace.update_in(cx, |ws, window, cx| ws.replace_all(window, cx));
    cx.run_until_parked();
    settle(cx);

    let project = Project::open(&root).unwrap();
    let entity = project.entity(&mara).unwrap();
    assert_eq!((entity.meta().name.as_str(), entity.meta().aliases.clone()), ("Mara Kader", vec!["Kader".to_owned()]));
    assert_eq!(entity.prose().trim(), "Kader runs the harbour.");
    let shown = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).text(cx));
    assert_eq!(shown, "Kader runs the harbour.", "the open sheet shows it");
    assert_eq!(head_summary(&root), "Replace “calder” with “Kader”: 4 in 1 document");
}

#[gpui::test]
fn the_search_panel_keeps_its_keys(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let prose = "The ship. The quay.";
    cx.simulate_input(prose);
    cx.run_until_parked();
    run(cx, "ctrl-f");
    let focused = cx.update(|window, cx| workspace.read(cx).document_editor().unwrap().read(cx).text_focused(window, cx));
    assert!(!focused, "focus left the prose");
    cx.simulate_input("quay");
    settle(cx);
    let search = panel(&workspace, cx);
    assert_eq!(cx.read(|cx| search.read(cx).query_text(cx)), "quay");
    run(cx, "home end enter tab");
    assert_eq!(open_document(&workspace, cx).1, prose, "the text is untouched");
}

#[gpui::test]
fn ctrl_f_searches_current_file_only_and_replace_toggles_bar(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input("Calder waited.");
    cx.run_until_parked();

    // Ctrl+F opens the bottom Search bar scoped to the current file, find-only.
    run(cx, "ctrl-f");
    let panel = panel(&workspace, cx);
    cx.update(|window, cx| panel.update(cx, |p, cx| p.set_query("calder", window, cx)));
    settle(cx);
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.show_bottom_panel);
        assert_eq!(ws.bottom_panel.read(cx).tab(), Tab::Search);
        let p = ws.search.panel.read(cx);
        assert!(!p.entire_project());
        assert!(!p.show_replace());
    });
    assert_eq!(summary(&workspace, cx), "1 match in 1 scene", "only the open file");

    // Enabling Entire project searches both scenes.
    cx.update(|window, cx| panel.update(cx, |p, cx| p.set_entire_project(true, window, cx)));
    settle(cx);
    assert_eq!(summary(&workspace, cx), "3 matches in 2 scenes");

    // Enabling Replace unhides the replacement field.
    cx.update(|_, cx| panel.update(cx, |p, cx| p.set_show_replace(true, cx)));
    assert!(cx.read(|cx| panel.read(cx).show_replace()));
}

#[gpui::test]
fn replace_all_renames_scenes_sections_notes_and_note_folders(cx: &mut TestAppContext) {
    use longhand_core::search::SearchIn;
    let (_dir, root, workspace, cx) = setup(cx);
    fs::create_dir_all(root.join("notes/Calder Notes")).unwrap();
    fs::write(root.join("notes/Calder Notes/Calder log.md"), "Met Calder.").unwrap();
    workspace.update(cx, |ws, cx| {
        ws.project.refresh();
        let chapter = ws.project.structure.sections[0].id.clone();
        ws.project.rename_section(&chapter, "Calder Arrives").unwrap();
        ws.project.rename_document(&slug("dockside"), "Calder Dockside").unwrap();
        ws.search.panel.update(cx, |p, cx| p.set_areas(SearchIn::ALL, cx));
    });
    find(&workspace, "", "Calder", cx);
    let panel = panel(&workspace, cx);
    cx.update(|window, cx| panel.update(cx, |p, cx| p.set_replacement("Kader", window, cx)));
    workspace.update_in(cx, |ws, window, cx| ws.replace_all(window, cx));
    cx.run_until_parked();
    settle(cx);

    let project = Project::open(&root).unwrap();
    assert_eq!(project.structure.sections[0].title, "Kader Arrives");
    assert_eq!(project.document(&slug("dockside")).unwrap().meta().title, "Kader Dockside");
    assert!(root.join("notes/Kader Notes/Kader log.md").exists());
    assert!(!root.join("notes/Calder Notes").exists());
    assert_eq!(fs::read_to_string(root.join("notes/Kader Notes/Kader log.md")).unwrap(), "Met Kader.");
}

#[gpui::test]
fn responsive_search_keeps_replace_and_a_result_at_minimum_height(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, point, px, size};
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_resize(size(px(900.), px(640.)));
    run(cx, "ctrl-alt-i");
    find(&workspace, "Calder waited.", "calder", cx);
    let panel = panel(&workspace, cx);
    let y = cx.debug_bounds("desk-left").unwrap().bottom();
    let start = point(px(440.), y);
    let end = point(px(440.), y + px(180.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    panel.update_in(cx, |p, window, cx| {
        p.set_entire_project(true, window, cx);
        p.set_show_replace(true, cx);
    });
    settle(cx);
    panel.update_in(cx, |p, window, cx| p.focus_query(window, cx));
    cx.run_until_parked();
    let fields = cx.debug_bounds("search-fields").unwrap();
    assert!(!fields.contains(&cx.debug_bounds("search-replace").unwrap().center()));
    for _ in 0..12 {
        run(cx, "tab");
        if fields.contains(&cx.debug_bounds("search-replace").unwrap().center()) {
            break;
        }
    }
    let results = cx.debug_bounds("search-results").unwrap();
    assert!(results.bottom() - fields.top() <= px(91.), "{fields:?} {results:?}");
    let action = cx.debug_bounds("search-replace").unwrap();
    assert!(fields.contains(&action.center()), "{action:?} in {fields:?}");
    assert!(results.size.height >= px(24.));
    assert!(cx.debug_bounds("bottom-tab-search").unwrap().bottom() <= fields.top());
    panel.update_in(cx, |p, window, cx| p.focus_replace(window, cx));
    cx.run_until_parked();
    cx.simulate_input("river");
    run(cx, "enter");
    settle(cx);
    assert_eq!(open_document(&workspace, cx).1, "River waited.");
    run(cx, "escape f4");
    assert_eq!(open_document(&workspace, cx).0, "dockside");
    panel.update_in(cx, |p, window, cx| p.set_query("no such text", window, cx));
    settle(cx);
    assert_eq!(summary(&workspace, cx), "No matches");
}
