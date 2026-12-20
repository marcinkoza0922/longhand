//! Settings, the scene inspector and section details use the saved definitions.

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, px, size};
use longhand_core::fields::{Field, FieldKind};
use longhand_core::{Project, Slug};

use super::setup_with_root;

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let center = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
    cx.simulate_mouse_down(center, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(center, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn cancel_keeps_format_then_save_defines_a_scene_field(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(920.)));
    ws.update_in(cx, |ws, w, cx| ws.open_novel_settings(Some("Schemas"), None, w, cx));
    cx.run_until_parked();
    click(cx, "schema-level:scene");
    click(cx, "add-field-level:scene");
    cx.simulate_input("Discard me");
    cx.run_until_parked();
    click(cx, "cancel-field");
    assert_eq!(Project::open(&root).unwrap().manifest.format, 4);
    click(cx, "add-field-level:scene");
    cx.simulate_input("Turning point");
    cx.run_until_parked();
    click(cx, "save-field");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.manifest.format, 8);
    assert_eq!(p.manifest.manuscript.fields[0].key, "turning_point");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-alt-i");
    cx.run_until_parked();
    click(cx, "field-turning_point");
    cx.simulate_input("Arrival");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let p = Project::open(&root).unwrap();
    assert_eq!(p.scene(&Slug::new("untitled-scene").unwrap()).unwrap().meta().custom["turning_point"], "Arrival");
}

#[gpui::test]
fn a_chapter_answer_belongs_to_the_section(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let chapter = Slug::new("chapter-1").unwrap();
    ws.update_in(cx, |ws, w, cx| {
        ws.project.set_fields(vec![Field::new("level:chapter", "clue", "Clue", FieldKind::Bool)]).unwrap();
        ws.open_section(chapter.clone(), true, w, cx);
    });
    cx.simulate_keystrokes("ctrl-alt-i");
    cx.run_until_parked();
    // Clicking the boolean checkbox once sets true, clicking again sets false.
    click(cx, "field-clue");
    assert_eq!(Project::open(&root).unwrap().structure.section(&chapter).unwrap().custom["clue"], true);
    click(cx, "field-clue");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.structure.section(&chapter).unwrap().custom["clue"], false);
    assert!(p.scenes().all(|(_, scene)| scene.meta().custom.is_empty()));
}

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
    cx.dispatch_action(crate::workspace::EditSchema);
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
    assert_eq!(p.manifest.format, 4);
    let ty = p.entity_type(&kind).unwrap();
    let idx = ty.fields.len() - 2;
    assert_eq!((&*ty.fields[idx].key, ty.fields[idx].label()), ("home_town", "Birthplace".into()));
    ws.read_with(cx, |ws, cx| {
        let Some(Doc::Entity(sheet)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!() };
        assert_eq!(sheet.read(cx).entity_type(), Some(ty));
        assert_eq!(sheet.read(cx).body().entity_id(), body);
    });
    click(cx, "codex:character-home_town-Delete…");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(Project::open(&root).unwrap().entity_type(&kind).unwrap().fields.len(), 16);
    click(cx, "schema-level:chapter");
    click(cx, "add-field-level:chapter");
    cx.simulate_input("Goal");
    cx.run_until_parked();
    click(cx, "save-field");
    assert_eq!(Project::open(&root).unwrap().manifest.manuscript.fields[0].target, "level:chapter");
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
    click(cx, "schema-new");
    cx.simulate_input("Ship");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("add-field-codex:ship").is_some());
    click(cx, "schema-details");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Boat");
    cx.run_until_parked();
    click(cx, "save-type");
    let p = Project::open(&root).unwrap();
    assert!(p.entity_type(&Slug::new("ship").unwrap()).is_none(), "ID derives automatically from name");
    let ty = p.entity_type(&Slug::new("boat").unwrap()).unwrap();
    assert_eq!(ty.name, "Boat");
    assert_eq!(ty.fields.len(), 2);
}

#[gpui::test]
fn binder_menus_open_the_clicked_schema_without_navigating(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(1000.)));
    cx.run_until_parked();
    for (tab, row, action, result) in [
        ("binder-tab-manuscript", "binder-row-group:manuscript", "menu-item-Edit structure…", "project-add-level"),
        ("binder-tab-manuscript", "binder-row-section:chapter-1", "menu-item-Edit chapter schema…", "add-field-level:chapter"),
        ("binder-tab-manuscript", "binder-row-scene:untitled-scene", "menu-item-Edit scene schema…", "add-field-level:scene"),
        ("binder-tab-codex", "binder-row-type:location", "menu-item-Edit location schema…", "add-field-codex:location"),
        ("binder-tab-codex", "binder-row-group:codex", "menu-item-Manage schemas…", "schema-new"),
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
        ws.read_with(cx, |ws, _| assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene"));
    }
}

#[gpui::test]
fn project_schema_tree_behaves_like_directories_with_manuscript_and_delete_guards(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1000.)));
    ws.update_in(cx, |ws, w, cx| ws.open_novel_settings(Some("Schemas"), None, w, cx));
    cx.run_until_parked();

    // Presets are no longer shown on the Project root schema page.
    assert!(cx.debug_bounds("project-preset-0").is_none());
    assert!(cx.debug_bounds("project-series").is_none());

    // Part has child Chapter -> cannot be deleted; Chapter has Chapter 1 -> cannot be deleted.
    // Neither belongs to a manuscript yet, so only Manuscript (never Include in manuscript) appears.
    click(cx, "schema-level:part");
    assert!(cx.debug_bounds("level-add-above").is_none());
    assert!(cx.debug_bounds("level-add-below").is_none());
    assert!(cx.debug_bounds("level-replace").is_none());
    assert!(cx.debug_bounds("schema-level-required").is_none());
    assert!(cx.debug_bounds("schema-level-in-book").is_none());
    assert!(cx.debug_bounds("schema-level-manuscripts").is_some());
    click(cx, "level-delete");
    assert_eq!(Project::open(&root).unwrap().levels().count(), 3, "disabled while Part has child Chapter");

    // Pressing '+' on Project adds a top-level directory; pressing '+' on that adds a sublevel (not a field).
    click(cx, "tree-add-top-level");
    cx.simulate_input("Anthology");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    click(cx, "tree-add-level:anthology");
    cx.simulate_input("Story");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let p = Project::open(&root).unwrap();
    assert_eq!(p.levels().get(&Slug::new("story").unwrap()).unwrap().parent, Some(Slug::new("anthology").unwrap()));

    // Mark Part as Manuscript -> Part keeps only Manuscript; Chapter (inside Part) shows only Include in manuscript;
    // Story on a separate branch shows only Manuscript.
    click(cx, "schema-level:part");
    click(cx, "schema-level-manuscripts");
    // Confirm wrapping Chapter 1 into Part 1.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("schema-level-in-book").is_none(), "never alongside Manuscript");
    assert!(cx.debug_bounds("schema-level-manuscripts").is_some());
    click(cx, "schema-level:chapter");
    assert!(cx.debug_bounds("schema-level-in-book").is_some(), "shown on sublevel of manuscript");
    assert!(cx.debug_bounds("schema-level-manuscripts").is_none(), "hidden on sublevel of manuscript");
    click(cx, "schema-level:story");
    assert!(cx.debug_bounds("schema-level-in-book").is_none(), "hidden outside manuscript");
    assert!(cx.debug_bounds("schema-level-manuscripts").is_some(), "allowed on separate branch");

    // Mark Story as Manuscript -> Anthology (parent of a Manuscript) cannot toggle Manuscript and has no Include in manuscript.
    click(cx, "schema-level-manuscripts");
    assert!(Project::open(&root).unwrap().levels().is_manuscript(&Slug::new("story").unwrap()));
    click(cx, "schema-level:anthology");
    assert!(cx.debug_bounds("schema-level-in-book").is_none());
    assert!(cx.debug_bounds("schema-level-manuscripts").is_some());
    click(cx, "schema-level-manuscripts");
    assert!(!Project::open(&root).unwrap().levels().is_manuscript(&Slug::new("anthology").unwrap()), "disabled above manuscript");

    // Deleting Story (empty leaf) succeeds, then deleting Anthology (now empty leaf) succeeds.
    click(cx, "schema-level:story");
    click(cx, "level-delete");
    assert!(Project::open(&root).unwrap().levels().get(&Slug::new("story").unwrap()).is_none());
    click(cx, "schema-level:anthology");
    click(cx, "level-delete");
    assert!(Project::open(&root).unwrap().levels().get(&Slug::new("anthology").unwrap()).is_none());
}

#[gpui::test]
fn schema_tree_blocks_deleting_codex_types_with_children_and_allows_empty_types(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(920.)));
    let mara = ws.update(cx, |ws, cx| {
        let id = ws.project.create_entity(&Slug::new("location").unwrap(), "Old Pier").unwrap();
        ws.codex_changed(cx);
        id
    });
    // Character has subtypes -> Delete button is disabled and leaves Character intact.
    ws.update_in(cx, |ws, w, cx| ws.open_schema("codex:character".into(), w, cx));
    cx.run_until_parked();
    click(cx, "delete-type-character");
    assert!(Project::open(&root).unwrap().entity_type(&Slug::new("character").unwrap()).is_some());

    // Location has an entry -> Delete button is disabled and leaves Location intact.
    click(cx, "schema-codex:location");
    click(cx, "delete-type-location");
    assert!(Project::open(&root).unwrap().entity_type(&Slug::new("location").unwrap()).is_some());

    // Once its entry is removed, Location can be deleted cleanly.
    ws.update(cx, |ws, cx| {
        ws.project.delete_entity(&mara).unwrap();
        ws.codex_changed(cx);
    });
    cx.run_until_parked();
    click(cx, "delete-type-location");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(Project::open(&root).unwrap().entity_type(&Slug::new("location").unwrap()).is_none());
}

#[gpui::test]
fn drag_and_drop_moves_levels_codex_types_and_reorders_fields(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1000.)));
    ws.update_in(cx, |ws, w, cx| ws.open_novel_settings(Some("Schemas"), None, w, cx));
    cx.run_until_parked();

    // Drag a Codex type (Item) onto Location to make it a subtype of Location.
    let drag = |cx: &mut VisualTestContext, from: &'static str, to: gpui::Point<gpui::Pixels>| {
        let start = cx.debug_bounds(from).unwrap_or_else(|| panic!("missing {from}")).center();
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(gpui::point(start.x + px(8.), start.y + px(8.)), Some(MouseButton::Left), Modifiers::none());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
        cx.run_until_parked();
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    };
    let loc_center = cx.debug_bounds("schema-codex:location").unwrap().center();
    drag(cx, "schema-codex:item", loc_center);
    let p = Project::open(&root).unwrap();
    assert_eq!(
        p.entity_type(&Slug::new("location-item").unwrap()).unwrap().parent,
        Some(Slug::new("location").unwrap())
    );
    // Drag Location › Item back onto Codex root to promote it to a top-level type.
    let codex_root = cx.debug_bounds("schema-codex").unwrap().center();
    drag(cx, "schema-codex:location-item", codex_root);
    let p = Project::open(&root).unwrap();
    assert_eq!(p.entity_type(&Slug::new("item").unwrap()).unwrap().parent, None);

    // Drag a Project level (add Series, drag Part onto Series).
    click(cx, "tree-add-top-level");
    cx.simulate_input("Series");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let series_center = cx.debug_bounds("schema-level:series").unwrap().center();
    drag(cx, "schema-level:part", series_center);
    let p = Project::open(&root).unwrap();
    assert_eq!(
        p.levels().get(&Slug::new("part").unwrap()).unwrap().parent,
        Some(Slug::new("series").unwrap())
    );

    // Reorder two fields on Scene by dragging the second above the first.
    click(cx, "schema-level:scene");
    for name in ["Alpha", "Beta"] {
        click(cx, "add-field-level:scene");
        cx.simulate_input(name);
        cx.run_until_parked();
        click(cx, "save-field");
    }
    let alpha_top = {
        let b = cx.debug_bounds("field-row-level:scene-alpha").unwrap();
        gpui::point(b.center().x, b.top() + px(3.))
    };
    drag(cx, "field-row-level:scene-beta", alpha_top);
    let keys: Vec<String> = Project::open(&root).unwrap().manifest.manuscript.fields.into_iter().map(|f| f.key).collect();
    assert_eq!(keys, ["beta", "alpha"]);
}

#[gpui::test]
fn type_details_and_field_details_open_as_modals_over_the_schema_page(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1000.)));
    ws.update_in(cx, |ws, w, cx| ws.open_schema("codex:character".into(), w, cx));
    cx.run_until_parked();

    // Type details opens as a modal; invalid save keeps it open; Escape closes only the modal.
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

    // Clicking Edit on a field opens the Field details modal (Codex tree shows subtypes, not fields/groups).
    assert!(cx.debug_bounds("tree-groups-character").is_none());
    assert!(cx.debug_bounds("tree-field-codex:character-summary").is_none());
    click(cx, "codex:character-summary-Edit");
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
    assert!(!ty.fields.iter().any(|f| f.key == "summary"));
}

#[gpui::test]
fn choice_field_options_are_edited_as_individual_boxes(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1000.)));
    ws.update_in(cx, |ws, w, cx| ws.open_schema("codex:character".into(), w, cx));
    cx.run_until_parked();

    click(cx, "codex:character-role-Edit");
    assert!(cx.debug_bounds("field-editor-modal").is_some());
    click(cx, "allow-many");
    click(cx, "field-option-add");
    cx.simulate_input("foil");
    cx.run_until_parked();
    click(cx, "save-field");
    assert!(cx.debug_bounds("field-editor-modal").is_none());

    let p = Project::open(&root).unwrap();
    let role = p
        .entity_type(&Slug::new("character").unwrap())
        .unwrap()
        .fields
        .iter()
        .find(|f| f.key == "role")
        .unwrap();
    assert!(role.multiple, "Multiple checkbox toggles field.multiple");
    assert!(role.options.contains(&"foil".to_owned()), "{:?}", role.options);
}

#[gpui::test]
fn subtypes_tree_inheritance_and_sibling_uniqueness(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1500.), px(1000.)));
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

    // Disable an inherited field on City, add an own field, and verify effective fields.
    click(cx, "codex:location-city-within-Disable");
    assert!(cx.debug_bounds("codex:location-city-within-Enable").is_some());
    click(cx, "add-field-codex:location-city");
    cx.simulate_input("Population");
    cx.run_until_parked();
    click(cx, "save-field");

    let p = Project::open(&root).unwrap();
    let city = Slug::new("location-city").unwrap();
    let keys: Vec<String> = p.entity_type_effective_fields(&city).into_iter().map(|f| f.key).collect();
    assert_eq!(keys, ["aliases", "kind", "climate", "sovereignty", "coordinates", "summary", "geography", "politics", "places", "affiliations", "possessions", "facts", "population"]);
    assert_eq!(p.entity_type_children(Some(&Slug::new("location").unwrap())).len(), 1);

    // Re-enabling brings the inherited field back.
    click(cx, "codex:location-city-within-Enable");
    let p = Project::open(&root).unwrap();
    let keys: Vec<String> = p.entity_type_effective_fields(&city).into_iter().map(|f| f.key).collect();
    assert_eq!(keys, ["aliases", "kind", "climate", "sovereignty", "within", "coordinates", "summary", "geography", "politics", "places", "affiliations", "possessions", "facts", "population"]);
}
