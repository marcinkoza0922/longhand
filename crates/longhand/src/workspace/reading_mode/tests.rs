//! Reading controls, isolation from editing, and saved places.

use gpui::{TestAppContext, VisualTestContext};
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use longhand_core::manuscript::sample::{Sample, Selection};
use longhand_core::{Project, Slug};

use super::super::tests::{init, open_with_root, setup_with_root};
use super::book::JumpKind;
use super::{Content, Place, ReadingMode};
use crate::binder::BinderRef;
use crate::ui_state::UiStateStore;

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn id(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

#[gpui::test]
fn reading_mode_only_allows_copying_a_selection(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("A lamp lit the pier.");
    cx.run_until_parked();
    cx.update(|_, cx| {
        let legacy = cx.build_action("workspace::ReviewMode", None).unwrap();
        assert_eq!(legacy.name(), "workspace::ReadingMode");
        assert!(!crate::commands::all(cx).iter().any(|cmd| cmd.name == "workspace::ReviewMode"));
    });
    let button = cx.debug_bounds("open-reading-mode").unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("reading-mode").is_some());
    assert!(cx.debug_bounds("reading-progress").is_some());
    let scene = id("untitled-scene");
    assert_eq!(
        Project::open(&root).unwrap().document(&scene).unwrap().prose(),
        "A lamp lit the pier."
    );
    ws.read_with(cx, |ws, _| {
        assert!(ws.in_reading_mode());
        let session = ws.reading_mode.as_ref().unwrap();
        let delimiter_lines = session
            .pages
            .lines
            .iter()
            .filter(|l| session.content.rows[l.point.row].delimiter.is_some())
            .count();
        let delimiter_rows = session
            .content
            .rows
            .iter()
            .filter(|r| r.delimiter.is_some())
            .count();
        assert_eq!(delimiter_lines, delimiter_rows);
    });
    keys(cx, "home shift-right shift-right shift-right shift-right shift-right shift-right ctrl-c");
    cx.update(|window, cx| {
        assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "A lamp");
        for name in [
            "workspace::NewFinding", "workspace::AddToFinding", "scene_editor::AddSuggestion",
            "scene_editor::AddComment", "scene_editor::ToggleHighlight", "workspace::Suggesting",
            "workspace::FinishSceneReview", "workspace::AcceptSuggestion",
        ] {
            let action = cx.build_action(name, None).unwrap();
            assert!(!window.is_action_available(action.as_ref(), cx), "{name}");
        }
    });
    keys(cx, "h c g d m e enter ctrl-h ctrl-z ctrl-y");
    assert!(ws.read_with(cx, |ws, _| ws.in_reading_mode()));
    keys(cx, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.in_reading_mode()));
    let project = Project::open(&root).unwrap();
    assert!(project.annotations(&scene).is_empty());
    assert!(project.document_review(&scene).is_none());
    cx.simulate_input(" Still lit.");
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.annotated_editor(cx).unwrap().read(cx).text(cx), "A lamp lit the pier. Still lit.");
    });
}

#[test]
fn scene_delimiters_jump_targets_and_clamped_single_scene_selections() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Book").unwrap();
    let scene = id("untitled-scene");
    let first = "red *red*[^n] red.\n\n[^n]: red.";
    p.save_document_prose(&scene, first).unwrap();
    let ch = p.structure.sections[0].id.clone();
    let next = p.append_document(&ch, "Second Scene").unwrap();
    p.save_document_prose(&next, "More.").unwrap();
    let mut meta = p.document(&next).unwrap().meta().clone();
    meta.visible_break = true;
    p.set_document_meta(meta).unwrap();
    let sample = Sample::for_reading(&p, None).unwrap();
    let content = Content::compile(&p, &sample);
    assert_eq!(content.rows.iter().filter(|row| row.text == "⁂").count(), 1);

    // Every included scene has a visible delimiter row and a Jump to entry.
    assert!(content.rows.iter().any(|r| r.delimiter.as_ref().is_some_and(|(s, _)| s == &scene)));
    assert!(content.rows.iter().any(|r| r.delimiter.as_ref().is_some_and(|(s, t)| s == &next && t == "Second Scene")));
    assert!(content.jump_targets.iter().any(|t| t.kind == JumpKind::Chapter));
    assert!(content.jump_targets.iter().any(|t| t.kind == JumpKind::Scene && t.label == "Second Scene"));

    let row = content.rows.iter().position(|r| r.text == "red red[1] red.").unwrap();
    let from = Place { row, byte: 4 };
    let end = Place { row, byte: 14 };
    let anchor = content.anchor(from..end).unwrap();
    assert_eq!(anchor, (scene.clone(), 5..17));
    assert_eq!(content.locate(&scene, 14), Some(Place { row, byte: 11 }));

    // Trying to extend across a scene delimiter clamps cleanly to the first scene.
    let next_row = content.rows.iter().position(|r| r.text == "More.").unwrap();
    let clamped = content.clamp_to_scene(from, Place { row: next_row, byte: 4 });
    assert_eq!(clamped.row, row);
    assert_eq!(clamped.byte, "red red[1] red.".len());

    // Private highlights stay out of compiled exports.
    let mut marks = p.annotations(&scene);
    let mut note = Annotation::new(Kind::ReaderHighlight, AUTHOR_HUMAN);
    note.body = "Private".into();
    marks.add(note, Some(anchor.1), first);
    p.set_annotations(&scene, marks).unwrap();
    let after = Sample::new(
        &p,
        None,
        &Selection {
            highlights: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(sample.book, after.book);
}

#[gpui::test]
fn disk_edit_auto_refreshes_reading_mode(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let scene = id("untitled-scene");
    cx.simulate_input("Same line.");
    cx.dispatch_action(ReadingMode);
    cx.run_until_parked();
    let mut other = Project::open(&root).unwrap();
    other.save_document_prose(&scene, "Same line. Updated line.").unwrap();
    ws.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
    });
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| {
        let session = ws.reading_mode.as_ref().unwrap();
        assert_eq!(
            session.content.sources.get(&scene).map(String::as_str),
            Some("Same line. Updated line.")
        );
    });
    keys(cx, "escape");
}

#[gpui::test]
fn reads_each_book_from_its_own_place_with_independent_type(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path().join("series"), "B").unwrap();
    let a = id("untitled-scene");
    let prose = "Same line.\n\n".repeat(110);
    p.save_document_prose(&a, &prose).unwrap();
    p.convert_to_series("First").unwrap();
    let book = p.create_section(&id("manuscript"), "Second", None).unwrap();
    let chapter = p.create_section(&id("chapter"), "Here", Some(&book)).unwrap();
    let b = p.append_document(&chapter, "Scene").unwrap();
    p.save_document_prose(&b, &prose).unwrap();
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let mut places = Vec::new();
    for (scene, nav) in [(&a, "space = s"), (&b, "end -")] {
        let (ws, cx) = open_with_root(cx, p.root(), store.clone());
        ws.update_in(cx, |ws, window, cx| {
            ws.open_item(BinderRef::Document(scene.clone()), true, window, cx)
        });
        cx.run_until_parked();
        cx.dispatch_action(ReadingMode);
        cx.run_until_parked();
        keys(cx, nav);
        let state = ws.read_with(cx, |ws, _| ws.reading_mode.as_ref().unwrap().current_settings());
        let (current, anchor) = state.place.unwrap();
        assert_eq!(&current, scene);
        assert!(anchor.hint > 0);
        places.push((anchor.hint, state.size));
        keys(cx, "escape");
    }
    for (scene, (at, size)) in [a, b].into_iter().zip(places) {
        let (ws, cx) = open_with_root(cx, p.root(), store.clone());
        ws.update_in(cx, |ws, window, cx| {
            ws.open_item(BinderRef::Document(scene.clone()), true, window, cx)
        });
        cx.run_until_parked();
        cx.dispatch_action(ReadingMode);
        cx.run_until_parked();
        let state = ws.read_with(cx, |ws, _| ws.reading_mode.as_ref().unwrap().current_settings());
        assert_eq!(state.size, size);
        assert_eq!(state.place.unwrap().1.hint, at);
        keys(cx, "escape");
    }
}
