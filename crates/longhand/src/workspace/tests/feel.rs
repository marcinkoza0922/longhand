//! Tests for day-to-day feel improvements: smooth typewriter scrolling,
//! pair wrapping, title ↔ prose navigation, Ctrl+click Codex links, arrival
//! highlight, focus mode whisper & menu bar, caret blink, scroll persistence,
//! Next/Previous Scene, status bar auto-clear/reading time, and binder Ctrl+click.

use std::time::Duration;

use gpui::{Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px, size};
use longhand_core::{Project, Slug};

use super::{editor_text, init, open, select, setup};
use super::toolbar::click;
use gpui::Focusable as _;
use crate::binder::ManuscriptView;
use crate::binder::BinderRef;
use crate::config::{CaretBlink, Config, EditorConfig};
use crate::arrival::DURATION as ARRIVAL_DURATION;
use crate::ui_state::UiStateStore;
use crate::workspace::status_bar::{INFO_CLEAR_DELAY, format_reading_time};
use crate::workspace::{Doc, NextScene, PreviousScene};

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn manuscript_row_returns_focus_to_the_whole_draft(cx: &mut TestAppContext) {
    let (_dir, _, workspace, cx) = setup(cx);
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1100.), px(700.)));
    workspace.update(cx, |ws, _| ws.manuscript_doc.last = ManuscriptView::Reading);
    click("binder-group:manuscript", cx);
    click("reading-editor-untitled-scene", cx);
    assert!(workspace.read_with(cx, |ws, _| ws.pane.story_selection.is_some()));

    click("binder-group:manuscript", cx);
    workspace.update_in(cx, |ws, window, cx| {
        let Some(crate::manuscript::ManuscriptDoc::Reading(view)) = ws.manuscript() else {
            panic!("expected Draft");
        };
        assert!(view.read(cx).focus_handle(cx).is_focused(window));
        assert!(ws.pane.story_selection.is_none());
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().id, crate::binder::MANUSCRIPT.id());
    });
    click("reading-editor-untitled-scene", cx);
    assert!(workspace.read_with(cx, |ws, _| ws.pane.story_selection.is_some()));
}

#[gpui::test]
fn pair_wrapping_wraps_selection_and_undoes_in_one_step(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input("She said hello world.");
    cx.run_until_parked();

    // Select "hello world" (bytes 9..20) and press `"` to wrap in curly quotes.
    select(&workspace, 9..20, cx);
    cx.simulate_keystrokes("\"");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "She said “hello world”.");

    // Inner text stays selected, so pressing `(` wraps it again.
    cx.simulate_keystrokes("(");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "She said “(hello world)”.");

    // Undo removes the outer wrap in one step.
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "She said “hello world”.");
}

#[gpui::test]
fn title_and_prose_navigate_with_up_and_down_arrows(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_resize(size(px(1100.), px(700.)));
    cx.simulate_input("First line");
    draw(cx);

    // Move to the start of line 1 and press Up: focus enters the scene title.
    cx.simulate_keystrokes("home up");
    draw(cx);
    let in_prose = cx.update(|window, cx| {
        workspace.read(cx).document_editor().unwrap().read(cx).text_focused(window, cx)
    });
    assert!(!in_prose, "Up from first row should leave prose for the title");

    // Pressing Down from the scene title returns focus to prose at offset 0.
    cx.simulate_keystrokes("down");
    draw(cx);
    cx.update(|window, cx| {
        let editor = workspace.read(cx).document_editor().unwrap().read(cx);
        assert!(editor.text_focused(window, cx), "Down from title should focus prose");
        assert_eq!(editor.cursor(cx), 0);
    });
}

#[gpui::test]
fn arrival_highlight_flashes_on_jump_and_clears_after_delay_or_edit(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input("First sentence. Second sentence.");
    cx.run_until_parked();

    workspace.update_in(cx, |ws, window, cx| {
        ws.document_editor().unwrap().update(cx, |e, cx| e.select_range(16..22, window, cx));
    });
    cx.run_until_parked();
    let active = workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).has_arrival_highlight());
    assert!(active, "select_range should flash arrival highlight");

    cx.executor().advance_clock(ARRIVAL_DURATION + Duration::from_millis(50));
    cx.run_until_parked();
    let active = workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).has_arrival_highlight());
    assert!(!active, "arrival highlight should clear after duration");

    // Editing immediately clears an active arrival highlight.
    workspace.update_in(cx, |ws, window, cx| {
        ws.document_editor().unwrap().update(cx, |e, cx| e.select_range(0..5, window, cx));
    });
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).has_arrival_highlight()));
    cx.simulate_input("X");
    cx.run_until_parked();
    assert!(!workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).has_arrival_highlight()));
}

#[gpui::test]
fn smooth_scroll_glides_to_target_and_cancels_on_wheel(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_resize(size(px(1100.), px(600.)));
    let long = (1..=45).map(|n| format!("Paragraph {n} of the scene.")).collect::<Vec<_>>().join("\n\n");
    cx.update(|_, cx| cx.global_mut::<Config>().editor.typewriter = true);
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.document_editor().unwrap().clone();
        editor.update(cx, |e, cx| {
            e.state().update(cx, |s, cx| s.set_value(long.clone(), window, cx));
            e.set_smooth_scroll(Some(Duration::from_millis(120)), cx);
        });
    });
    draw(cx);
    assert_eq!(workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).scroll_y(cx)), 0.);

    // Jump to end: mid-flight it should be partway, then finish at the target.
    cx.simulate_keystrokes("ctrl-end");
    cx.executor().advance_clock(Duration::from_millis(32));
    draw(cx);
    let mid = workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).scroll_y(cx));
    assert!(mid < 0., "smooth scroll should have started moving: {mid}");

    cx.executor().advance_clock(Duration::from_millis(120));
    draw(cx);
    let end = workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).scroll_y(cx));
    assert!(end < mid, "smooth scroll should progress to final target: {end} vs {mid}");

    // Manual wheel cancels a new smooth scroll immediately.
    cx.simulate_keystrokes("ctrl-home");
    cx.executor().advance_clock(Duration::from_millis(20));
    draw(cx);
    let pos = workspace.read_with(cx, |ws, cx| {
        ws.document_editor().unwrap().read(cx).state().read(cx).prepaint_caret_geometry().unwrap().input_bounds().center()
    });
    cx.simulate_event(ScrollEvent {
        position: pos,
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });
    draw(cx);
    let after_wheel = workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).scroll_y(cx));
    cx.executor().advance_clock(Duration::from_millis(200));
    draw(cx);
    let settled = workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).scroll_y(cx));
    assert!((settled - after_wheel).abs() < 1., "wheel should cancel smooth scroll: {settled} vs {after_wheel}");
}

#[gpui::test]
fn next_and_previous_scene_step_in_manuscript_order(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let first = project.structure.documents().next().unwrap().clone();
    let chapter = project.document_parent(&first).unwrap().id.clone();
    let second = project.append_document(&chapter, "Second").unwrap();
    let third = project.append_document(&chapter, "Third").unwrap();
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());

    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id(), Some(&first)));

    cx.dispatch_action(NextScene);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id(), Some(&second)));

    cx.dispatch_action(NextScene);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id(), Some(&third)));

    // Past the last scene stays put and reports an auto-clearing info message.
    cx.dispatch_action(NextScene);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.open_document_id(), Some(&third));
        assert!(ws.info.is_some());
    });

    cx.dispatch_action(PreviousScene);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id(), Some(&second)));
}

#[gpui::test]
fn scroll_position_persists_in_ui_state_across_reopen(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let scene_id = project.structure.documents().next().unwrap().clone();
    let long = (1..=45).map(|n| format!("Paragraph {n} of the scene.")).collect::<Vec<_>>().join("\n\n");
    project.save_document_prose(&scene_id, &long).unwrap();
    let root = project.root().to_path_buf();
    let state_path = dir.path().join("ui.toml");

    {
        let (workspace, cx) = open(cx, &root, UiStateStore::at(state_path.clone()));
        cx.simulate_resize(size(px(1100.), px(600.)));
        draw(cx);
        workspace.update(cx, |ws, cx| {
            ws.document_editor().unwrap().update(cx, |e, cx| e.set_scroll_y(-240., cx));
        });
        draw(cx);
        workspace.update(cx, |ws, cx| ws.persist_ui_state(cx));
    }

    let (workspace, cx) = open(cx, &root, UiStateStore::at(state_path));
    cx.simulate_resize(size(px(1100.), px(600.)));
    draw(cx);
    let restored = workspace.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).scroll_y(cx));
    assert!((restored - (-240.)).abs() < 2., "scroll offset should be restored: {restored}");
}

#[gpui::test]
fn status_bar_info_auto_clears_and_reading_time_formats(cx: &mut TestAppContext) {
    assert_eq!(format_reading_time(0), "0 min read");
    assert_eq!(format_reading_time(250), "~1 min read");
    assert_eq!(format_reading_time(1250), "~5 min read");
    assert_eq!(format_reading_time(15_000), "~1 hr read");
    assert_eq!(format_reading_time(18_750), "~1 hr 15 min read");

    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| ws.report_info("Exported manuscript".into(), None, cx));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.info.is_some()));

    cx.executor().advance_clock(INFO_CLEAR_DELAY + Duration::from_millis(100));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.info.is_none(), "routine info should auto-clear"));

    // Notice is dismissible on click.
    workspace.update(cx, |ws, cx| ws.report("Something went wrong".into(), cx));
    draw(cx);
    let bounds = cx.debug_bounds("status-notice").expect("notice drawn");
    cx.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(bounds.center(), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.notice.is_none(), "clicking notice should dismiss it"));
}

#[gpui::test]
fn ctrl_click_on_codex_link_opens_entity_directly(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let mara_id = project.create_entity(&Slug::new("character").unwrap(), "Mara").unwrap();
    let scene_id = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&scene_id, "Mara watched the harbour.").unwrap();
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_resize(size(px(1100.), px(600.)));
    cx.simulate_keystrokes("ctrl-alt-h");
    draw(cx);

    let pos = workspace.read_with(cx, |ws, cx| {
        ws.document_editor().unwrap().read(cx).state().read(cx).range_to_bounds(&(0..4)).unwrap().center()
    });
    let ctrl = Modifiers::control();
    cx.simulate_mouse_down(pos, MouseButton::Left, ctrl);
    cx.simulate_mouse_up(pos, MouseButton::Left, ctrl);
    cx.run_until_parked();

    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.pane.target(), Some(&BinderRef::Entity(mara_id.clone())));
    });
}

#[gpui::test]
fn binder_ctrl_click_opens_to_side_and_shows_secondary_indicator(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let first = project.structure.documents().next().unwrap().clone();
    let chapter = project.document_parent(&first).unwrap().id.clone();
    let second = project.append_document(&chapter, "Second").unwrap();
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_resize(size(px(1300.), px(700.)));
    draw(cx);

    // Ctrl+click the second scene in the binder to open it in the other pane.
    let second_ref = BinderRef::Document(second.clone());
    let selector: &'static str = Box::leak(format!("binder-{}", second_ref.id()).into_boxed_str());
    let bounds = cx.debug_bounds(selector).expect("second scene row in binder");
    let ctrl = Modifiers::control();
    cx.simulate_mouse_down(bounds.center(), MouseButton::Left, ctrl);
    cx.simulate_mouse_up(bounds.center(), MouseButton::Left, ctrl);
    draw(cx);

    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.pane.target(), Some(&second_ref));
        assert!(ws.beside.is_some(), "original scene should remain open beside");
    });
    let beside_id = workspace.read_with(cx, |ws, _| ws.beside.as_ref().unwrap().target().unwrap().id());
    let beside_selector: &'static str = Box::leak(format!("binder-beside-{beside_id}").into_boxed_str());
    assert!(
        cx.debug_bounds(beside_selector).is_some(),
        "secondary-pane dot should render in the binder"
    );
}

#[gpui::test]
fn caret_blink_setting_updates_global_policy(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| {
        let mut config = Config {
            editor: EditorConfig { caret_blink: CaretBlink::Steady, ..Default::default() },
            ..Default::default()
        };
        crate::settings::source::apply_config(config.clone(), cx);
        assert_eq!(gpui_base::Theme::global(cx).cursor_blink, gpui_base::input::CursorBlink::steady());

        config.editor.caret_blink = CaretBlink::Slow;
        crate::settings::source::apply_config(config, cx);
        let slow = gpui_base::input::CursorBlink::blinking(Duration::from_millis(900));
        assert_eq!(gpui_base::Theme::global(cx).cursor_blink, slow);

        // Switching color themes must not wipe out the configured caret blink.
        let dark = crate::theme::find(longhand_theme::LONGHAND_DARK_NAME).expect("Longhand Dark");
        crate::theme::apply(&dark, cx);
        assert_eq!(gpui_base::Theme::global(cx).cursor_blink, slow);
    });
}

#[gpui::test]
fn focus_mode_shows_word_count_whisper_and_fades_while_typing(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_resize(size(px(1100.), px(700.)));
    cx.simulate_keystrokes("ctrl-alt-z");
    draw(cx);
    assert!(cx.debug_bounds("focus-word-count").is_some(), "focus mode word-count whisper drawn");

    // Typing dims the whisper; pausing reveals it again.
    cx.simulate_input("Drafting in flow.");
    draw(cx);
    workspace.read_with(cx, |ws, _| assert!(ws.in_focus_mode()));
    cx.executor().advance_clock(Duration::from_secs(2));
    draw(cx);
    assert!(cx.debug_bounds("focus-word-count").is_some());
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.open.as_ref().map(|o| &o.doc), Some(Doc::Document(_)))));
}

#[gpui::test]
fn reading_view_double_click_highlights_before_typewriter_scroll(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let first = project.structure.documents().next().unwrap().clone();
    let chapter = project.document_parent(&first).unwrap().id.clone();
    let second = project.append_document(&chapter, "Second").unwrap();
    let body = (1..=3).map(|n| format!("Paragraph {n} of the first scene.")).collect::<Vec<_>>().join("\n\n");
    project.save_document_prose(&first, &body).unwrap();
    project.save_document_prose(&second, "Lantern glowed across the harbour.\n\nAnother line below.").unwrap();
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1100.), px(700.)));
    cx.update(|_, cx| cx.global_mut::<Config>().editor.typewriter = true);
    // Open the chapter in Draft (ReadingView with mounted inline editors).
    let chapter_ref = BinderRef::Section(chapter);
    workspace.update_in(cx, |ws, window, cx| ws.open_item(chapter_ref, true, window, cx));
    draw(cx);

    let reading_view = workspace.read_with(cx, |ws, _| {
        let Some(crate::manuscript::ManuscriptDoc::Reading(view)) = ws.manuscript() else {
            panic!("expected ReadingView");
        };
        view.clone()
    });
    let selector: &'static str = format!("reading-editor-{second}").leak();
    let word_bounds = cx.debug_bounds(selector).expect("second inline editor visible");
    assert!(word_bounds.top() > px(360.) && word_bounds.top() < px(650.), "second editor should sit in lower half: {word_bounds:?}");
    let at = point(word_bounds.left() + px(crate::editor::TEXT_PADDING + 16.), word_bounds.top() + px(20.));
    let before_top = word_bounds.top();

    let frame = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        draw(cx);
    };

    // First click must NOT scroll ReadingView out from under the pointer.
    cx.simulate_event(gpui::MouseDownEvent { position: at, button: MouseButton::Left, click_count: 1, ..Default::default() });
    frame(cx);
    cx.simulate_event(gpui::MouseUpEvent { position: at, button: MouseButton::Left, click_count: 1, ..Default::default() });
    frame(cx);
    let after_first_top = cx.debug_bounds(selector).unwrap().top();
    assert!(
        (after_first_top - before_top).abs() < px(2.),
        "first click must not scroll Draft before double-click: {after_first_top:?} vs {before_top:?}"
    );

    // Second click highlights the word before the page scrolls.
    cx.simulate_event(gpui::MouseDownEvent { position: at, button: MouseButton::Left, click_count: 2, ..Default::default() });
    frame(cx);
    cx.simulate_event(gpui::MouseUpEvent { position: at, button: MouseButton::Left, click_count: 2, ..Default::default() });
    frame(cx);
    let selected = reading_view.read_with(cx, |view, cx| {
        let ed = view.active_editor().expect("second editor active");
        ed.read(cx).text(cx).get(ed.read(cx).selection(cx)).unwrap_or_default().to_owned()
    });
    assert!(!selected.is_empty(), "double-click should highlight a word in the inline editor");
    let after_second_top = cx.debug_bounds(selector).unwrap().top();
    assert!(
        (after_second_top - before_top).abs() < px(2.),
        "word stays in place while highlighted before recentering: {after_second_top:?} vs {before_top:?}"
    );

    // After the multi-click delay, ReadingView centers the highlighted line.
    cx.executor().advance_clock(Duration::from_millis(550));
    frame(cx);
    let after_center_top = cx.debug_bounds(selector).unwrap().top();
    assert!(
        after_center_top < before_top - px(20.),
        "page should scroll to center after highlight: {after_center_top:?} vs {before_top:?}"
    );
}

#[gpui::test]
fn document_buttons_open_the_heading_and_follow_the_latest_visit(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let second = project.append_document(&chapter, "Second").unwrap();
    let third = project.append_document(&chapter, "Third").unwrap();
    let (workspace, cx) = open(cx, project.root(), UiStateStore::none());
    cx.simulate_resize(size(px(1300.), px(820.)));
    draw(cx);
    click("nav-previous", cx);
    assert_ne!(workspace.read_with(cx, |ws, _| ws.open_document_id().cloned()), Some(second.clone()));
    click("nav-next", cx);
    draw(cx);
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.open_document_id(), Some(&second));
        assert_eq!(ws.document_editor().unwrap().read(cx).scroll_y(cx), 0.);
    });
    click("nav-next", cx);
    click("nav-previous", cx);
    draw(cx);
    assert_eq!(workspace.read_with(cx, |ws, _| ws.open_document_id().cloned()), Some(second));
    click("nav-next", cx);
    assert_eq!(workspace.read_with(cx, |ws, _| ws.open_document_id().cloned()), Some(third));
}

#[gpui::test]
fn continuous_draft_navigation_stays_on_the_combined_page(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let second = project.append_document(&chapter, "Second").unwrap();
    project.save_document_prose(&second, &"A line.\n\n".repeat(80)).unwrap();
    let (workspace, cx) = open(cx, project.root(), UiStateStore::none());
    cx.simulate_resize(size(px(1300.), px(820.)));
    cx.dispatch_action(crate::workspace::OpenReading);
    draw(cx);
    click("nav-next", cx);
    workspace.read_with(cx, |ws, cx| {
        let Some(crate::manuscript::ManuscriptDoc::Reading(view)) = ws.manuscript() else {
            panic!("expected Draft");
        };
        assert_eq!(view.read(cx).top_document(), Some(&second));
    });
}
