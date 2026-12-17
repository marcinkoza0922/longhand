//! Writing guidance in the app, sharing and dealing with concurrent edits.

use std::fs;

use gpui::{TestAppContext, VisualTestContext};
use longhand_core::generated::AGENTS_SECTION;

use super::setup_with_root;
use crate::workspace::editorial::{OpenAgentInstructions, OpenStandingInstructions, OpenStyleSheet};

fn press(selector: &'static str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn write_preview_and_save_style_sheet(cx: &mut TestAppContext) {
    let (_dir, root, _workspace, cx) = setup_with_root(cx);
    cx.dispatch_action(OpenStyleSheet);
    cx.run_until_parked();
    assert!(!root.join("editorial").exists());
    cx.simulate_input("One **harbourmaster**.");
    press("guide-copy", cx);
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|dir| Some(dir.join("Style.md")));
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join("exports/Style.md")).unwrap(), "One **harbourmaster**.");
    assert!(!root.join("editorial").exists());
    press("guide-preview", cx);
    press("guide-preview", cx);
    press("guide-save", cx);
    assert_eq!(fs::read_to_string(root.join("editorial/style.md")).unwrap(), "One **harbourmaster**.");
    assert!(!root.join("editorial/instructions.md").exists());
}

#[gpui::test]
fn editorial_filter_opens_with_enter(cx: &mut TestAppContext) {
    let (_dir, root, _workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-1 ctrl-f");
    cx.simulate_input("standing instructions");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter enter");
    cx.run_until_parked();
    cx.simulate_input("Mara is reliable.");
    press("guide-save", cx);
    assert_eq!(fs::read_to_string(root.join("editorial/instructions.md")).unwrap(), "Mara is reliable.");
}

#[gpui::test]
fn conflict_retains_the_editor_and_disk_text(cx: &mut TestAppContext) {
    let (_dir, root, _workspace, cx) = setup_with_root(cx);
    cx.dispatch_action(OpenStandingInstructions);
    cx.run_until_parked();
    cx.simulate_input("Narrator forgets dates.");
    fs::create_dir_all(root.join("editorial")).unwrap();
    let file = root.join("editorial/instructions.md");
    fs::write(&file, "Outside edit").unwrap();
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("guide-message").is_some());
    assert_eq!(fs::read_to_string(&file).unwrap(), "Outside edit");
    fs::remove_file(&file).unwrap();
    press("guide-save", cx);
    assert_eq!(fs::read_to_string(file).unwrap(), "Narrator forgets dates.");
}

#[gpui::test]
fn managed_text_and_tail_survive_editing_the_head(cx: &mut TestAppContext) {
    let (_dir, root, _workspace, cx) = setup_with_root(cx);
    let path = root.join("AGENTS.md");
    let original = format!("{AGENTS_SECTION}\r\nKeep my tail.  ");
    fs::write(&path, &original).unwrap();
    cx.dispatch_action(OpenAgentInstructions);
    cx.run_until_parked();
    cx.simulate_input("My own text");
    press("guide-save", cx);
    assert_eq!(fs::read_to_string(path).unwrap(), format!("My own text{original}"));
}

#[gpui::test]
fn prepare_a_brief_and_copy_a_check_under_a_fresh_id(cx: &mut TestAppContext) {
    let (_dir, root, _workspace, cx) = setup_with_root(cx);
    cx.dispatch_action(crate::workspace::checks::OpenEditorialChecks);
    press("check-example-0", cx);
    press("check-save", cx);
    let path = root.join("editorial/checks/earth-references.md");
    let original = fs::read_to_string(&path).unwrap();
    assert!(original.contains("Trojan horse"));
    press("copy-brief", cx);
    let brief = cx.read_from_clipboard().unwrap().text().unwrap();
    assert!(brief.contains("Trojan horse") && brief.contains("untitled-scene"));
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(original.replace("horse", "story")));
    press("check-paste", cx);
    press("check-save", cx);
    let second = root.join("editorial/checks/earth-references-2.md");
    assert!(fs::read_to_string(second).unwrap().contains("Trojan story"));
    assert_eq!(fs::read_to_string(path).unwrap(), original);
}

#[gpui::test]
fn checked_concern_uses_the_writers_selection(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("The Trojan horse.");
    super::select(&workspace, 4..16, cx);
    cx.dispatch_action(crate::workspace::checks::OpenEditorialChecks);
    press("check-example-0", cx);
    press("check-save", cx);
    press("check-finding", cx);
    cx.simulate_input("An unexpected place name.");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        let finding = ws.project.findings()[0].finding();
        assert_eq!(finding.check.as_ref().unwrap().id.as_str(), "earth-references");
        assert_eq!(finding.author, "human");
        assert_eq!(finding.passages[0].quote, "Trojan horse");
    });
}
