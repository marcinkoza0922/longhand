//! Reader's route back to the manuscript, including jumps, marks, changes
//! from disk, and an independent place in the sequel.

use gpui::{TestAppContext, VisualTestContext};
use longhand_core::annotation::Kind;
use longhand_core::manuscript::sample::{Sample, Selection};
use longhand_core::structure::schema::LevelChange;
use longhand_core::{Project, Slug};

use super::super::tests::{init, open_with_root, setup_with_root};
use super::{Content, Place, ReaderMode};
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
fn save_before_reading_bookmark_and_edit_without_losing_the_workspace(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("A lamp lit the pier.");
    cx.run_until_parked();
    cx.dispatch_action(ReaderMode);
    cx.run_until_parked();
    assert!(cx.debug_bounds("reader").is_some());
    let scene = id("untitled-scene");
    assert_eq!(
        Project::open(&root).unwrap().scene(&scene).unwrap().prose(),
        "A lamp lit the pier."
    );
    keys(cx, "home b");
    ws.read_with(cx, |ws, _| {
        let marks = ws.project.annotations(&scene);
        assert_eq!(marks.iter().next().unwrap().0.kind, Kind::Bookmark);
    });
    keys(cx, "e");
    ws.read_with(cx, |ws, cx| {
        assert!(!ws.in_reader());
        assert_eq!(ws.open_scene_id(), Some(&scene));
        assert_eq!(ws.annotated_editor().unwrap().read(cx).selection(cx), 0..20);
    });
    keys(cx, "alt-left");
    assert!(ws.read_with(cx, |ws, _| ws.in_reader()));
    keys(cx, "escape");
    assert!(!ws.read_with(cx, |ws, _| ws.in_reader()));
    assert!(
        Project::open(&root)
            .unwrap()
            .annotations(&scene)
            .iter()
            .any(|(a, _)| a.kind == Kind::Bookmark)
    );
}

#[test]
fn repeat_through_italic_footnote_crossing_scenes_and_export_privacy() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Book").unwrap();
    let scene = id("untitled-scene");
    let first = "red *red*[^n] red.\n\n[^n]: red.";
    p.save_scene_prose(&scene, first).unwrap();
    let ch = p.structure.sections[0].id.clone();
    let next = p.create_scene(&ch, "Invisible label").unwrap();
    p.save_scene_prose(&next, "More.").unwrap();
    let sample = Sample::new(&p, None, &Selection::default()).unwrap();
    let content = Content::compile(&p, &sample);
    assert!(content.rows.iter().all(|r| !r.text.contains("Invisible label")));
    let row = content.rows.iter().position(|r| r.text == "red red[1] red.").unwrap();
    let from = Place { row, byte: 4 };
    let end = Place { row, byte: 14 };
    let anchors = content.anchors(from..end).unwrap();
    assert_eq!(anchors, [(scene.clone(), 5..17)]);
    assert_eq!(content.locate(&scene, 14), Some(Place { row, byte: 11 }));
    let mut marks = p.annotations(&scene);
    let mut note = longhand_core::annotation::Annotation::new(Kind::ReaderHighlight, "human");
    note.body = "Private".into();
    marks.add(note, Some(anchors[0].1.clone()), first);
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
    let next_row = content.rows.iter().position(|r| r.text == "More.").unwrap();
    assert_eq!(
        content.anchors(from..Place { row: next_row, byte: 4 }).unwrap(),
        [(scene, 5..18), (next, 0..4)]
    );
}

#[gpui::test]
fn disk_edit_must_be_refreshed_before_attaching_a_highlight(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let scene = id("untitled-scene");
    cx.simulate_input("Same line.");
    cx.dispatch_action(ReaderMode);
    cx.run_until_parked();
    let mut other = Project::open(&root).unwrap();
    other.save_scene_prose(&scene, "Same line. Same line.").unwrap();
    keys(cx, "home h");
    ws.read_with(cx, |ws, _| {
        assert!(ws.project.annotations(&scene).is_empty());
        assert!(
            ws.reader
                .open
                .as_ref()
                .unwrap()
                .message
                .as_ref()
                .unwrap()
                .contains("Refresh")
        );
    });
    keys(cx, "r home h");
    ws.read_with(cx, |ws, _| {
        let notes = ws.project.annotations(&scene);
        let (note, range) = notes.iter().next().unwrap();
        assert_eq!(note.kind, Kind::ReaderHighlight);
        assert_eq!(range, Some(&(0..21)));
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
    p.save_scene_prose(&a, &prose).unwrap();
    p.change_levels(&LevelChange::Series { title: "First".into() }).unwrap();
    let book = p.create_section(&id("manuscript"), "Second", None).unwrap();
    let chapter = p.create_section(&id("chapter"), "Here", Some(&book)).unwrap();
    let b = p.create_scene(&chapter, "Scene").unwrap();
    p.save_scene_prose(&b, &prose).unwrap();
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let mut places = Vec::new();
    for (scene, nav) in [(&a, "space = s"), (&b, "end -")] {
        let (ws, cx) = open_with_root(cx, p.root(), store.clone());
        ws.update_in(cx, |ws, window, cx| {
            ws.open_item(BinderRef::Scene(scene.clone()), true, window, cx)
        });
        cx.run_until_parked();
        cx.dispatch_action(ReaderMode);
        cx.run_until_parked();
        keys(cx, nav);
        let state = ws.read_with(cx, |ws, _| ws.reader.open.as_ref().unwrap().settings());
        let (current, anchor) = state.place.unwrap();
        assert_eq!(&current, scene);
        assert!(anchor.hint > 0);
        places.push((anchor.hint, state.size));
        keys(cx, "escape");
    }
    for (scene, (at, size)) in [a, b].into_iter().zip(places) {
        let (ws, cx) = open_with_root(cx, p.root(), store.clone());
        ws.update_in(cx, |ws, window, cx| {
            ws.open_item(BinderRef::Scene(scene.clone()), true, window, cx)
        });
        cx.run_until_parked();
        cx.dispatch_action(ReaderMode);
        cx.run_until_parked();
        let state = ws.read_with(cx, |ws, _| ws.reader.open.as_ref().unwrap().settings());
        assert_eq!(state.size, size);
        assert_eq!(state.place.unwrap().1.hint, at);
        keys(cx, "escape");
    }
}

#[gpui::test]
fn orphaned_reader_highlight_is_repaired_only_after_selecting_a_new_passage(cx: &mut TestAppContext) {
    use longhand_core::annotation::{Annotation, AUTHOR_HUMAN};
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path(), "Novel").unwrap();
    let scene = id("untitled-scene");
    let old = "A gull swept across the harbour.";
    project.save_scene_prose(&scene, old).unwrap();
    let mut notes = project.annotations(&scene);
    let note = Annotation::new(Kind::ReaderHighlight, AUTHOR_HUMAN);
    let mark = notes.add(note, Some(0..old.len()), old);
    project.set_annotations(&scene, notes).unwrap();
    let mut html = project.scene(&scene).unwrap().clone();
    html.set_prose("Mara woke up.");
    std::fs::write(project.scene_path(&scene), html.to_text()).unwrap();
    let (ws, cx) = open_with_root(cx, dir.path(), UiStateStore::none());
    cx.dispatch_action(ReaderMode);
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        assert_eq!(ws.project.annotations(&scene).range(&mark), None);
        ws.reattach_mark(&scene, &mark, 0..4, cx);
        assert_eq!(ws.project.annotations(&scene).range(&mark), Some(0..4));
    });
    let saved = Project::open(dir.path()).unwrap().annotations(&scene);
    assert_eq!(saved.get(&mark).unwrap().anchor.as_ref().unwrap().quote, "Mara");
}
