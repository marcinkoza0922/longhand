//! What the command palette lists with nothing typed, and the commands that
//! can't run where the writer is.

use gpui::{Entity, TestAppContext, VisualTestContext};

use super::{select, setup_with_root};
use crate::workspace::Workspace;

/// Open the palette and read what it lists: each heading and its rows, a
/// dimmed one in brackets.
fn listed(cx: &mut VisualTestContext) -> Vec<(Option<String>, Vec<String>)> {
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    crate::picker::testing::listed(cx)
}

fn section(listed: &[(Option<String>, Vec<String>)], heading: &str) -> Vec<String> {
    listed.iter().find(|(h, _)| h.as_deref() == Some(heading)).map(|(_, rows)| rows.clone()).unwrap_or_default()
}

fn run(title: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_input(title);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

fn notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string()))
}

#[gpui::test]
fn familiar_searches_find_the_renamed_views(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup_with_root(cx);
    for (query, expected) in [
        ("go to scene", "Go to manuscript item…"),
        ("go to file", "Go to manuscript item…"),
        ("read", "Continuous draft"),
        ("Read the manuscript", "Continuous draft"),
        ("reading mode", "Reading mode"),
        ("preview", "Reading mode"),
        ("summary", "Edit scene synopsis"),
        ("status", "Change scene status…"),
        ("last scene", "Go to last document"),
        ("table", "Show whole manuscript as table"),
        ("cards", "Show whole manuscript as cards"),
        ("todo", "Show draft marks…"),
        ("new character", "New entry…"),
        ("pdf", "Export…"),
        ("next scene", "Next document"),
        ("issues", "Open issues"),
        ("split", "Split pane…"),
        ("go to note", "Go to note…"),
        ("research", "Go to research…"),
        ("review", "Open issues"),
        ("review proposals", "Open issues"),
    ] {
        cx.simulate_keystrokes("ctrl-shift-p");
        cx.run_until_parked();
        cx.simulate_input(query);
        cx.run_until_parked();
        let rows = crate::picker::testing::rows(cx);
        assert_eq!(rows.first().map(String::as_str), Some(expected), "search for {query}");
        cx.simulate_keystrokes("escape");
    }
}

#[gpui::test]
fn scene_commands_open_and_focus_the_inspector_fields(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    run("summary", cx);
    workspace.update_in(cx, |ws, w, cx| assert!(ws.inspector.read(cx).editing_synopsis(w, cx)));
    cx.simulate_input("Rain.");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    run("status", cx);
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let meta = ws.inspector.read(cx).scene_meta().unwrap();
        assert_eq!(meta.synopsis, "Rain.");
        assert_eq!(meta.status.label(), "Revised");
    });
}

#[gpui::test]
fn notes_and_research_open_here_without_editing_the_manuscript(cx: &mut TestAppContext) {
    use std::fs;

    let (_dir, root, ws, cx) = setup_with_root(cx);
    for (folder, name) in [("notes", "The ferryman.md"), ("research", "Register.txt"), ("research", "Atlas.pdf")] {
        fs::create_dir_all(root.join(folder)).unwrap();
        fs::write(root.join(folder).join(name), "At sea.").unwrap();
    }
    ws.update_in(cx, |ws, w, cx| ws.refresh_from_disk(w, cx));
    cx.run_until_parked();
    let files = || ["structure.toml", "scenes/untitled-scene.html"]
        .map(|path| fs::read(root.join("manuscript").join(path)).unwrap());
    let before = files();
    for (query, title, expected) in [
        ("go to note", "ferry", "note:The ferryman.md"),
        ("research", "register", "research-page:Register.txt"),
        ("research", "atlas", "research:Atlas.pdf"),
    ] {
        run(query, cx);
        cx.simulate_input(title);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| {
            assert!(ws.beside.is_none());
            assert_eq!(ws.pane.target().unwrap().id().as_ref(), expected);
        });
        cx.simulate_keystrokes("alt-left");
        cx.run_until_parked();
        assert_eq!(files(), before);
    }
}

#[gpui::test]
fn split_always_offers_a_pane_at_the_start_middle_and_end(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Ship");
    let order = std::fs::read(root.join("manuscript/structure.toml")).unwrap();
    for offset in [0, 1, 4] {
        select(&workspace, offset..offset, cx);
        run("split", cx);
        assert!(!crate::picker::testing::rows(cx).is_empty());
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(super::editor_text(&workspace, cx), "Ship");
        assert_eq!(std::fs::read(root.join("manuscript/structure.toml")).unwrap(), order);
    }
}

#[gpui::test]
fn the_palette_toggles_each_toolbar(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    for (command, expected) in [
        ("Toggle formatting toolbar", (true, false)),
        ("Toggle editorial toolbar", (true, true)),
        ("Toggle formatting toolbar", (false, true)),
        ("Toggle editorial toolbar", (false, false)),
    ] {
        run(command, cx);
        let settings = workspace.read_with(cx, |ws, _| ws.toolbars);
        assert_eq!((settings.hide_formatting, settings.hide_editorial), expected);
    }
}

#[gpui::test]
fn the_palette_starts_with_what_fits(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Gulls.");
    let first = listed(cx);
    let headings: Vec<_> = first.iter().filter_map(|(h, _)| h.as_deref()).collect();
    assert_eq!(headings, ["Find and go to", "Suggested", "All commands"], "nothing was used yet");
    assert_eq!(
        section(&first, "Find and go to"),
        ["Go to manuscript item…", "Go to entry…", "Find in project", "Search the manual…"]
    );
    assert_eq!(section(&first, "Suggested"), ["New document…", "Toggle focus mode"]);
    cx.simulate_keystrokes("escape");
    select(&workspace, 1..2, cx);
    assert!(section(&listed(cx), "Suggested").contains(&"Add comment…".to_owned()));
    cx.simulate_keystrokes("escape");

    for title in ["toggle binder", "toggle inspector", "toggle binder", "zoom in", "zoom out", "reset zoom", "toggle focus mode"] {
        run(title, cx);
    }
    let then = listed(cx);
    assert_eq!(
        section(&then, "Recent"),
        ["Toggle focus mode", "Reset zoom", "Zoom out", "Zoom in", "Toggle binder"],
        "five, the last used first"
    );
    assert!(!section(&then, "Suggested").contains(&"Toggle focus mode".to_owned()), "listed above already");
}

#[gpui::test]
fn choosing_manuscript_search_opens_the_picker_and_moves_the_command_to_recent(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Gulls.");
    cx.simulate_keystrokes("ctrl-p");
    cx.run_until_parked();
    let manuscript = crate::picker::testing::rows(cx);
    assert!(!manuscript.is_empty());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    listed(cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(crate::picker::testing::rows(cx), manuscript);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let next = listed(cx);
    assert_eq!(section(&next, "Recent"), ["Go to manuscript item…"]);
    assert!(!section(&next, "Find and go to").iter().any(|row| row == "Go to manuscript item…"));
}

#[gpui::test]
fn commands_that_cannot_run_are_dimmed_and_last(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Gulls quarrelled.");
    let all = section(&listed(cx), "All commands");
    let dimmed = all.iter().position(|row| row.starts_with('(')).unwrap();
    assert!(all[dimmed..].iter().all(|row| row.starts_with('(')), "after everything that runs: {all:?}");
    for here in ["Bold", "New scene…", "Move to…", "Suggest change…"] {
        assert!(all[..dimmed].contains(&here.to_owned()), "{here} runs in a scene");
    }
    for elsewhere in [
        "(Timeline: switch order (story, reading, both))",
        "(Change entry type…)",
        "(Add comment…)",

        "(Reply to comment…)",
        "(Accept suggestion)",
        "(Reopen scene review)",
        "(Delete issue…)",
    ] {
        assert!(all[dimmed..].contains(&elsewhere.to_owned()), "{elsewhere} can't run in a scene: {all:?}");
    }
}

#[gpui::test]
fn a_dimmed_command_says_where_it_works(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    run("timeline switch lanes", cx);
    let said = notice(&workspace, cx).unwrap_or_default();
    assert!(said.ends_with("works in the timeline."), "{said}");
    run("move entry to group", cx);
    assert_eq!(notice(&workspace, cx).as_deref(), Some("“Change entry type” works on an entry."));
    workspace.read_with(cx, |ws, _| assert!(ws.recent_commands.is_empty(), "they didn't run"));
}

#[gpui::test]
fn suggestions_follow_the_keyboard(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    workspace.update_in(cx, |ws, window, cx| ws.on_focus_binder(&crate::workspace::FocusBinder, window, cx));
    cx.run_until_parked();
    let binder = section(&listed(cx), "Suggested");
    assert!(binder.contains(&"New entry…".to_owned()) && !binder.contains(&"Add comment…".to_owned()), "{binder:?}");
    cx.simulate_keystrokes("escape");
    cx.dispatch_action(crate::workspace::NewThread);
    cx.run_until_parked();
    cx.simulate_input("Inheritance");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let record = section(&listed(cx), "Suggested");
    assert!(record.contains(&"Open the timeline".to_owned()), "{record:?}");
}

/// Whatever the palette offers as runnable, with nothing selected, does
/// something: it never only says what to select first.
#[gpui::test]
fn a_command_that_is_not_dimmed_does_not_ask_for_a_selection(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Gulls quarrelled.");
    select(&workspace, 0..0, cx);
    let all = section(&listed(cx), "All commands");
    cx.simulate_keystrokes("escape");
    for title in ["Edit type", "Choose note template…", "Move note to Codex…", "Restore selected version…", "Dismiss issue…"] {
        assert!(all.contains(&format!("({title})")), "{title} is dimmed: {all:?}");
    }
}
