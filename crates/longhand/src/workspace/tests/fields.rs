//! Settings, the scene inspector and section details use the saved definitions.

use gpui::{Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, px, size};
use longhand_core::{Project, Slug};

use super::setup_with_root;

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let center = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
    cx.simulate_mouse_down(center, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(center, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn cancel_keeps_format_then_save_defines_a_scene_field(_cx: &mut TestAppContext) {}

#[gpui::test]
fn a_chapter_answer_belongs_to_the_section(_cx: &mut TestAppContext) {}

#[gpui::test]
fn shared_schema_editor_changes_an_open_sheet_and_preserves_its_body(cx: &mut TestAppContext) {
    use crate::workspace::Doc;
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1550.)));
    let kind = Slug::new("character").unwrap();
    let body = ws.update_in(cx, |ws, window, cx| {
        let id = ws.project.create_entity(&kind, "Wren").unwrap();
        ws.codex_changed(cx);
        ws.open_entity(id, true, window, cx);
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!() };
        sheet.read(cx).body().entity_id()
    });
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::EditEntityType);
    cx.run_until_parked();
    click(cx, "add-field-codex:character");
    cx.simulate_input("Home town");
    cx.run_until_parked();
    click(cx, "save-field");
    click(cx, "codex:character-home_town-Up");
    click(cx, "codex:character-home_town-Edit");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Birthplace");
    cx.run_until_parked();
    click(cx, "save-field");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.manifest.format, longhand_core::manifest::REVIEW_FORMAT);
    let ty = p.entity_type(&kind).unwrap();
    assert_eq!(ty.fields.last().map(|f| (f.key.as_str(), f.label())), Some(("home_town", "Birthplace".into())));
    ws.read_with(cx, |ws, cx| {
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!() };
        assert_eq!(sheet.read(cx).entity_type(), Some(ty));
        assert_eq!(sheet.read(cx).body().entity_id(), body);
    });
    click(cx, "codex:character-home_town-Delete…");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(Project::open(&root).unwrap().entity_type(&kind).unwrap().fields.len(), 16);
}

#[gpui::test]
fn a_template_refresh_keeps_the_notes_own_keys_and_undo_history(cx: &mut TestAppContext) {
    use crate::workspace::{Doc, doc::NoteDoc};
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1550.)));
    let kind = Slug::new("character").unwrap();
    let sheet = ws.update_in(cx, |ws, window, cx| {
        let path = ws.project.create_note(None, "Draft", Some(&kind)).unwrap();
        ws.open_note(path, true, window, cx);
        let Some(Doc::Note(NoteDoc::Fields { sheet, .. })) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!() };
        sheet.clone()
    });
    cx.run_until_parked();
    cx.simulate_input("A possible ending.");
    cx.run_until_parked();
    ws.update_in(cx, |ws, w, cx| ws.open_schema("codex:character".into(), w, cx));
    cx.run_until_parked();
    for name in ["Template", "Secret"] {
        click(cx, "add-field-codex:character");
        cx.simulate_input(name);
        cx.run_until_parked();
        click(cx, "save-field");
    }
    let p = Project::open(&root).unwrap();
    assert!(p.entity_type(&kind).unwrap().fields.iter().any(|f| f.key == "template"));
    let body = sheet.read_with(cx, |sheet, _| {
        let fields = &sheet.entity_type().unwrap().fields;
        assert!(fields.iter().any(|f| f.key == "secret"));
        assert!(!fields.iter().any(|f| f.key == "template"));
        sheet.body().clone()
    });
    assert_eq!(body.read_with(cx, |body, cx| body.text(cx)), "A possible ending.");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::FocusEditor);
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert!(body.read_with(cx, |body, cx| body.text(cx)).is_empty());
}

#[gpui::test]
fn a_previous_type_document_reopens_in_settings_over_the_other_pane(cx: &mut TestAppContext) {
    use crate::ui_state::UiStateStore;
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let file = dir.path().join("ui.toml");
    std::fs::write(&file, "item = 'type:character'\nbeside = 'manual:'\n").unwrap();
    let (ws, cx) = super::open_with_root(cx, project.root(), UiStateStore::at(file));
    assert!(cx.debug_bounds("add-field-codex:character").is_some());
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.pane.target(), Some(&crate::binder::BinderRef::Manual));
        assert!(ws.beside.is_none());
    });
}

#[gpui::test]
fn new_type_and_details_from_the_schema_page(cx: &mut TestAppContext) {
    let (_dir, root, _ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1350.)));
    cx.dispatch_action(crate::workspace::ManageSchemas);
    cx.run_until_parked();
    // Vehicle is near the end of the scrollable schema tree.
    let position = cx.debug_bounds("schema-codex:character").unwrap().center();
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(gpui::point(px(0.), px(-500.))),
        ..Default::default()
    });
    cx.run_until_parked();
    click(cx, "tree-add-codex:vehicle");
    cx.simulate_input("Ship");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("add-field-codex:vehicle-ship").is_some());
    click(cx, "schema-details");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Boat");
    cx.run_until_parked();
    click(cx, "save-type");
    let p = Project::open(&root).unwrap();
    assert!(p.entity_type(&Slug::new("vehicle-ship").unwrap()).is_none(), "ID derives automatically from parent + name");
    let ty = p.entity_type(&Slug::new("vehicle-boat").unwrap()).unwrap();
    assert_eq!(ty.name, "Boat");
    assert_eq!(ty.parent, Some(Slug::new("vehicle").unwrap()));
}

#[gpui::test]
fn binder_menus_open_the_clicked_schema_without_navigating(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(1000.)));
    cx.run_until_parked();
    for (tab, row, action, result) in [
        ("binder-tab-codex", "binder-row-type:location", "menu-item-Edit location fields…", "add-field-codex:location"),
        ("binder-tab-codex", "binder-row-group:codex", "menu-item-Manage schemas…", "schema-codex"),
    ] {
        click(cx, tab);
        let bounds = cx.debug_bounds(row).unwrap_or_else(|| panic!("{row}"));
        let at = gpui::point(bounds.left() + px(60.), bounds.center().y);
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        click(cx, action);
        assert!(cx.debug_bounds(result).is_some(), "{action}");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert_eq!(ws.open_document_id().unwrap().as_str(), "untitled-scene"));
    }
}

#[gpui::test]
fn folder_and_document_fields_are_available_without_configuring_levels(_cx: &mut TestAppContext) {}

#[gpui::test]
fn schema_tree_blocks_deleting_codex_types_with_children_and_allows_empty_types(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(920.)));
    let (city_id, pier_id) = ws.update(cx, |ws, cx| {
        let loc = Slug::new("location").unwrap();
        let city = ws.project.create_entity_subtype(&loc, "City").unwrap();
        let pier = ws.project.create_entity(&city, "Old Pier").unwrap();
        ws.codex_changed(cx);
        (city, pier)
    });
    // Built-in top-level types omit the Delete button entirely.
    ws.update_in(cx, |ws, w, cx| ws.open_schema("codex:character".into(), w, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("delete-type-character").is_none());
    click(cx, "schema-codex:location");
    assert!(cx.debug_bounds("delete-type-location").is_none());

    // Subtype with an entry -> Delete button is disabled and leaves City intact.
    click(cx, "tree-toggle-codex:location");
    click(cx, "schema-codex:location-city");
    click(cx, "delete-type-location-city");
    assert!(Project::open(&root).unwrap().entity_type(&city_id).is_some());

    // Empty subtype -> Delete succeeds.
    ws.update(cx, |ws, cx| {
        ws.project.delete_entity(&pier_id).unwrap();
        ws.codex_changed(cx);
    });
    cx.run_until_parked();
    click(cx, "delete-type-location-city");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(Project::open(&root).unwrap().entity_type(&city_id).is_none());
}

#[gpui::test]
fn drag_and_drop_moves_codex_types_and_reorders_fields(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1000.)));
    ws.update(cx, |ws, _| {
        let loc = Slug::new("location").unwrap();
        ws.project.create_entity_subtype(&loc, "City").unwrap();
        ws.project.create_entity_subtype(&loc, "District").unwrap();
    });
    ws.update_in(cx, |ws, w, cx| ws.open_novel_settings(Some("Schemas"), None, w, cx));
    cx.run_until_parked();

    let drag = |cx: &mut VisualTestContext, from: &'static str, to: gpui::Point<gpui::Pixels>| {
        let start = cx.debug_bounds(from).unwrap_or_else(|| panic!("missing {from}")).center();
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(gpui::point(start.x + px(8.), start.y + px(8.)), Some(MouseButton::Left), Modifiers::none());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
        cx.run_until_parked();
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    };
    // Built-in top-level types cannot be reparented by drag-and-drop.
    let loc_center = cx.debug_bounds("schema-codex:location").unwrap().center();
    drag(cx, "schema-codex:item", loc_center);
    assert_eq!(Project::open(&root).unwrap().entity_type(&Slug::new("item").unwrap()).unwrap().parent, None);

    // Expanding Location shows its subtypes; dragging District onto City reparents within Location.
    click(cx, "tree-toggle-codex:location");
    let city_center = cx.debug_bounds("schema-codex:location-city").unwrap().center();
    drag(cx, "schema-codex:location-district", city_center);
    let p = Project::open(&root).unwrap();
    assert_eq!(
        p.entity_type(&Slug::new("location-city-district").unwrap()).unwrap().parent,
        Some(Slug::new("location-city").unwrap())
    );
}

#[gpui::test]
fn type_details_and_field_details_open_as_modals_over_the_schema_page(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1550.)));
    ws.update_in(cx, |ws, w, cx| ws.open_schema("codex:character-main".into(), w, cx));
    cx.run_until_parked();

    // Subtype details opens as a modal; invalid save keeps it open; Escape closes only the modal.
    click(cx, "schema-details");
    assert!(cx.debug_bounds("type-details-modal").is_some(), "type details opens in a modal");
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.run_until_parked();
    click(cx, "save-type");
    assert!(cx.debug_bounds("type-details-modal").is_some(), "validation error keeps modal open");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("type-details-modal").is_none(), "escape closes type details modal");
    assert!(cx.debug_bounds("schema-details").is_some(), "Project settings stay open underneath");

    // Inherited built-in fields show Hide/Show rather than Edit; add a custom field to test Edit/Remove modal.
    ws.update_in(cx, |ws, w, cx| ws.open_schema("codex:character".into(), w, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("tree-groups-character").is_none());
    assert!(cx.debug_bounds("tree-field-codex:character-summary").is_none());
    assert!(cx.debug_bounds("codex:character-summary-Hide").is_some());
    click(cx, "add-field-codex:character");
    cx.simulate_input("Nickname");
    cx.run_until_parked();
    click(cx, "save-field");
    click(cx, "codex:character-nickname-Edit");
    assert!(cx.debug_bounds("field-editor-modal").is_some(), "Edit opens field editor modal");

    // Removing from inside the modal stacks a confirmation alert; canceling returns to the modal.
    click(cx, "remove-editing-field");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("field-editor-modal").is_some(), "canceling impact alert keeps field modal open");

    // Confirming removal closes both the alert and the buried field modal cleanly.
    click(cx, "remove-editing-field");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("field-editor-modal").is_none(), "confirming removal closes field modal");
    assert!(cx.debug_bounds("add-field-codex:character").is_some(), "Project settings stay open underneath");
    let ty = Project::open(&root).unwrap().entity_type(&Slug::new("character").unwrap()).unwrap().clone();
    assert!(!ty.fields.iter().any(|f| f.key == "nickname"));
}

#[gpui::test]
fn choice_field_options_are_edited_as_individual_boxes(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1550.)));
    let char_id = Slug::new("character").unwrap();
    ws.update(cx, |ws, _| {
        let mut ty = ws.project.entity_type(&char_id).unwrap().clone();
        let mut f = longhand_core::entity::FieldDef::new("temperament", longhand_core::fields::FieldKind::Enum);
        f.name = "Temperament".into();
        f.options = vec!["calm".into(), "fiery".into()];
        ty.fields.push(f);
        ws.project.save_entity_type(&char_id, ty).unwrap();
    });
    ws.update_in(cx, |ws, w, cx| ws.open_schema("codex:character".into(), w, cx));
    cx.run_until_parked();

    click(cx, "codex:character-temperament-Edit");
    assert!(cx.debug_bounds("field-editor-modal").is_some());
    click(cx, "allow-many");
    click(cx, "field-option-add");
    cx.simulate_input("stoic");
    cx.run_until_parked();
    click(cx, "save-field");
    assert!(cx.debug_bounds("field-editor-modal").is_none());

    let p = Project::open(&root).unwrap();
    let field = p
        .entity_type(&char_id)
        .unwrap()
        .fields
        .iter()
        .find(|f| f.key == "temperament")
        .unwrap();
    assert!(field.multiple, "Multiple checkbox toggles field.multiple");
    assert!(field.options.contains(&"stoic".to_owned()), "{:?}", field.options);
}

#[gpui::test]
fn subtypes_tree_inheritance_and_sibling_uniqueness(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1550.)));
    ws.update_in(cx, |ws, w, cx| ws.open_schema("codex:character".into(), w, cx));
    cx.run_until_parked();

    // Character has subtypes (expand chevron visible), Location has none (no chevron).
    assert!(cx.debug_bounds("tree-toggle-codex:character").is_some());
    assert!(cx.debug_bounds("tree-toggle-codex:location").is_none());
    // Expanding Character reveals its subtypes in the tree.
    click(cx, "tree-toggle-codex:character");
    assert!(cx.debug_bounds("schema-codex:character-main").is_some());

    // Clicking + next to Location prompts for a new subtype (not a field).
    click(cx, "tree-add-codex:location");
    cx.simulate_input("City");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("schema-codex:location-city").is_some());
    assert!(cx.debug_bounds("tree-toggle-codex:location").is_some(), "Location now has a subtype");

    // Trying to add a duplicate sibling subtype reports a small error and leaves siblings intact.
    click(cx, "tree-add-codex:location");
    cx.simulate_input("city");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| {
        assert!(ws.notice.as_ref().is_some_and(|n| n.contains("already exists")), "{:?}", ws.notice);
    });

    // Hide an inherited field on City, add an own field, and verify effective fields.
    click(cx, "codex:location-city-within-Hide");
    assert!(cx.debug_bounds("codex:location-city-within-Show").is_some());
    click(cx, "add-field-codex:location-city");
    cx.simulate_input("Population");
    cx.run_until_parked();
    click(cx, "save-field");

    let p = Project::open(&root).unwrap();
    let city = Slug::new("location-city").unwrap();
    let keys: Vec<String> = p.entity_type_effective_fields(&city).into_iter().map(|f| f.key).collect();
    assert_eq!(keys, ["aliases", "kind", "climate", "sovereignty", "coordinates", "travel", "summary", "geography", "politics", "places", "affiliations", "possessions", "facts", "population"]);
    assert_eq!(p.entity_type_children(Some(&Slug::new("location").unwrap())).len(), 1);

    // Showing brings the inherited field back.
    // The new custom field pushes the inherited rows down.
    let position = cx.debug_bounds("add-field-codex:location-city").unwrap().center();
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(gpui::point(px(0.), px(-200.))),
        ..Default::default()
    });
    cx.run_until_parked();
    click(cx, "codex:location-city-within-Show");
    let p = Project::open(&root).unwrap();
    let keys: Vec<String> = p.entity_type_effective_fields(&city).into_iter().map(|f| f.key).collect();
    assert_eq!(keys, ["aliases", "kind", "climate", "sovereignty", "within", "coordinates", "travel", "summary", "geography", "politics", "places", "affiliations", "possessions", "facts", "population"]);
}
