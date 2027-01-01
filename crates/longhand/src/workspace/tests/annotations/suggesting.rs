//! Real editor input, focus, persistence and decision history.

use super::*;
use gpui::EntityInputHandler as _;
use crate::workspace::suggesting::Suggesting;
use crate::workspace::AUTOSAVE_DELAY;

fn pause(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
}

#[gpui::test]
fn typing_keeps_one_saved_suggestion_and_preserves_source(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let before = fs::read(root.join(SCENE)).unwrap();
    select(&workspace, 43..47, cx);
    cx.dispatch_action(Suggesting);
    cx.simulate_input("nu");
    pause(cx);
    assert_eq!(text(&workspace, cx), format!("{PROSE}\n"));
    assert_eq!(fs::read(root.join(SCENE)).unwrap(), before);
    let saved = annotations(&workspace, cx);
    assert_eq!(saved.len(), 1);
    let id = saved[0].0.clone();
    cx.simulate_input("mb");
    pause(cx);
    let project = Project::open(&root).unwrap();
    let notes = project.annotations(&slug("untitled-scene"));
    assert_eq!(notes.iter().count(), 1);
    assert_eq!(notes.get(&id).unwrap().replacement.as_deref(), Some("numb"));
    assert_eq!(fs::read(root.join(SCENE)).unwrap(), before);
    run(cx, "ctrl-s");
    cx.dispatch_action(Suggesting);
    select(&workspace, 44..44, cx);
    run(cx, "ctrl-alt-a");
    assert!(text(&workspace, cx).contains("numb"), "{:?} {:?}", notice(&workspace, cx), annotations(&workspace, cx));
    run(cx, "ctrl-z");
    assert_eq!(text(&workspace, cx), format!("{PROSE}\n"));
    assert_eq!(annotations(&workspace, cx)[0].2, Status::Open);
}

#[gpui::test]
fn cancellation_and_deletion_keep_the_original(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let before = fs::read(root.join(SCENE)).unwrap();
    cx.dispatch_action(Suggesting);
    select(&workspace, 4..4, cx);
    cx.simulate_input("!");
    cx.run_until_parked();
    run(cx, "escape");
    pause(cx);
    assert!(annotations(&workspace, cx).is_empty());
    run(cx, "backspace");
    pause(cx);
    assert_eq!(annotations(&workspace, cx)[0].3, Some(3..4));
    assert_eq!(fs::read(root.join(SCENE)).unwrap(), before);
}

#[gpui::test]
fn notes_feedback_leaves_the_entry_file_intact(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let file = root.join("codex/characters/mara-voss.md");
    let before = fs::read(&file).unwrap();
    let id = slug("mara-voss");
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(id.clone(), true, window, cx));
    run(cx, "ctrl-alt-p");
    cx.dispatch_action(Suggesting);
    cx.simulate_input("Quiet ");
    pause(cx);
    assert_eq!(fs::read(file).unwrap(), before);
    let project = Project::open(&root).unwrap();
    let notes = project.entry_annotations(&id).unwrap();
    assert_eq!(notes.iter().count(), 1);
    assert_eq!(notes.iter().next().unwrap().0.replacement.as_deref(), Some("Quiet "));
}

#[gpui::test]
fn failed_save_keeps_the_input_and_blocks_navigation(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.dispatch_action(Suggesting);
    cx.simulate_input("A");
    cx.run_until_parked();
    fs::write(root.join(NOTES), "broken").unwrap();
    pause(cx);
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(slug("mara-voss"), true, window, cx));
    cx.run_until_parked();
    assert_eq!(text(&workspace, cx), format!("{PROSE}\n"));
    assert_eq!(fs::read_to_string(root.join(NOTES)).unwrap(), "broken");
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        assert_eq!(editor.read(cx).typed_change(true, cx).unwrap().replacement, "A");
    });
}

#[gpui::test]
fn insertion_can_be_withdrawn_and_editing_resumes(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let before = fs::read(root.join(SCENE)).unwrap();
    cx.dispatch_action(Suggesting);
    select(&workspace, 0..0, cx);
    cx.simulate_input("X");
    pause(cx);
    run(cx, "backspace");
    pause(cx);
    assert_eq!(annotations(&workspace, cx)[0].2, Status::Rejected);
    assert_eq!(fs::read(root.join(SCENE)).unwrap(), before);
    run(cx, "ctrl-s");
    cx.dispatch_action(Suggesting);
    cx.simulate_input("Y");
    cx.run_until_parked();
    assert!(text(&workspace, cx).starts_with("Y"));
}


#[gpui::test]
fn composition_and_undo_stay_inside_the_draft(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let before = fs::read(root.join(SCENE)).unwrap();
    cx.dispatch_action(Suggesting);
    select(&workspace, 0..4, cx);
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        editor.read(cx).state().clone().update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "か", Some(1..1), window, cx);
        });
    });
    pause(cx);
    assert!(annotations(&workspace, cx).is_empty());
    cx.simulate_input("海");
    pause(cx);
    assert_eq!(annotations(&workspace, cx).len(), 1);
    run(cx, "ctrl-z");
    pause(cx);
    assert_eq!(annotations(&workspace, cx)[0].2, Status::Rejected);
    assert_eq!(fs::read(root.join(SCENE)).unwrap(), before);
}

#[gpui::test]
fn pasting_then_leaving_flushes_the_proposal(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let before = fs::read(root.join(SCENE)).unwrap();
    cx.dispatch_action(Suggesting);
    select(&workspace, 0..4, cx);
    cx.update(|_, cx| cx.write_to_clipboard(crate::editor::copied("**Mara**".into())));
    run(cx, "ctrl-v");
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(slug("mara-voss"), true, window, cx));
    cx.run_until_parked();
    let project = Project::open(&root).unwrap();
    let notes = project.annotations(&slug("untitled-scene"));
    assert_eq!(notes.iter().next().unwrap().0.replacement.as_deref(), Some("**Mara**"));
    assert_eq!(fs::read(root.join(SCENE)).unwrap(), before);
}

#[gpui::test]
fn stale_source_stops_updates(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.dispatch_action(Suggesting);
    cx.simulate_input("X");
    pause(cx);
    let first = fs::read(root.join(NOTES)).unwrap();
    fs::write(root.join(SCENE), fs::read_to_string(root.join(SCENE)).unwrap().replace("Mara", "Mira")).unwrap();
    cx.simulate_input("Y");
    pause(cx);
    assert_eq!(fs::read(root.join(NOTES)).unwrap(), first);
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        assert_eq!(editor.read(cx).typed_change(true, cx).unwrap().replacement, "XY");
    });
}

fn modal_typing(cx: &mut TestAppContext, preset: crate::config::Preset) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.dispatch_action(Suggesting);
    run(cx, "i");
    cx.simulate_input("new");
    pause(cx);
    assert_eq!(text(&workspace, cx), format!("{PROSE}\n"));
    assert_eq!(annotations(&workspace, cx).len(), 1);
}

#[gpui::test]
fn vim_insert(cx: &mut TestAppContext) {
    modal_typing(cx, crate::config::Preset::Vim);
}

#[gpui::test]
fn helix_insert(cx: &mut TestAppContext) {
    modal_typing(cx, crate::config::Preset::Helix);
}
#[gpui::test]
fn suggesting_is_local_to_the_editor(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let id = workspace.update(cx, |ws, _| {
        let chapter = ws.project.chapters().next().unwrap().id.clone();
        ws.project.append_document(&chapter, "Harbour").unwrap()
    });
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(900.)));
    cx.run_until_parked();
    cx.dispatch_action(Suggesting);
    cx.simulate_input("Proposed");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| ws.open_to_side(crate::binder::BinderRef::Document(id), window, cx));
    cx.run_until_parked();
    cx.simulate_input("Actual");
    run(cx, "ctrl-s");
    let project = Project::open(&root).unwrap();
    assert_eq!(project.document(&slug("harbour")).unwrap().prose(), "Actual");
    assert!(project.document(&slug("untitled-scene")).unwrap().prose().is_empty());
    assert_eq!(project.annotations(&slug("untitled-scene")).iter().count(), 1);
}

#[gpui::test]
fn typing_in_continuous_draft_targets_only_the_active_scene(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let chapter = workspace.read_with(cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    let id = workspace.update(cx, |ws, _| {
        let id = ws.project.append_document(&chapter, "Harbour").unwrap();
        ws.project.save_document_prose(&id, "The harbour lights blinked in the fog.").unwrap();
        id
    });
    let path = root.join("manuscript/scenes/harbour.html");
    let before = fs::read(&path).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.open_item(crate::binder::BinderRef::Section(chapter), true, window, cx));
    cx.run_until_parked();
    let bounds = cx.debug_bounds("reading-scene-harbour").unwrap();
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    cx.run_until_parked();
    cx.dispatch_action(Suggesting);
    // A selection left in another scene cannot supply this scene's passage.
    workspace.update(cx, |ws, cx| {
        let open = ws.pane.open.as_ref().unwrap();
        let first = open.editor_for_document(&slug("untitled-scene"), cx).unwrap();
        first.update(cx, |editor, cx| editor.state().update(cx, |state, cx| state.set_selected_range(0..4, cx)));
    });
    select(&workspace, 6..6, cx);
    run(cx, "shift-f10");
    assert!(cx.debug_bounds("menu-item-Suggest change…").is_some());
    assert!(cx.debug_bounds("menu-item-Report issue…").is_none());
    assert!(cx.debug_bounds("menu-item-Add to issue…").is_none());
    run(cx, "escape");
    select(&workspace, 4..11, cx);
    run(cx, "shift-f10");
    assert!(cx.debug_bounds("menu-item-Report issue…").is_some());
    run(cx, "escape");
    cx.simulate_input("port");
    pause(cx);
    assert_eq!(fs::read(path).unwrap(), before);
    let project = Project::open(&root).unwrap();
    assert_eq!(project.annotations(&id).iter().count(), 1);
    assert!(project.annotations(&slug("untitled-scene")).is_empty());
}

#[gpui::test]
fn an_insertion_at_the_end_can_be_rejected(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let before = fs::read(root.join(SCENE)).unwrap();
    let end = text(&workspace, cx).len();
    cx.dispatch_action(Suggesting);
    select(&workspace, end..end, cx);
    cx.simulate_input("After");
    run(cx, "ctrl-s");
    let id = annotations(&workspace, cx)[0].0.clone();
    workspace.update(cx, |ws, _| {
        ws.project.decide_suggestion(&longhand_core::review::ReviewKey::Scene(slug("untitled-scene"), id), false).unwrap();
    });
    assert_eq!(fs::read(root.join(SCENE)).unwrap(), before);
    let project = Project::open(&root).unwrap();
    let notes = project.annotations(&slug("untitled-scene"));
    assert_eq!(notes.iter().next().unwrap().0.status, Status::Rejected);
}

#[gpui::test]
fn deletion_uses_a_whole_grapheme(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let original = "e\u{301}";
    cx.simulate_input(original);
    run(cx, "ctrl-s");
    let before = fs::read(root.join(SCENE)).unwrap();
    cx.dispatch_action(Suggesting);
    select(&workspace, original.len()..original.len(), cx);
    run(cx, "backspace");
    pause(cx);
    assert_eq!(annotations(&workspace, cx)[0].3, Some(0..original.len()));
    assert_eq!(fs::read(root.join(SCENE)).unwrap(), before);
}

#[gpui::test]
fn a_burst_before_the_next_frame_reaches_the_same_input(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let before = fs::read(root.join(SCENE)).unwrap();
    cx.dispatch_action(Suggesting);
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        editor.read(cx).state().clone().update(cx, |state, cx| {
            for letter in ["s", "p", "r", "i", "n", "t", "e", "d"] {
                state.replace_text_in_range(None, letter, window, cx);
            }
        });
    });
    pause(cx);
    let project = Project::open(&root).unwrap();
    let notes = project.annotations(&slug("untitled-scene"));
    assert_eq!(notes.iter().count(), 1);
    assert_eq!(notes.iter().next().unwrap().0.replacement.as_deref(), Some("sprinted"));
    assert_eq!(fs::read(root.join(SCENE)).unwrap(), before);
}

#[gpui::test]
fn switch_works_before_editor_focus(cx: &mut TestAppContext) {
    let (_dir, _, workspace, cx) = setup(cx);
    cx.run_until_parked();
    let chapter = workspace.read_with(cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    workspace.update_in(cx, |ws, window, cx| {
        ws.open_item(crate::binder::BinderRef::Section(chapter), true, window, cx);
    });
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(960.)));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = cx.debug_bounds("suggesting").unwrap();
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    workspace.read_with(cx, |ws, cx| {
        let (_, editor) = ws.suggesting_source(cx).unwrap();
        assert!(editor.read(cx).suggesting(), "switch at {bounds:?}, notice {:?}", ws.notice);
        assert_eq!(ws.annotated_editor(cx), Some(editor));
    });
}

#[gpui::test]
fn formatting_recedes_while_suggesting_is_active(cx: &mut TestAppContext) {
    let (_dir, _, workspace, cx) = setup(cx);
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    cx.run_until_parked();
    let height = cx.debug_bounds("format-reveal").unwrap().size.height;
    cx.dispatch_action(Suggesting);
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).suggesting()));
    cx.executor().advance_clock(std::time::Duration::from_millis(25));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    let middle = cx.debug_bounds("format-reveal").unwrap().size.height;
    assert!(middle > gpui::px(0.) && middle < height);
    cx.dispatch_action(Suggesting);
    cx.run_until_parked();
    let reversed = cx.debug_bounds("format-reveal").unwrap().size.height;
    assert!((reversed - middle).abs() <= gpui::px(1.));
}

#[gpui::test]
fn wrapped_toolbar_keeps_the_document_edge_continuous(cx: &mut TestAppContext) {
    let (_dir, _, _, cx) = setup(cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(900.)));
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    cx.run_until_parked();
    let edge = |cx: &mut VisualTestContext| cx.debug_bounds("toolbar-stack").unwrap().bottom();
    let start = edge(cx);
    let button = cx.debug_bounds("suggesting").unwrap().left();
    cx.dispatch_action(Suggesting);
    cx.run_until_parked();
    assert_eq!(edge(cx), start);
    assert_eq!(cx.debug_bounds("suggesting").unwrap().left(), button);
    let mut frames = Vec::new();
    for _ in 0..5 {
        cx.executor().advance_clock(std::time::Duration::from_millis(20));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        let editorial = cx.debug_bounds("editorial-toolbar").unwrap();
        assert!(editorial.bottom() <= edge(cx) + gpui::px(1.));
        frames.push(edge(cx));
    }
    let end = edge(cx);
    for pos in frames {
        assert!(pos >= start.min(end) - gpui::px(1.) && pos <= start.max(end) + gpui::px(1.), "{start:?} to {pos:?} to {end:?}");
    }
    cx.dispatch_action(Suggesting);
    cx.run_until_parked();
    assert_eq!(edge(cx), end);
}

#[gpui::test]
fn notes_controls_fade_in_both_directions(cx: &mut TestAppContext) {
    let (_dir, _, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(slug("mara-voss"), true, window, cx));
    run(cx, "ctrl-alt-p");
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    for _ in 0..2 {
        cx.dispatch_action(Suggesting);
        cx.run_until_parked();
        cx.executor().advance_clock(std::time::Duration::from_millis(20));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        let opacity = workspace.read_with(cx, |ws, cx| {
            ws.suggesting_source(cx).unwrap().1.read(cx).toolbar_motion.inline_opacity()
        });
        assert!(opacity > 0. && opacity < 1.);
        cx.executor().advance_clock(std::time::Duration::from_millis(120));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }
}
