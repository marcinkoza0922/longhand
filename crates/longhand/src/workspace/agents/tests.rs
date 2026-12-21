//! The launcher in a real workspace, without opening a real client.

use std::fs;

use gpui::{Modifiers, TestAppContext};
use gpui_kit::component::WindowExt as _;

use super::{ChooseAgent, OpenAgent, Selection, Target, preferences};
use crate::config::Config;
use crate::workspace::tests::setup_with_root;

#[gpui::test]
fn first_use_and_escape_do_not_write_files(cx: &mut TestAppContext) {
    let (_dir, root, _ws, cx) = setup_with_root(cx);
    let button = cx.debug_bounds("open-agent").expect("visible in the status bar");
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("agent-target").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    assert!(!root.join(".agents").exists());
    assert_eq!(cx.update(|_, cx| preferences(cx).default), None);
    cx.dispatch_action(ChooseAgent);
    cx.run_until_parked();
    assert!(cx.debug_bounds("agent-target").is_some(), "workspace focus returned");
}

#[gpui::test]
fn missing_default_can_be_prepared_without_starting_it(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.update(|_, cx| {
        let prefs = &mut cx.global_mut::<Config>().agents;
        prefs.default = Some("pi".into());
        prefs.paths = vec!["pi=/absent/pi".into()];
    });
    cx.dispatch_action(OpenAgent);
    cx.run_until_parked();
    assert!(!root.join(".pi").exists());
    let button = cx.debug_bounds("setup-agent").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    assert!(root.join(".pi/mcp.json").is_file());
    assert!(root.join(".agents/skills/longhand-editorial/SKILL.md").is_file());
    assert!(!ws.read_with(cx, |ws, _| ws.agent_launching));
}

#[gpui::test]
fn hide_button_keeps_action_and_malformed_settings_block_setup(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    fs::create_dir(root.join(".codex")).unwrap();
    let file = root.join(".codex/config.toml");
    fs::write(&file, "[").unwrap();
    ws.update(cx, |_, cx| {
        let prefs = &mut cx.global_mut::<Config>().agents;
        prefs.default = Some("codex".into());
        prefs.hide_button = true;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("choose-agent").is_none());
    cx.dispatch_action(ChooseAgent);
    cx.run_until_parked();
    let button = cx.debug_bounds("setup-agent").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
    assert!(!root.join(".agents").exists());
    assert_eq!(fs::read_to_string(file).unwrap(), "[");
}

#[gpui::test]
fn an_unsaved_editorial_draft_in_the_other_pane_stops_setup(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let style = crate::binder::BinderRef::parse("editorial:style").unwrap();
    ws.update_in(cx, |ws, w, cx| ws.open_to_side(style, w, cx));
    cx.run_until_parked();
    cx.simulate_input("Private draft");
    cx.simulate_keystrokes("f6");
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        let selection = Selection::new(Target::find("codex").unwrap(), &root, preferences(cx));
        assert!(ws.prepare_agent(&selection, false, false, cx).is_err());
        assert!(ws.beside_unsaved());
    });
    assert!(!root.join("editorial").exists() && !root.join(".agents").exists());
}

#[gpui::test]
fn remember_only_after_open_and_guard_against_a_second_click(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    ws.update(cx, |ws, cx| {
        let prefs = &mut cx.global_mut::<Config>().agents;
        prefs.program = std::env::current_exe().unwrap().display().to_string();
        prefs.arguments = vec!["--exact".into(), "launcher::tests::record_handoff".into()];
        let selection = Selection::new(Target::find("custom-desktop").unwrap(), &root, preferences(cx));
        ws.prepare_agent(&selection, false, true, cx).unwrap();
        assert_eq!(preferences(cx).default, None);
        let selection = Selection::new(selection.target, &root, preferences(cx));
        ws.prepare_agent(&selection, true, true, cx).unwrap();
        assert!(ws.prepare_agent(&selection, true, true, cx).is_err());
    });
    cx.run_until_parked();
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| preferences(cx).default).as_deref(),
        Some("custom-desktop")
    );
    cx.dispatch_action(OpenAgent);
    cx.run_until_parked();
    assert!(ws.read_with(cx, |ws, _| ws.agent_launching));
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
}

#[gpui::test]
fn switch_and_copy_a_profile_entry_without_changing_the_default(cx: &mut TestAppContext) {
    let (_dir, root, _ws, cx) = setup_with_root(cx);
    cx.update(|_, cx| cx.global_mut::<Config>().agents.default = Some("codex".into()));
    let arrow = cx.debug_bounds("choose-agent").unwrap();
    cx.simulate_click(arrow.center(), Modifiers::none());
    cx.run_until_parked();
    let select = cx.debug_bounds("agent-target").unwrap();
    cx.simulate_click(select.center(), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_input("Hermes");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let copy = cx.debug_bounds("copy-agent-settings").unwrap();
    cx.simulate_click(copy.center(), Modifiers::none());
    cx.run_until_parked();
    let snippet = cx.read_from_clipboard().unwrap().text().unwrap();
    assert!(
        snippet.contains("mcp_servers:") && snippet.contains("${workspaceFolder}"),
        "{snippet}"
    );
    assert!(!root.join(".agents").exists());
    assert_eq!(cx.update(|_, cx| preferences(cx).default).as_deref(), Some("codex"));
}
