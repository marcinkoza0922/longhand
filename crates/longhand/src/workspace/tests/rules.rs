//! The writer previews before saving, follows matches into live text,
//! and opts in to checks on the current scene.

use std::fs;
use std::time::Duration;

use gpui::{Modifiers, TestAppContext, VisualTestContext};
use longhand_core::rules::{self, Rules};

use super::{editor_text, setup_with_root};
use crate::workspace::rules::OpenRules;

const SPELLING: &str = r#"# Keep
[[rule]]
id = "port"
name = "Compound noun"
kind = "spelling"
pattern = "harbour master"
preferred = "harbourmaster"
"#;

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    cx.run_until_parked();
    let b = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}"));
    cx.simulate_click(b.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn preview_then_save_suggest_and_undo_without_losing_emphasis(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let text = "A *harbour master*.";
    cx.simulate_input(text);
    cx.run_until_parked();
    cx.dispatch_action(OpenRules);
    click(cx, "rule-advanced");
    cx.simulate_input(SPELLING);
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("rule-suggest").is_some());
    assert!(rules::read(&root).unwrap().is_none());
    click(cx, "rule-save");
    assert!(rules::read(&root).unwrap().unwrap().starts_with("# Keep"));
    click(cx, "rule-suggest");
    assert_eq!(editor_text(&ws, cx), text);
    ws.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        let (note, range) = editor.annotations().iter().next().unwrap();
        assert_eq!(note.replacement.as_deref(), Some("harbourmaster"));
        assert_eq!(&text[range.unwrap().clone()], "harbour master");
    });
    cx.simulate_keystrokes("ctrl-alt-a");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "A *harbourmaster*.");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), text);
}

#[gpui::test]
fn style_selection_and_exceptions_save_only_after_request(cx: &mut TestAppContext) {
    let (_dir, root, _ws, cx) = setup_with_root(cx);
    cx.simulate_input("Ship ship.");
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::editorial::OpenStyleSheet);
    cx.run_until_parked();
    cx.simulate_input("Ship");
    cx.simulate_keystrokes("ctrl-a");
    click(cx, "guide-rule");
    click(cx, "rule-check");
    assert!(cx.debug_bounds("rule-ignore").is_some());
    assert!(!root.join("editorial").exists());
    click(cx, "rule-save");
    click(cx, "rule-ignore");
    let saved = Rules::parse(&rules::read(&root).unwrap().unwrap()).unwrap();
    assert_eq!(saved.rules[0].pattern, "Ship");
    assert_eq!(saved.ignored.len(), 1);
    assert_eq!(saved.ignored[0].anchor.quote, "Ship");
    assert!(!root.join("editorial/style.md").exists());
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    assert!(cx.debug_bounds("guide-save").is_some());
}

#[gpui::test]
fn stats_work_without_rules_and_the_optional_scene_check_obeys_clean_page(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.dispatch_action(crate::workspace::marks::ToggleCleanPage);
    cx.run_until_parked();
    cx.simulate_input("A long long night. Daylight.");
    cx.run_until_parked();
    cx.dispatch_action(OpenRules);
    click(cx, "rule-check");
    for tab in ["rules-Totals", "rules-Words", "rules-Phrases", "rules-Repeated neighbours", "rules-Sentences"] {
        click(cx, tab);
        assert!(cx.debug_bounds("rule-stat-0").is_some(), "{tab}");
    }
    click(cx, "rule-live");
    click(cx, "rule-stat-0");
    ws.read_with(cx, |ws, cx| assert_eq!(ws.annotated_editor(cx).unwrap().read(cx).selection(cx), 0..18));
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(cx.debug_bounds("rule-status").is_some());
    click(cx, "rule-status");
    assert!(cx.debug_bounds("rules-report").is_some());
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::marks::ToggleCleanPage);
    cx.run_until_parked();
    assert!(cx.debug_bounds("rule-status").is_none());
    assert!(rules::read(&root).unwrap().is_none());
}

#[gpui::test]
fn invalid_regex_and_concurrent_change_leave_the_file_intact(cx: &mut TestAppContext) {
    let (_dir, root, _ws, cx) = setup_with_root(cx);
    cx.dispatch_action(OpenRules);
    click(cx, "rule-advanced");
    cx.simulate_input(&SPELLING.replace("spelling", "regex").replace("harbour master", "("));
    click(cx, "rule-check");
    assert!(cx.debug_bounds("rules-message").is_some());
    click(cx, "rule-save");
    assert!(!root.join(rules::RULES_FILE).exists());
    click(cx, "rules-Rules");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input(SPELLING);
    fs::create_dir_all(root.join("editorial")).unwrap();
    fs::write(root.join(rules::RULES_FILE), "# other editor").unwrap();
    click(cx, "rule-save");
    assert_eq!(rules::read(&root).unwrap().unwrap(), "# other editor");
}

#[gpui::test]
fn external_edit_between_preview_and_click_cannot_receive_a_stale_suggestion(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("A harbour master.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    rules::save(&root, None, SPELLING).unwrap();
    cx.dispatch_action(OpenRules);
    click(cx, "rule-check");
    let file = root.join(super::SCENE);
    let saved = fs::read_to_string(&file).unwrap();
    fs::write(&file, saved.replace("harbour master", "captain")).unwrap();
    click(cx, "rule-suggest");
    assert!(cx.debug_bounds("rules-message").is_some());
    assert!(cx.debug_bounds("rule-suggest").is_none());
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "A captain.");
    ws.read_with(cx, |ws, cx| {
        assert!(ws.annotated_editor(cx).unwrap().read(cx).annotations().iter().next().is_none());
    });
}

#[gpui::test]
fn phrase_form_previews_without_writing_and_keeps_comments_on_save(cx: &mut TestAppContext) {
    let (_dir, root, _ws, cx) = setup_with_root(cx);
    rules::save(&root, None, "# House rules").unwrap();
    cx.simulate_input("A harbour master.");
    cx.dispatch_action(OpenRules);
    cx.run_until_parked();
    cx.simulate_input("harbour master");
    click(cx, "rule-preferred");
    cx.simulate_input("harbourmaster");
    click(cx, "rule-check");
    assert!(cx.debug_bounds("rule-suggest").is_some());
    assert_eq!(rules::read(&root).unwrap().unwrap(), "# House rules");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let file = rules::read(&root).unwrap().unwrap();
    assert!(file.starts_with("# House rules"));
    let rules = Rules::parse(&file).unwrap();
    assert_eq!(rules.rules.len(), 1);
    assert_eq!(rules.rules[0].pattern, "harbour master");
    assert_eq!(rules.rules[0].preferred.as_deref(), Some("harbourmaster"));
}

#[gpui::test]
fn frequent_phrase_opens_its_sentence_after_emphasis(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    let text = "A *quiet* port. Long night, long night.";
    cx.simulate_input(text);
    cx.run_until_parked();
    cx.dispatch_action(OpenRules);
    click(cx, "rule-check");
    click(cx, "rules-Phrases");
    click(cx, "rule-stat-0");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        let range = ws.annotated_editor(cx).unwrap().read(cx).selection(cx);
        assert_eq!(&text[range], "Long night, long night.");
    });
}

#[gpui::test]
fn leaving_a_rule_asks_before_discard_and_escape_keeps_the_phrase(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.dispatch_action(OpenRules);
    cx.run_until_parked();
    cx.simulate_input("often");
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert!(cx.update(gpui_kit::component::WindowExt::has_active_dialog));
    cx.simulate_keystrokes("escape escape");
    cx.run_until_parked();
    assert!(rules::read(&root).unwrap().is_none());
    assert!(!ws.update(cx, |ws, cx| ws.save_all_to_leave(cx)));
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let saved = Rules::parse(&rules::read(&root).unwrap().unwrap()).unwrap();
    assert_eq!(saved.rules[0].pattern, "often");
}

#[gpui::test]
fn no_source_scene_requires_an_explicit_scope(cx: &mut TestAppContext) {
    let (_dir, root, _ws, cx) = setup_with_root(cx);
    cx.dispatch_action(crate::workspace::editorial::OpenStyleSheet);
    cx.run_until_parked();
    cx.dispatch_action(OpenRules);
    click(cx, "rule-check");
    assert!(cx.debug_bounds("rules-message").is_some());
    assert!(cx.debug_bounds("rules-report").is_none());
    assert!(rules::read(&root).unwrap().is_none());
}
