//! The Codex in the workspace: entity sheets, Codex actions, the
//! inspector's data.

use std::fs;
use std::path::PathBuf;

use gpui::{Entity, Focusable as _, TestAppContext, VisualTestContext};
use longhand_core::{Project, Slug};

use super::super::AUTOSAVE_DELAY;
use super::{head_summary, init, open_with_root as open};
use crate::binder::BinderRef;
use crate::inspector::InspectorEvent;
use crate::ui_state::UiStateStore;
use crate::workspace::{Doc, ToggleEmptyTypes, Workspace};

const SCENE: &str = "manuscript/scenes/untitled-scene.html";
const MARA: &str = "codex/characters/mara-voss.md";

mod feedback;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with Mara (agent-generated), a location, and a scene that
/// mentions both.
fn codex_project(dir: &tempfile::TempDir) -> PathBuf {
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::create_dir_all(root.join("codex/locations")).unwrap();
    fs::write(
        root.join(MARA),
        "---\nid: mara-voss\ntype: character\nname: Mara Voss\naliases: [Mara]\nprovenance: agent\n---\n\nA smuggler's daughter.\n",
    )
    .unwrap();
    fs::write(
        root.join("codex/characters/tobin.md"),
        "---\nid: tobin\ntype: character\nname: Tobin\nprovenance: human\n---\n\n",
    )
    .unwrap();
    fs::write(
        root.join("codex/locations/dockside.md"),
        "---\nid: dockside\ntype: location\nname: Dockside\n---\n\nDockside, where Mara grew up.\n",
    )
    .unwrap();
    fs::write(
        root.join(SCENE),
        "<html><head><template id='longhand'>id: untitled-scene\ntitle: Untitled scene\npov: mara-voss\n</template></head><body><p>Mara walked to Dockside. Mara's hands were cold.\n</p></body></html>",
    )
    .unwrap();
    root
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = codex_project(&dir);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn open_target(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<BinderRef> {
    workspace.read_with(cx, |ws, _| ws.pane.open.as_ref().map(|open| open.target.clone()))
}

/// Select an item in the binder, with focus in the binder as when the
/// writer moves there.
fn select(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("ctrl-1");
    workspace.update(cx, |ws, cx| ws.select_in_binder(&item, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn selecting_an_entity_in_the_binder_opens_its_sheet(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    select(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("mara-voss"))));
    workspace.read_with(cx, |ws, cx| {
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!("not a sheet") };
        assert_eq!(sheet.read(cx).prose(cx), "A smuggler's daughter.\n");
    });

    // Entity types open with Enter, not on selection.
    select(&workspace, BinderRef::EntityType(slug("character")), cx);
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("mara-voss"))));
    cx.simulate_keystrokes("ctrl-1 enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("add-field-codex:character").is_some());
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("mara-voss"))));
}

#[gpui::test]
fn new_entity_asks_for_a_name_and_opens_the_sheet(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    // The type comes from the selection.
    select(&workspace, BinderRef::EntityType(slug("character")), cx);
    cx.simulate_keystrokes("ctrl-alt-e");
    cx.run_until_parked();
    cx.simulate_input("Lira Hale");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let text = fs::read_to_string(root.join("codex/characters/lira-hale.md")).unwrap();
    assert!(text.contains("name: Lira Hale"), "{text}");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("lira-hale"))));
    workspace.read_with(cx, |ws, _| assert!(ws.notice.is_none(), "{:?}", ws.notice));

    // Without a type to go by, a picker asks for one first.
    workspace.update_in(cx, |ws, window, cx| ws.open_document(slug("untitled-scene"), true, window, cx));
    select(&workspace, BinderRef::Document(slug("untitled-scene")), cx);
    cx.simulate_keystrokes("ctrl-alt-e");
    cx.run_until_parked();
    cx.simulate_input("Locat");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("Saint Aldric");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(root.join("codex/locations/saint-aldric.md").is_file());
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("saint-aldric"))));
}

#[gpui::test]
fn the_open_entity_is_restored(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = codex_project(&dir);
    let state = dir.path().join("state/ui.toml");
    {
        let (workspace, cx) = open(cx, &root, UiStateStore::at(state.clone()));
        workspace.update_in(cx, |ws, window, cx| ws.go_to(BinderRef::Entity(slug("tobin")), false, window, cx));
        workspace.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let (workspace, cx) = open(cx, &root, UiStateStore::at(state));
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("tobin"))));
}

#[gpui::test]
fn inspector_data_for_scenes_and_entities(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.read_with(cx, |ws, cx| {
        let scene = ws.document_info(&slug("untitled-scene"), cx).unwrap();
        assert_eq!(scene.mentions, vec![(slug("mara-voss"), 2), (slug("dockside"), 1)]);

        let mara = ws.entity_info(&slug("mara-voss"));
        assert_eq!(mara.mentioned_in, vec![(slug("untitled-scene"), "Untitled scene".to_owned(), 2)]);
        assert_eq!(
            mara.referenced_by,
            vec![(BinderRef::Document(slug("untitled-scene")), "POV of Untitled scene".to_owned(), String::new())]
        );
    });
}

#[gpui::test]
fn inspector_edits_scene_metadata(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let mut meta = workspace.read_with(cx, |ws, _| ws.project.document(&slug("untitled-scene")).unwrap().meta().clone());
    meta.title = "Arrival".into();
    meta.pov = Some(slug("tobin"));
    let inspector = workspace.read_with(cx, |ws, _| ws.inspector.clone());
    inspector.update(cx, |_, cx| cx.emit(InspectorEvent::DocumentMetaChanged(meta)));
    cx.run_until_parked();
    assert!(!fs::read_to_string(root.join(SCENE)).unwrap().contains("Arrival"), "written after a pause");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let text = fs::read_to_string(root.join(SCENE)).unwrap();
    assert!(text.contains("title: Arrival") && text.contains("pov: tobin"), "{text}");
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.document(&slug("untitled-scene")).unwrap().prose(), "Mara walked to Dockside. Mara's hands were cold.\n");
    workspace.read_with(cx, |ws, cx| {
        let label = ws.binder.read(cx).selected_item().map(|i| i.label.clone());
        assert_eq!(label.as_deref(), Some("Arrival"));
    });

    // Opening something from the inspector.
    inspector.update(cx, |_, cx| cx.emit(InspectorEvent::Open(BinderRef::Entity(slug("dockside")))));
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("dockside"))));
}

#[gpui::test]
fn changing_an_entity_id_updates_references(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    select(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    cx.simulate_keystrokes("shift-f2");
    cx.run_until_parked();
    cx.simulate_input("mara");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.notice.is_none(), "{:?}", ws.notice));
    assert!(!root.join(MARA).exists());
    assert!(root.join("codex/characters/mara.md").is_file());
    let scene = fs::read_to_string(root.join(SCENE)).unwrap();
    assert!(scene.contains("pov: mara\n"), "{scene}");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("mara"))));
}

#[gpui::test]
fn marking_an_entity_reviewed(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    select(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    cx.simulate_keystrokes("ctrl-alt-enter");
    cx.run_until_parked();
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(text.contains("provenance: confirmed"), "{text}");
    workspace.read_with(cx, |ws, _| assert!(ws.notice.is_none(), "{:?}", ws.notice));

    // Only generated entities can be confirmed.
    select(&workspace, BinderRef::Entity(slug("tobin")), cx);
    cx.simulate_keystrokes("ctrl-alt-enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.notice.is_some()));
}

#[gpui::test]
fn deleting_an_entity_asks_and_commits_first(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let path = root.join("codex/characters/tobin.md");
    let original = fs::read(&path).unwrap();
    select(&workspace, BinderRef::Entity(slug("tobin")), cx);
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(path.is_file(), "deleted without asking");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!path.exists());
    assert_ne!(head_summary(&root), "Created project", "a snapshot was committed first");
    workspace.read_with(cx, |ws, _| {
        assert!(ws.pane.open.is_none());
        assert!(ws.project.entity(&slug("tobin")).is_none());
    });
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(fs::read(path).unwrap(), original);
    workspace.read_with(cx, |ws, _| assert!(ws.project.entity(&slug("tobin")).is_some()));
}

#[gpui::test]
fn entity_types_with_children_cannot_be_deleted(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    // Built-in top-level types cannot be deleted at all.
    select(&workspace, BinderRef::EntityType(slug("character")), cx);
    workspace.read_with(cx, |ws, _| {
        assert!(!ws.can_delete(&BinderRef::EntityType(slug("character"))));
    });
    cx.simulate_keystrokes("ctrl-1 delete");
    cx.run_until_parked();
    assert!(root.join("codex/types/character.toml").is_file(), "built-in type is kept");

    // A subtype with children cannot be deleted.
    let (parent_id, sub_id) = workspace.update(cx, |ws, cx| {
        let p = ws.project.create_entity_subtype(&slug("concept"), "Group").unwrap();
        let c = ws.project.create_entity_subtype(&p, "Note").unwrap();
        ws.codex_changed(cx);
        (p, c)
    });
    workspace.update_in(cx, |ws, window, cx| ws.on_toggle_empty_types(&ToggleEmptyTypes, window, cx));
    select(&workspace, BinderRef::EntityType(parent_id.clone()), cx);
    cx.simulate_keystrokes("ctrl-1 delete");
    cx.run_until_parked();
    assert!(root.join(format!("codex/types/{parent_id}.toml")).is_file(), "subtype with children is kept");
    workspace.read_with(cx, |ws, _| {
        let notice = ws.notice.as_deref().unwrap_or_default();
        assert!(notice.contains("Can't delete"), "{notice:?}");
    });

    // An empty subtype can be deleted.
    select(&workspace, BinderRef::EntityType(sub_id.clone()), cx);
    cx.simulate_keystrokes("ctrl-1 delete");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!root.join(format!("codex/types/{sub_id}.toml")).exists());
}

#[gpui::test]
fn new_entity_type_opens_the_type_editor(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| ws.on_new_entity_type(&super::super::NewEntityType, window, cx));
    cx.run_until_parked();
    cx.simulate_input("Concept");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("Ship");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(root.join("codex/types/concept-ship.toml").is_file());
    assert!(cx.debug_bounds("add-field-codex:concept-ship").is_some());
}

#[gpui::test]
fn go_to_entity_follows_a_name_in_the_prose(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let editor = workspace.read_with(cx, |ws, _| ws.document_editor().unwrap().clone());
    // "Mara walked to Dockside. Mara's hands were cold."
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.mention_at(1), Some(slug("mara-voss")));
        assert_eq!(editor.mention_at(17), Some(slug("dockside")));
    });
    workspace.update_in(cx, |ws, window, cx| {
        ws.document_editor().unwrap().update(cx, |editor, cx| editor.set_cursor(17, window, cx));
    });
    cx.simulate_keystrokes("f12");
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("dockside"))));

    // A sheet doesn't link its own name; other names are linked.
    workspace.read_with(cx, |ws, cx| {
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!("not a sheet") };
        let body = sheet.read(cx).body().read(cx);
        assert_eq!(body.mention_at(0), None, "its own name");
        assert_eq!(body.mention_at(17), Some(slug("mara-voss")));
    });
}

#[gpui::test]
fn idle_commit_waits_for_the_pending_entry(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let initial = head_summary(&root);
    cx.simulate_input("Earlier scene edit. ");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    select(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    cx.simulate_keystrokes("f2 ctrl-a");
    cx.simulate_input("Pending.");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(!ws.pane.is_saved()));
    cx.executor().advance_clock(super::super::IDLE_COMMIT_DELAY);
    cx.run_until_parked();
    assert_eq!(head_summary(&root), initial);
    assert!(!fs::read_to_string(root.join(MARA)).unwrap().contains("Pending."));
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert!(fs::read_to_string(root.join(MARA)).unwrap().contains("Pending."));
    assert_ne!(head_summary(&root), initial);
}

#[gpui::test]
fn editing_a_sheet_requires_save_and_marks_it_human(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    select(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    // F2 on an open sheet goes to its name field.
    cx.simulate_keystrokes("f2 ctrl-a");
    cx.simulate_input("Mara Hale");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let unsaved = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(!unsaved.contains("name: Mara Hale"), "codex entries must not autosave: {unsaved}");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(text.contains("name: Mara Hale"), "{text}");
    assert!(text.contains("provenance: human"), "edited in the app: {text}");
    assert!(text.ends_with("A smuggler's daughter.\n"), "prose kept: {text}");
    workspace.read_with(cx, |ws, cx| {
        let label = ws.binder.read(cx).selected_item().map(|i| i.label.clone());
        assert_eq!(label.as_deref(), Some("Mara Hale"));
        assert_eq!(ws.cards[&slug("mara-voss")].name, "Mara Hale", "hover cards follow");
    });

    // Editing prose also requires an explicit save.
    cx.simulate_keystrokes("ctrl-alt-p");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.prose_editor(cx).unwrap();
        editor.update(cx, |editor, cx| editor.set_cursor(usize::MAX, window, cx));
    });
    cx.simulate_input("More.");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let unsaved = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(!unsaved.contains("More."), "prose must not autosave: {unsaved}");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(text.ends_with("daughter.\nMore."), "{text}");
}

#[gpui::test]
fn vim_g_d_and_g_f_in_sheets(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset: crate::config::Preset::Vim, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = codex_project(&dir);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    // Normal mode in the scene: `g d` on "Dockside" opens its sheet.
    workspace.update_in(cx, |ws, window, cx| {
        ws.document_editor().unwrap().update(cx, |editor, cx| editor.set_cursor(17, window, cx));
    });
    cx.simulate_keystrokes("g d");
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("dockside"))));

    // A populated entry opens in View mode; `ctrl-alt-p` enters Edit mode in
    // the prose, then `g f` goes to the form, and Escape comes back.
    workspace.update_in(cx, |ws, window, cx| ws.on_focus_editor(&super::super::FocusEditor, window, cx));
    cx.simulate_keystrokes("ctrl-alt-p");
    cx.run_until_parked();
    let in_prose = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, window, cx| {
            let editor = ws.prose_editor(cx).unwrap();
            editor.read(cx).state().read(cx).focus_handle(cx).is_focused(window)
        })
    };
    assert!(in_prose(&workspace, cx));
    cx.simulate_keystrokes("g f");
    cx.run_until_parked();
    assert!(!in_prose(&workspace, cx), "g f left the prose");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(in_prose(&workspace, cx), "escape came back");
}

/// The binder's rows under a type, as `label` or `  label` for what is in a
/// group.
fn rows_of(workspace: &Entity<Workspace>, kind: &str, filter: &str, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.read_with(cx, |ws, _| {
        let items = crate::binder::items(&ws.project, filter, &Default::default(), false);
        let codex = items.iter().find(|i| i.id == crate::binder::CODEX.id()).unwrap();
        let ty = codex.children.iter().find(|i| i.id == BinderRef::EntityType(slug(kind)).id()).unwrap();
        let mut rows = Vec::new();
        for item in &ty.children {
            rows.push(item.label.to_string());
            rows.extend(item.children.iter().map(|i| format!("  {}", i.label)));
        }
        rows
    })
}

#[gpui::test]
fn entities_are_listed_and_moved_in_subtypes(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    assert_eq!(rows_of(&workspace, "character", "", cx), ["Main", "Minor", "Supporting", "Mara Voss", "Tobin"]);

    // The command moves the open sheet's entity to a subtype; the sheet updates.
    select(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    cx.dispatch_action(crate::workspace::MoveToGroup);
    cx.run_until_parked();
    cx.simulate_input("Main");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        rows_of(&workspace, "character", "", cx),
        ["Main (1)", "  Mara Voss", "Minor", "Supporting", "Tobin"]
    );
    let text = fs::read_to_string(root.join("codex/main-characters/mara-voss.md")).unwrap();
    assert!(text.contains("type: character-main") && text.contains("provenance: human"), "{text}");
    workspace.read_with(cx, |ws, cx| {
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!("not a sheet") };
        assert_eq!(sheet.read(cx).meta(cx).kind, slug("character-main"));
    });

    // A new entity goes in the selected subtype.
    let subtype = BinderRef::EntityType(slug("character-minor"));
    select(&workspace, subtype, cx);
    cx.dispatch_action(crate::workspace::NewEntity);
    cx.run_until_parked();
    cx.simulate_input("Lira Hale");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        rows_of(&workspace, "character", "", cx),
        ["Main (1)", "  Mara Voss", "Minor (1)", "  Lira Hale", "Supporting", "Tobin"]
    );

    // Filtering by an entity keeps its subtype; by a subtype, all that's in it.
    assert_eq!(rows_of(&workspace, "character", "lira", cx), ["Minor (1)", "  Lira Hale"]);
    assert_eq!(rows_of(&workspace, "character", "minor", cx), ["Minor (1)", "  Lira Hale"]);
}

#[gpui::test]
fn idle_commit_also_waits_for_discard_in_the_other_pane(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let initial = head_summary(&root);
    cx.simulate_input("Earlier scene edit. ");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    select(&workspace, BinderRef::Entity(slug("mara-voss")), cx);
    cx.simulate_keystrokes("f2 ctrl-a");
    cx.simulate_input("Pending.");
    workspace.update_in(cx, |ws, window, cx| ws.open_to_side(BinderRef::Document(slug("untitled-scene")), window, cx));
    workspace.update(cx, |ws, cx| {
        assert!(ws.idle_commit.is_some() && ws.beside_unsaved());
        ws.idle_commit_due(cx);
    });
    cx.run_until_parked();
    assert_eq!(head_summary(&root), initial);
    workspace.update_in(cx, |ws, window, cx| { ws.switch_pane(window, cx); ws.close_pane(window, cx); });
    super::toolbar::click("leave-discard", cx);
    assert!(!fs::read_to_string(root.join(MARA)).unwrap().contains("Pending."));
    assert_ne!(head_summary(&root), initial);
}
