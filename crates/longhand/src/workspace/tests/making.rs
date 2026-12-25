//! Making what is missing from where the writer is: the last row of a form's
//! pickers, names in the prose added to the Codex, and new groups, folders
//! and types in the pickers that list them.

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::Slug;
use longhand_core::entity::EntityMeta;
use longhand_core::note::NotePath;
use longhand_core::scene::SceneMeta;
use longhand_core::story::{Event, RecordKind, Thread};

use super::{select, setup_with_root};
use crate::binder::BinderRef;
use crate::picker::testing;
use crate::workspace::{Doc, MoveNote, MoveToGroup, NewEntity, Workspace};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// Type into a prompt or a picker, and press Enter.
fn answer(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

fn press(selector: &'static str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    cx.run_until_parked();
}

fn open_item(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    cx.run_until_parked();
}

fn open_id(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, _| ws.pane.open.as_ref().map(|open| open.target.id().to_string()).unwrap_or_default())
}

/// The scene's details, as saved.
fn scene(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> SceneMeta {
    workspace.update(cx, |ws, cx| ws.save_now(cx));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| ws.project.scene(&slug("untitled-scene")).unwrap().meta().clone())
}

fn entry(workspace: &Entity<Workspace>, id: &str, cx: &mut VisualTestContext) -> EntityMeta {
    workspace.read_with(cx, |ws, _| ws.project.entity(&slug(id)).unwrap_or_else(|| panic!("no {id}")).meta().clone())
}

fn linked_at(workspace: &Entity<Workspace>, at: usize, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).mention_at(at)).map(|id| id.to_string())
}

const SCENE: &str = "scene:untitled-scene";

#[gpui::test]
fn the_scene_form_makes_its_point_of_view_and_threads(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-alt-i");
    cx.run_until_parked();
    press("scene-pov", cx);
    assert!(testing::rows(cx).is_empty(), "POV opens a dropdown menu, not a modal picker");
    assert!(workspace.read_with(cx, |ws, cx| ws.inspector.read(cx).pov_open(cx)), "POV dropdown is open");
    cx.simulate_input("Lira Hale");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!workspace.read_with(cx, |ws, cx| ws.inspector.read(cx).pov_open(cx)), "POV dropdown closed after pick");
    assert_eq!(entry(&workspace, "lira-hale", cx).kind.as_str(), "character");
    assert_eq!(scene(&workspace, cx).pov, Some(slug("lira-hale")));
    assert_eq!(open_id(&workspace, cx), SCENE, "the scene stays open");

    press("inspector-more", cx);
    press("scene-thread-add", cx);
    answer("Smugglers", cx);
    assert_eq!(scene(&workspace, cx).threads, [slug("smugglers")]);
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.records::<Thread>()[&slug("smugglers")].title, "Smugglers"));
    assert_eq!(open_id(&workspace, cx), SCENE);
}

#[gpui::test]
fn a_record_form_makes_what_it_refers_to(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let id = workspace.update(cx, |ws, cx| {
        let id = ws.project.create_record::<Event>("Arrival").unwrap();
        ws.codex_changed(cx);
        ws.story_changed(cx);
        id
    });
    open_item(&workspace, BinderRef::story(RecordKind::Event, id.clone()), cx);
    cx.simulate_keystrokes("e");
    cx.run_until_parked();
    for (field, name, kind_choice) in [
        ("participants", "Mara", Some("character")),
        ("location", "Dockside", None),
        ("threads", "Smugglers", None),
        ("leads_to", "Departure", None),
    ] {
        workspace.update_in(cx, |ws, window, cx| {
            let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|open| &open.doc) else {
                panic!("no event sheet open");
            };
            sheet.update(cx, |sheet, cx| sheet.pick_field_by_key(field, window, cx));
        });
        cx.run_until_parked();
        answer(name, cx);
        if let Some(choice) = kind_choice {
            answer(choice, cx);
        }
    }
    workspace.update(cx, |ws, cx| ws.save_now(cx));
    let event = workspace.read_with(cx, |ws, _| ws.project.record::<Event>(&id).unwrap().clone());
    assert_eq!(event.participants, [slug("mara")]);
    assert_eq!(event.location, Some(slug("dockside")));
    assert_eq!(event.threads, [slug("smugglers")]);
    assert_eq!(event.leads_to, [slug("departure")]);
    assert_eq!(entry(&workspace, "mara", cx).kind.as_str(), "character");
    assert_eq!(entry(&workspace, "dockside", cx).kind.as_str(), "location");
}

#[gpui::test]
fn a_selected_name_goes_to_the_codex_from_the_scene(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Lira’s boat lay off Dockside.");
    select(&workspace, 0.."Lira’s".len(), cx);
    cx.dispatch_action(NewEntity);
    cx.run_until_parked();
    assert!(!testing::rows(cx).contains(&"Calendar".to_owned()));
    answer("character", cx);
    assert_eq!(entry(&workspace, "lira", cx).name, "Lira");
    assert_eq!(open_id(&workspace, cx), SCENE);
    assert_eq!(linked_at(&workspace, 1, cx).as_deref(), Some("lira"), "linked at once");

    // The next one starts from the type used last, whatever its place by name.
    let at = "Lira’s boat lay off ".len();
    select(&workspace, at..at + "Dockside".len(), cx);
    cx.dispatch_action(NewEntity);
    cx.run_until_parked();
    assert_eq!(testing::rows(cx).first().map(String::as_str), Some("Character"));
    answer("location", cx);
    select(&workspace, at - 4..at - 1, cx); // "off"
    cx.dispatch_action(NewEntity);
    cx.run_until_parked();
    assert_eq!(testing::rows(cx).first().map(String::as_str), Some("Location"));
}

#[gpui::test]
fn another_name_is_added_to_an_entry(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    workspace.update(cx, |ws, cx| {
        ws.project.create_entity(&slug("character"), "Mara Voss").unwrap();
        ws.codex_changed(cx);
    });
    cx.simulate_input("The smuggler met Miss Voss.");
    select(&workspace, 17..26, cx);
    cx.dispatch_action(crate::editor::to_codex::AddAlias);
    cx.run_until_parked();
    answer("Mara", cx);
    assert_eq!(entry(&workspace, "mara-voss", cx).aliases, ["Miss Voss"]);
    assert_eq!(linked_at(&workspace, 18, cx).as_deref(), Some("mara-voss"));

    // Of an entry there isn't: it is made, under its own name.
    select(&workspace, 4..12, cx);
    cx.dispatch_action(crate::editor::to_codex::AddAlias);
    cx.run_until_parked();
    answer("Tobin Hale", cx);
    answer("character", cx);
    let tobin = entry(&workspace, "tobin-hale", cx);
    assert_eq!((tobin.name.as_str(), tobin.aliases.as_slice()), ("Tobin Hale", &["smuggler".to_owned()][..]));
    assert_eq!(open_id(&workspace, cx), SCENE);
}

#[gpui::test]
fn link_to_makes_an_entry_and_links_the_text(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("The smuggler waited.");
    select(&workspace, 4..12, cx);
    cx.simulate_keystrokes("ctrl-alt-k");
    cx.run_until_parked();
    answer("Tobin Hale", cx);
    answer("character", cx);
    assert_eq!(linked_at(&workspace, 6, cx).as_deref(), Some("tobin-hale"));
    assert!(entry(&workspace, "tobin-hale", cx).aliases.is_empty(), "only there");
}

#[gpui::test]
fn a_calendar_cannot_be_a_note_template(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup_with_root(cx);
    cx.dispatch_action(crate::workspace::notes::NewNoteFromTemplate);
    cx.run_until_parked();
    let choices = testing::rows(cx);
    assert!(choices.contains(&"Character".to_owned()) && !choices.contains(&"Calendar".to_owned()));
}

#[gpui::test]
fn groups_types_and_folders_are_made_where_they_are_chosen(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    // A type of one's own, from New entry….
    cx.simulate_input("The Gull sailed.");
    select(&workspace, 4..8, cx);
    cx.dispatch_action(NewEntity);
    cx.run_until_parked();
    answer("Ship", cx);
    assert_eq!(entry(&workspace, "gull", cx).kind.as_str(), "concept-ship");

    // It has no subtypes: the picker makes one.
    open_item(&workspace, BinderRef::Entity(slug("gull")), cx);
    cx.dispatch_action(MoveToGroup);
    cx.run_until_parked();
    answer("Merchantmen", cx);
    assert_eq!(entry(&workspace, "gull", cx).kind.as_str(), "concept-merchantmen");

    // Nor has Notes another folder.
    let note = workspace.update(cx, |ws, cx| {
        let note = ws.project.create_note(None, "Tides", None).unwrap();
        ws.notes_changed(cx);
        note
    });
    open_item(&workspace, BinderRef::Note(note), cx);
    cx.dispatch_action(MoveNote);
    cx.run_until_parked();
    answer("Sea", cx);
    let moved = NotePath::new("Sea/Tides.md").unwrap();
    workspace.read_with(cx, |ws, _| assert!(ws.project.note(&moved).is_some()));
}
