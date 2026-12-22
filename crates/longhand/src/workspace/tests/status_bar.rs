//! The status bar's parts open what they count: the word counts Progress,
//! a problem count the list of problems.

use gpui::{Modifiers, TestAppContext};
use gpui_kit::component::WindowExt as _;
use longhand_core::project::Problem;

use super::setup_with_root;

#[gpui::test]
fn clicking_the_word_counts_opens_progress(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let counts = cx.debug_bounds("word-counts").expect("the word counts are drawn");
    cx.simulate_click(counts.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)), "Progress opens as a modal");
    workspace.read_with(cx, |ws, _| {
        assert!(ws.progress_view().is_some());
        assert!(ws.open_scene_id().is_some(), "the open scene stays in the pane behind the modal");
    });
}

#[gpui::test]
fn problem_counts_open_the_list_of_problems(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    assert!(cx.debug_bounds("config-problems").is_none(), "no problems, nothing in the status bar");
    assert!(cx.debug_bounds("file-problems").is_none());

    cx.update(|_, cx| {
        let keymaps = cx.global_mut::<crate::keymap::Keymaps>();
        keymaps.problems.push("/home/me/.config/longhand/keymap.toml: “ctrl-q” = “nope”: no such command".into());
        crate::keymap::set_config_problem(Some("/home/me/.config/longhand/config.toml: unknown key `fonts`".into()), cx);
    });
    workspace.update(cx, |ws, cx| {
        let path = root.join("story/events/storm.toml");
        ws.project.problems.push(Problem { path, message: "expected `=`".into() });
        cx.notify();
    });
    cx.run_until_parked();
    let config = cx.debug_bounds("config-problems").expect("2 config problems");
    assert!(cx.debug_bounds("file-problems").is_some(), "1 file problem");
    let problems = workspace.read_with(cx, |_, cx| super::super::status_bar::config_problems(cx));
    let files: Vec<&str> = problems.iter().map(|(file, _)| file.as_ref()).collect();
    assert_eq!(files, ["/home/me/.config/longhand/config.toml", "/home/me/.config/longhand/keymap.toml"]);
    assert_eq!(problems[0].1.as_ref(), "unknown key `fonts`");

    cx.simulate_click(config.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)), "the list opens");
    assert!(cx.debug_bounds("problems-list").is_some());
}

#[gpui::test]
fn issues_button_opens_bottom_panel_to_project_review(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Nobody was waitng.");
    cx.executor().advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    let issues = cx.debug_bounds("diagnostic-count").expect("the issues button is drawn");
    cx.simulate_click(issues.center(), Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.show_bottom_panel);
        assert_eq!(ws.bottom_panel.read(cx).tab(), crate::bottom_panel::Tab::Review);
        assert!(matches!(
            ws.bottom_panel.read(cx).selected_review(),
            Some(crate::bottom_panel::ReviewItem::Diagnostic(_))
        ));
    });
}

#[gpui::test]
fn search_button_opens_bottom_panel_to_search(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let search = cx.debug_bounds("search-open").expect("the search button is drawn");
    cx.simulate_click(search.center(), Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.show_bottom_panel);
        assert_eq!(ws.bottom_panel.read(cx).tab(), crate::bottom_panel::Tab::Search);
    });
}

#[gpui::test]
fn history_button_opens_full_page_history_view(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let previous = workspace.read_with(cx, |ws, _| ws.pane.target().cloned());
    let history = cx.debug_bounds("history-open").expect("the history button is drawn");
    cx.simulate_click(history.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("history-view").is_some(), "full-page History is shown");
    assert!(cx.debug_bounds("bottom-tab-history").is_none(), "History tab is removed from bottom panel");
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.pane.target(), Some(&crate::binder::BinderRef::History));
    });
    let history = cx.debug_bounds("history-open").expect("the history button is still drawn");
    cx.simulate_click(history.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("history-view").is_none(), "clicking History again closes it");
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.pane.target(), previous.as_ref());
    });
}
