//! What the Codex leaves out while it is empty: the types a new novel has no
//! entries of, its calendars, and counts of zero.

use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::{Project, Slug};

use super::{init, open_with_root as open};
use crate::binder::{self, BinderRef, CODEX};
use crate::ui_state::UiStateStore;
use crate::workspace::{NewEntity, ToggleEmptyTypes, Workspace};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn new_novel(dir: &Path) -> PathBuf {
    Project::create(dir.join("novel"), "Novel").unwrap().root().to_path_buf()
}

/// The labels of the Codex's rows.
fn rows(project: &Project, filter: &str, empty_types: bool) -> Vec<String> {
    let items = binder::items(project, filter, &Default::default(), empty_types);
    let codex = items.iter().find(|i| i.id == CODEX.id());
    codex.map_or_else(Vec::new, |codex| codex.children.iter().map(|i| i.label.to_string()).collect())
}

fn listed(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.read_with(cx, |ws, _| rows(&ws.project, "", ws.show_empty_types))
}

#[test]
fn a_new_novels_codex_is_characters_and_locations() {
    let dir = tempfile::tempdir().unwrap();
    let root = new_novel(dir.path());
    let project = Project::open(&root).unwrap();
    assert_eq!(rows(&project, "", false), ["Characters", "Events", "Locations", "World", "Timeline", "Knowledge Matrix"]);
    let all = rows(&project, "", true);
    assert_eq!(all.len(), project.entity_type_children(None).len() + 4, "{all:?}");
    assert_eq!(all.last().map(String::as_str), Some("Calendars"));
    assert!(all.iter().all(|label| !label.contains("(0)")), "{all:?}");
    // A filter finds what isn't listed.
    assert_eq!(rows(&project, "concept", false), ["Concepts"]);
    assert_eq!(rows(&project, "calendars", false), ["Calendars"]);
}

#[test]
fn an_entry_a_type_of_ones_own_and_a_calendar_are_listed() {
    let dir = tempfile::tempdir().unwrap();
    let root = new_novel(dir.path());
    let mut project = Project::open(&root).unwrap();
    project.create_entity(&slug("concept"), "The Tide").unwrap();
    assert_eq!(
        rows(&project, "", false),
        ["Characters", "Concepts (1)", "Events", "Locations", "World", "Timeline", "Knowledge Matrix"]
    );

    project.create_entity_subtype(&slug("vehicle"), "Ship").unwrap();
    let mut vehicle = project.entity_type(&slug("vehicle")).unwrap().clone();
    vehicle.show_when_empty = Some(true);
    project.save_entity_type(&slug("vehicle"), vehicle).unwrap();
    assert!(rows(&project, "", false).contains(&"Vehicles".to_owned()), "{:?}", rows(&project, "", false));

    assert!(!rows(&project, "", false).contains(&"Calendars".to_owned()));
    project.create_calendar("Harbour Reckoning").unwrap();
    assert_eq!(rows(&project, "", false).last().map(String::as_str), Some("Calendars"));
}

#[gpui::test]
fn show_empty_types_is_kept(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = new_novel(dir.path());
    let state = dir.path().join("ui.toml");
    let (workspace, vcx) = open(cx, &root, UiStateStore::at(state.clone()));
    assert_eq!(
        listed(&workspace, vcx),
        ["Characters", "Events", "Locations", "World", "Timeline", "Knowledge Matrix"]
    );
    assert!(workspace.read_with(vcx, |ws, _| ws.language_field().is_none()));
    vcx.update(|window, cx| window.dispatch_action(Box::new(ToggleEmptyTypes), cx));
    vcx.run_until_parked();
    assert!(listed(&workspace, vcx).len() > 6);
    assert!(workspace.read_with(vcx, |ws, _| ws.language_field().is_some()));
    assert!(UiStateStore::at(state.clone()).load().show_empty_types);

    let (workspace, vcx) = open(cx, &root, UiStateStore::at(state.clone()));
    assert!(listed(&workspace, vcx).len() > 6);
    vcx.update(|window, cx| window.dispatch_action(Box::new(ToggleEmptyTypes), cx));
    vcx.run_until_parked();
    assert_eq!(
        listed(&workspace, vcx),
        ["Characters", "Events", "Locations", "World", "Timeline", "Knowledge Matrix"]
    );
    assert!(!UiStateStore::at(state).load().show_empty_types);
}

#[gpui::test]
fn new_entry_on_the_codex_offers_every_type(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = new_novel(dir.path());
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    // With a character open, which the command would otherwise take its type from.
    workspace.update_in(cx, |ws, window, cx| {
        let id = ws.project.create_entity(&slug("character"), "Mara").unwrap();
        ws.refresh_binder(cx);
        ws.go_to(BinderRef::Entity(id), false, window, cx);
        let codex = CODEX.id();
        ws.binder.update(cx, |tree, cx| {
            let ix = tree.index_of(&codex);
            tree.set_selected_index(ix, cx);
        });
        ws.on_new_entity(&NewEntity, window, cx);
    });
    cx.run_until_parked();
    cx.simulate_input("concept");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("The Tide");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        listed(&workspace, cx),
        ["Characters (1)", "Concepts (1)", "Events", "Locations", "World", "Timeline", "Knowledge Matrix"]
    );
    let selected = workspace.read_with(cx, |ws, cx| ws.target(cx));
    assert!(matches!(selected, Some(BinderRef::Entity(id)) if id.as_str() == "the-tide"), "its row is in the list");
}

#[gpui::test]
fn codex_new_entry_modal_shows_icons_and_keeps_parents_above_children(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = new_novel(dir.path());
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update_in(cx, |ws, window, cx| {
        // Even when the last-used type is a subtype ("character-supporting"),
        // its parent ("Character") must still appear above it.
        ws.last_type = Some(slug("character-supporting"));
        let codex = CODEX.id();
        ws.binder.update(cx, |tree, cx| {
            let ix = tree.index_of(&codex);
            tree.set_selected_index(ix, cx);
        });
        ws.on_new_entity(&NewEntity, window, cx);
    });
    cx.run_until_parked();
    let rows = crate::picker::testing::rows(cx);
    let icons = crate::picker::testing::icons(cx);
    assert_eq!(rows.len(), icons.len());
    assert!(icons.iter().all(|icon| icon.is_some()), "every Codex list item should have an icon: {icons:?}");
    let pos = |label: &str| rows.iter().position(|r| r == label).unwrap_or_else(|| panic!("missing {label} in {rows:?}"));
    assert!(pos("Character") < pos("Character › Supporting"), "parent above child: {rows:?}");
    assert!(pos("Character") < pos("Character › Main"), "parent above child: {rows:?}");
    assert!(pos("Character") < pos("Character › Minor"), "parent above child: {rows:?}");
    assert_eq!(rows.last().map(String::as_str), Some("Calendar"));
}

#[test]
fn schema_show_when_empty_overrides_default_visibility() {
    let dir = tempfile::tempdir().unwrap();
    let root = new_novel(dir.path());
    let mut project = Project::open(&root).unwrap();

    // By default Race is hidden and Events is shown.
    assert!(!rows(&project, "", false).contains(&"Races".to_owned()));
    assert!(rows(&project, "", false).contains(&"Events".to_owned()));

    // Declaring Race visible when empty shows it in the binder even with 0 entries.
    let mut race = project.entity_type(&slug("race")).unwrap().clone();
    race.show_when_empty = Some(true);
    project.save_entity_type(&slug("race"), race).unwrap();
    assert!(rows(&project, "", false).contains(&"Races".to_owned()));

    // Declaring Events hidden when empty hides it until an entry is added.
    let mut event = project.entity_type(&slug("event")).unwrap().clone();
    event.show_when_empty = Some(false);
    project.save_entity_type(&slug("event"), event).unwrap();
    assert!(!rows(&project, "", false).contains(&"Events".to_owned()));

    // Declaring a subtype hidden when empty hides that subtype under Characters.
    let mut minor = project.entity_type(&slug("character-minor")).unwrap().clone();
    minor.show_when_empty = Some(false);
    project.save_entity_type(&slug("character-minor"), minor).unwrap();
    let items = binder::items(&project, "", &Default::default(), false);
    let codex = items.iter().find(|i| i.id == CODEX.id()).unwrap();
    let chars = codex.children.iter().find(|i| i.label.as_ref() == "Characters").unwrap();
    let sub_labels: Vec<_> = chars.children.iter().map(|i| i.label.as_ref()).collect();
    assert!(!sub_labels.contains(&"Minor"), "hidden subtype should not appear when empty: {sub_labels:?}");
    assert!(sub_labels.contains(&"Main"));

    // Persists across reopen.
    let reopened = Project::open(&root).unwrap();
    assert!(rows(&reopened, "", false).contains(&"Races".to_owned()));
    assert!(!rows(&reopened, "", false).contains(&"Events".to_owned()));
}

#[gpui::test]
fn proofreading_stages_a_new_language(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = new_novel(dir.path());
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update_in(cx, |ws, window, cx| {
        ws.on_toggle_empty_types(&ToggleEmptyTypes, window, cx);
        ws.add_word_to_language_lexicon("Velaborg", window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.project.entities_of(&slug("language")).is_empty()));
    cx.simulate_input("Aelish");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let project = Project::open(&root).unwrap();
    let entries = project.entities_of(&slug("language"));
    assert_eq!(entries.len(), 1);
    let meta = entries.first().unwrap().meta();
    assert_eq!(meta.name, "Aelish");
    assert!(meta.field("lexicon").unwrap().to_string().contains("Velaborg"));
}
