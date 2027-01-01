//! UI integration tests for subtree exclusion, non-enforcing collation hints
//! and the interactive Collate dialog with ephemeral overrides.

use std::fs;

use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, px, size};
use longhand_core::structure::CollationHint;
use longhand_core::{Project, Slug};

use super::setup_with_root;
use crate::binder::BinderRef;
use crate::workspace::{OpenCollate, SetHint, ToggleExcluded, binder_undo::UndoBinder};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let center = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
    cx.simulate_mouse_down(center, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(center, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn exclude_toggle_updates_word_counts_preserves_hints_and_undoes(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("One two three.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    ws.update_in(cx, |ws, _, cx| {
        let ch = ws.project.new_folder("Draft Cut", None, None, Some(CollationHint::Chapter)).unwrap();
        ws.project.new_document("Cut Scene", Some(&ch), None, None, "Four five six seven.", |_| {}).unwrap();
        ws.structure_changed(cx);
    });
    cx.run_until_parked();

    assert_eq!(Project::open(&root).unwrap().manuscript_word_count(), 7);
    cx.simulate_keystrokes("ctrl-1");
    ws.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::Section(slug("draft-cut")), cx));
    cx.dispatch_action(ToggleExcluded);
    cx.run_until_parked();

    let saved = Project::open(&root).unwrap();
    assert_eq!(saved.manifest.format, longhand_core::manifest::REVIEW_FORMAT);
    assert!(saved.structure.is_excluded(&slug("draft-cut")));
    assert_eq!(saved.structure.section(&slug("draft-cut")).unwrap().hint, Some(CollationHint::Chapter));
    assert_eq!(saved.manuscript_word_count(), 3);
    assert_eq!(saved.section_word_count(&slug("draft-cut")), 0);
    ws.read_with(cx, |ws, cx| assert_eq!(ws.word_counts(cx).manuscript, 3));

    cx.dispatch_action(UndoBinder);
    cx.run_until_parked();
    let restored = Project::open(&root).unwrap();
    assert!(!restored.structure.is_excluded(&slug("draft-cut")));
    assert_eq!(restored.manuscript_word_count(), 7);
    ws.read_with(cx, |ws, cx| assert_eq!(ws.word_counts(cx).manuscript, 7));
}

#[gpui::test]
fn visible_break_persists_and_supports_binder_undo(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let id = slug("untitled-scene");
    ws.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::Document(id.clone()), cx));
    cx.dispatch_action(crate::workspace::ToggleVisibleBreak);
    cx.run_until_parked();
    assert!(Project::open(&root).unwrap().document(&id).unwrap().meta().visible_break);
    cx.dispatch_action(UndoBinder);
    cx.run_until_parked();
    assert!(!Project::open(&root).unwrap().document(&id).unwrap().meta().visible_break);
}

#[gpui::test]
fn item_settings_save_and_undo_document_changes_together(cx: &mut TestAppContext) {
    use crate::workspace::EditItemSettings;
    use longhand_core::structure::Opening;
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let id = slug("untitled-scene");
    ws.update_in(cx, |ws, window, cx| {
        ws.set_inspector_shown(true, window, cx);
        ws.select_in_binder(&BinderRef::Document(id.clone()), cx);
    });
    cx.run_until_parked();
    let before = Project::open(&root).unwrap();
    let section = before.structure.section_of(&id).unwrap().id.clone();
    cx.dispatch_action(EditItemSettings);
    cx.run_until_parked();
    cx.simulate_input("After the door opens");
    click(cx, "item-hint");
    cx.simulate_input("Section");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    click(cx, "item-opening");
    cx.simulate_keystrokes("down down down down enter");
    cx.run_until_parked();
    click(cx, "item-contents");
    click(cx, "item-include");
    click(cx, "item-save");
    let saved = Project::open(&root).unwrap();
    let settings = saved.item_settings(&section).unwrap();
    assert_eq!(settings.title, "After the door opens");
    assert_eq!(settings.hint, Some(CollationHint::Section));
    assert_eq!(settings.opening, Opening::RevealAfterPageTurn);
    assert!(!settings.show_in_contents && settings.excluded);
    assert_eq!(saved.manifest.format, longhand_core::manifest::SECTION_FORMAT);
    cx.dispatch_action(UndoBinder);
    cx.run_until_parked();
    let restored = Project::open(&root).unwrap();
    assert_eq!(restored.item_settings(&section), before.item_settings(&section));
    assert_eq!(restored.manifest.format, before.manifest.format);
}

#[gpui::test]
fn item_settings_cancel_and_folder_title_validation_keep_the_original(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let folder = ws.update(cx, |ws, cx| {
        let id = ws.project.new_folder("Outer", None, None, None).unwrap();
        ws.structure_changed(cx);
        ws.select_in_binder(&BinderRef::Section(id.clone()), cx);
        id
    });
    cx.dispatch_action(crate::workspace::EditItemSettings);
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a backspace enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("item-save").is_some());
    cx.simulate_input("Edited");
    click(cx, "item-include");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let saved = Project::open(&root).unwrap();
    assert_eq!(saved.structure.section(&folder).unwrap().title, "Outer");
    assert!(!saved.structure.is_excluded(&folder));
}

#[gpui::test]
fn inspector_item_fields_edit_folder_only(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    ws.update_in(cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    cx.run_until_parked();
    click(cx, "binder-row-section:chapter-1");
    click(cx, "inspector-title");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("The fog");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    click(cx, "inspector-opening");
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    let saved = Project::open(&root).unwrap();
    let folder = saved.structure.section(&slug("chapter-1")).unwrap();
    assert_eq!(folder.title, "The fog");
    assert_eq!(folder.opening, longhand_core::structure::Opening::Continue);
    assert_eq!(saved.document(&slug("untitled-scene")).unwrap().meta().title, longhand_core::scene::UNTITLED);
    click(cx, "binder-row-scene:untitled-scene");
    click(cx, "binder-row-section:chapter-1");
    click(cx, "inspector-title");
    cx.simulate_keystrokes("end");
    cx.simulate_input(" lifts");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.structure.section(&slug("chapter-1")).unwrap().title, "The fog lifts");
}

#[gpui::test]
fn inspector_item_fields_edit_the_open_document(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    ws.update_in(cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    cx.run_until_parked();
    let controls = ["inspector-title", "inspector-hint", "inspector-synopsis", "inspector-opening"];
    let positions = controls.map(|key| cx.debug_bounds(key).unwrap().origin.y);
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    for tip in [
        "field-tip-Collation hint",
        "field-tip-Threads",
        "field-tip-Opening",
        "field-tip-Show in contents",
        "field-tip-Include in draft",
    ] {
        assert!(cx.debug_bounds(tip).is_some(), "{tip}");
    }
    click(cx, "inspector-title");
    cx.simulate_input("Harbour");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    click(cx, "inspector-hint");
    cx.simulate_input("Section");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let saved = Project::open(&root).unwrap();
    let section = saved.structure.section_of(&slug("untitled-scene")).unwrap();
    assert_eq!(section.title, "Harbour");
    assert_eq!(section.hint, Some(CollationHint::Section));
}

#[gpui::test]
fn opening_picker_and_contents_toggle_support_undo(cx: &mut TestAppContext) {
    use longhand_core::structure::Opening;
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let id = ws.update(cx, |ws, cx| {
        let id = ws.project.new_folder("Outer", None, None, None).unwrap();
        ws.structure_changed(cx);
        ws.select_in_binder(&BinderRef::Section(id.clone()), cx);
        id
    });
    cx.dispatch_action(crate::workspace::SetOpening);
    cx.run_until_parked();
    cx.simulate_input("Reveal after page turn");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::ToggleContents);
    cx.run_until_parked();
    let saved = Project::open(&root).unwrap();
    let section = saved.structure.section(&id).unwrap();
    assert_eq!(section.opening, Opening::RevealAfterPageTurn);
    assert!(!section.show_in_contents);
    cx.dispatch_action(UndoBinder);
    cx.run_until_parked();
    assert!(Project::open(&root).unwrap().structure.section(&id).unwrap().show_in_contents);
    cx.dispatch_action(UndoBinder);
    cx.run_until_parked();
    assert_eq!(Project::open(&root).unwrap().structure.section(&id).unwrap().opening, Opening::Edition);
}

#[gpui::test]
fn set_hint_allows_volume_and_nested_act_inside_act(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    ws.update_in(cx, |ws, _, cx| {
        let outer = ws.project.new_folder("Outer", None, None, Some(CollationHint::Act)).unwrap();
        let inner = ws.project.new_folder("Inner", Some(&outer), None, None).unwrap();
        ws.project.new_document("Beat", Some(&inner), None, None, "Nested act prose.", |_| {}).unwrap();
        ws.structure_changed(cx);
    });
    cx.run_until_parked();

    cx.simulate_keystrokes("ctrl-1");
    ws.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::Section(slug("inner")), cx));
    cx.dispatch_action(SetHint);
    cx.run_until_parked();
    cx.simulate_input("Act");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();

    let saved = Project::open(&root).unwrap();
    assert!(saved.problems.is_empty(), "{:?}", saved.problems);
    assert_eq!(saved.structure.section(&slug("inner")).unwrap().hint, Some(CollationHint::Act));
}

#[gpui::test]
fn collate_dialog_applies_ephemeral_overrides_without_editing_structure(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(960.)));
    ws.update_in(cx, |ws, _, cx| {
        let first = ws.project.structure.documents().next().unwrap().clone();
        ws.project.save_document_prose(&first, "Opening prose.").unwrap();
        let ch2 = ws.project.new_folder("Second", None, None, None).unwrap();
        ws.project.new_document("Later", Some(&ch2), None, None, "Second prose.", |_| {}).unwrap();
        ws.structure_changed(cx);
    });
    cx.run_until_parked();

    let before = fs::read_to_string(root.join("manuscript/structure.toml")).unwrap();
    cx.dispatch_action(OpenCollate);
    cx.run_until_parked();
    assert!(cx.debug_bounds("dialog-0").is_some(), "Collate dialog opened");
    click(cx, "collate-export");
    assert!(ws.read_with(cx, |ws, _| ws.export_dialog.is_some()), "Export dialog opened from Collate");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join("manuscript/structure.toml")).unwrap(), before);
}
