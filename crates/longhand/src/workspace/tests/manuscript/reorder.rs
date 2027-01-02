//! Corkboard sibling moves on the mixed manuscript tree.
mod motion;

use super::*;
use crate::manuscript::model::tests::mixed_tree;

fn mixed(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = mixed_tree(&dir.path().join("novel"));
    let (workspace, cx) = open(cx, project.root(), UiStateStore::none());
    cx.simulate_resize(size(px(1600.), px(1100.)));
    let mut book = Novel {
        _dir: dir,
        workspace,
        cx,
    };
    book.keys("ctrl-alt-v c");
    book
}

pub(super) fn drag(book: &mut Novel<'_>, source: &'static str, target: &'static str, after: bool, cancel: bool) {
    let from = book.cx.debug_bounds(source).unwrap_or_else(|| panic!("missing {source}")).center();
    let over = book.cx.debug_bounds(target).unwrap();
    let to = point(
        if after {
            over.right() - px(10.)
        } else {
            over.left() + px(10.)
        },
        over.center().y,
    );
    book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    book.cx
        .simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    if cancel {
        book.keys("escape");
    }
    book.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
}

fn persisted(book: &mut Novel<'_>) -> Project {
    let path = book
        .workspace
        .read_with(book.cx, |ws, _| ws.project.root().to_path_buf());
    Project::open(&path).unwrap()
}

#[gpui::test]
fn narrow_contents_with_larger_text(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    book.cx.simulate_resize(size(px(900.), px(680.)));
    book.cx.update(|_, cx| gpui_kit::component::Theme::update(cx, |theme| theme.font_size = px(22.)));
    book.cx.run_until_parked();
    book.keys("home right");
    let board = book.cx.debug_bounds("corkboard").unwrap();
    let folder = book.cx.debug_bounds("card-section-a").unwrap();
    let arrow = book.cx.debug_bounds("drill-a").unwrap();
    assert!(board.contains(&arrow.center()));
    assert!(folder.contains(&arrow.center()));
    book.click("drill-a");
    assert_eq!(book.selected(), Some(scene("a")));
    book.keys("backspace");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("a"))));
}

#[gpui::test]
fn harbour_pointer_round_trip(cx: &mut TestAppContext) {
    harbour_round_trip(cx, true);
}

#[gpui::test]
fn harbour_keyboard_round_trip(cx: &mut TestAppContext) {
    harbour_round_trip(cx, false);
}

fn harbour_round_trip(cx: &mut TestAppContext, pointer: bool) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = longhand_core::sample::create(&dir.path().join("Harbour")).unwrap();
    let (workspace, cx) = open(cx, project.root(), UiStateStore::none());
    cx.simulate_resize(size(px(1450.), px(900.)));
    let mut book = Novel { _dir: dir, workspace, cx };
    book.keys("ctrl-alt-v c backspace");
    let original = persisted(&mut book).structure;
    let chapter = Some(BinderRef::Section(slug("the-night-boat")));
    if pointer {
        drag(&mut book, "card-section-the-night-boat", "card-section-chapter-1", false, false);
    } else {
        book.keys("home right alt-up");
    }
    if book.drawn("continuity-preview") {
        book.keys("enter");
    }
    assert_eq!(book.selected(), chapter);
    let moved = persisted(&mut book).structure;
    let children: Vec<_> = moved.direct_children(Some(&slug("part-one"))).into_iter()
        .map(|ix| &moved.sections[ix].id).collect();
    assert_eq!(children, [&slug("the-night-boat"), &slug("chapter-1")]);
    assert_binder_order(&mut book, "binder-section:the-night-boat", "binder-section:chapter-1");
    if pointer {
        book.click("drill-the-night-boat");
        drag(&mut book, "card-the-crossing", "card-the-passenger-list", false, false);
    } else {
        book.keys("enter home right alt-up");
    }
    if book.drawn("continuity-preview") {
        book.keys("enter");
    }
    assert_eq!(book.selected(), Some(scene("the-crossing")));
    assert_binder_order(&mut book, "binder-scene:the-crossing", "binder-scene:the-passenger-list");
    book.keys("backspace");
    assert_eq!(book.selected(), chapter);
    book.keys("ctrl-z");
    assert_eq!(persisted(&mut book).structure, moved);
    assert_eq!(book.selected(), chapter);
    assert_binder_order(&mut book, "binder-scene:the-passenger-list", "binder-scene:the-crossing");
    book.keys("ctrl-z");
    assert_eq!(persisted(&mut book).structure, original);
    assert_eq!(book.selected(), chapter);
    assert_binder_order(&mut book, "binder-section:chapter-1", "binder-section:the-night-boat");
    assert!(book.workspace.read_with(book.cx, |ws, _| ws.binder_undo.is_empty()));
}

fn assert_binder_order(book: &mut Novel<'_>, first: &'static str, second: &'static str) {
    let mut top = |name| book.cx.debug_bounds(name).unwrap_or_else(|| panic!("missing {name}")).top();
    assert!(top(first) < top(second), "{first} should precede {second}");
}

fn titles(project: &Project) -> String {
    project
        .structure
        .sections
        .iter()
        .map(|section| section.title.as_str())
        .collect()
}

fn verify(book: &mut Novel<'_>, expected: &str, before: &Project) {
    let after = persisted(book);
    assert_eq!(titles(&after), expected);
    for section in &before.structure.sections {
        assert_eq!(after.structure.section(&section.id), Some(section));
    }
    for (id, file) in before.documents() {
        assert_eq!(after.document(id).unwrap().prose(), file.prose());
    }
    book.click("undo-binder");
    assert_eq!(persisted(book).structure, before.structure);
    assert!(!book.drawn("undo-binder"));
}

#[gpui::test]
fn mixed_siblings(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    for (source, target, after, expected) in [
        ("card-section-c", "card-section-a", false, "pCefAaBbcdqEr"),
        ("card-section-a", "card-q", true, "pqAaBbcdCefEr"),
        ("card-p", "card-section-c", true, "AaBbcdqCefpEr"),
        ("card-r", "card-q", false, "pAaBbcdrqCefE"),
        ("card-section-e", "card-p", false, "EpAaBbcdqCefr"),
        ("card-q", "card-p", false, "qpAaBbcdCefEr"),
        ("card-section-c", "card-r", true, "pAaBbcdqErCef"),
    ] {
        drag(&mut book, source, target, after, false);
        verify(&mut book, expected, &before);
    }
}

fn select_pair(book: &mut Novel<'_>, first: &'static str, second: &'static str) {
    book.click(first);
    let at = book.cx.debug_bounds(second).unwrap().center();
    let modifiers = Modifiers {
        control: true,
        ..Default::default()
    };
    book.cx.simulate_mouse_down(at, MouseButton::Left, modifiers);
    book.cx.simulate_mouse_up(at, MouseButton::Left, modifiers);
    book.cx.run_until_parked();
}

#[gpui::test]
fn batch_in_binder_order(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    select_pair(&mut book, "card-r", "card-p");
    drag(&mut book, "card-p", "card-section-a", true, false);
    verify(&mut book, "AaBbcdprqCefE", &before);
    book.click("card-section-a");
    select_pair(&mut book, "card-p", "card-q");
    book.keys("alt-down");
    verify(&mut book, "AaBbcdCefpqEr", &before);
}

#[gpui::test]
fn boundaries_and_cancel(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    drag(&mut book, "card-section-a", "card-q", false, false);
    book.click("card-p");
    book.keys("alt-up");
    book.click("card-r");
    book.keys("alt-down");
    drag(&mut book, "card-p", "card-q", true, true);
    assert_eq!(persisted(&mut book).structure, before.structure);
    assert!(!book.drawn("undo-binder"));
    book.click("drill-a");
    book.keys("home alt-up end alt-down");
    assert_eq!(persisted(&mut book).structure, before.structure);
    assert!(!book.drawn("undo-binder"));
    book.keys("alt-up");
    verify(&mut book, "pAadBbcqCefEr", &before);
}

#[gpui::test]
fn filtered_moves_cannot_cross_parents(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    book.click("filter-missing");
    select_pair(&mut book, "card-p", "card-d");
    drag(&mut book, "card-p", "card-q", true, false);
    book.keys("escape");
    drag(&mut book, "card-b", "card-d", true, false);
    book.click("card-b");
    book.keys("alt-up");
    assert!(!book.drawn("undo-binder"));
    assert_eq!(persisted(&mut book).structure, before.structure);
}

#[gpui::test]
fn outline_drops_after_subtrees_and_respects_sibling_boundaries(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    book.cx.simulate_resize(size(px(1600.), px(1800.)));
    book.keys("ctrl-alt-v o alt-z home");
    let drag_row = |book: &mut Novel<'_>, source, target, after| {
        let from = book.cx.debug_bounds(source).unwrap().center();
        book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        book.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
        book.cx.run_until_parked();
        let row = book.cx.debug_bounds(target).unwrap();
        let to = point(row.center().x, if after { row.bottom() - px(5.) } else { row.top() + px(5.) });
        book.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        book.cx.run_until_parked();
        let line = book.cx.debug_bounds("outline-drop-line");
        book.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        book.cx.run_until_parked();
        line
    };
    let bottom = book.cx.debug_bounds("outline-d").unwrap().bottom();
    let line = drag_row(&mut book, "outline-p", "outline-section-a", true).expect("insertion after A");
    assert_eq!(line.bottom(), bottom);
    assert_eq!(book.selected(), Some(scene("p")));
    verify(&mut book, "AaBbcdpqCefEr", &before);
    assert!(drag_row(&mut book, "outline-q", "outline-section-a", true).is_none());
    assert!(drag_row(&mut book, "outline-b", "outline-d", false).is_none());
    book.keys("home down down down down");
    assert_eq!(book.selected(), Some(scene("b")));
    book.keys("alt-up");
    assert_eq!(persisted(&mut book).structure, before.structure);
    assert!(!book.drawn("undo-binder"));
    book.keys("home");
    drag_row(&mut book, "outline-d", "outline-section-b", false).expect("insertion before B");
    verify(&mut book, "pAadBbcqCefEr", &before);
    book.keys("home s");
    book.click("outline-d-title");
    book.keys("alt-up");
    assert!(drag_row(&mut book, "outline-d", "outline-section-b", false).is_none());
    assert_eq!(persisted(&mut book).structure, before.structure);
    assert!(!book.drawn("undo-binder"));
    book.click("restore-order");
    book.click("outline-d-title");
    book.keys("alt-up");
    verify(&mut book, "pAadBbcqCefEr", &before);
}

#[gpui::test]
fn filtered_root_uses_hidden_siblings(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    book.workspace.update(book.cx, |ws, cx| {
        for id in ["p", "r"] {
            let mut meta = ws.project.document(&slug(id)).unwrap().meta().clone();
            meta.status = DocumentStatus::Revised;
            ws.project.set_document_meta(meta).unwrap();
        }
        ws.story_changed(cx);
    });
    book.cx.run_until_parked();
    let before = persisted(&mut book);
    book.filter_cards("filter-status", "Revised");
    assert!(!book.drawn("card-q"));
    drag(&mut book, "card-r", "card-p", true, false);
    verify(&mut book, "prAaBbcdqCefE", &before);
}

#[gpui::test]
fn rejects_stale_target_and_scope(cx: &mut TestAppContext) {
    use crate::manuscript::{ItemRef, corkboard::reorder::CardMove};
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    book.workspace.update_in(book.cx, |ws, window, cx| {
        for (scope, target) in [(None, "missing"), (Some(slug("a")), "q"), (None, "d"), (None, "p")] {
            let movement = CardMove {
                scope,
                parent: None,
                sources: vec![ItemRef::Document(slug("p"))],
                target: ItemRef::Document(slug(target)),
                after: true,
            };
            ws.reorder_cards(&movement, window, cx);
        }
        let moved = CardMove {
            scope: None,
            parent: Some(slug("a")),
            sources: vec![ItemRef::Document(slug("p"))],
            target: ItemRef::Document(slug("q")),
            after: true,
        };
        ws.reorder_cards(&moved, window, cx);
    });
    book.cx.run_until_parked();
    assert_eq!(persisted(&mut book).structure, before.structure);
    assert!(!book.drawn("undo-binder"));
}

#[gpui::test]
fn invalid_hover_clears_a_valid_mark(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    book.click("filter-missing");
    let from = book.cx.debug_bounds("card-p").unwrap().center();
    let over = book.cx.debug_bounds("card-q").unwrap();
    let to = point(over.right() - px(10.), over.center().y);
    book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
    for invalid in [from, book.cx.debug_bounds("card-a").unwrap().center()] {
        book.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        book.cx.run_until_parked();
        assert!(book.drawn("board-drop-line"));
        book.cx.simulate_mouse_move(invalid, MouseButton::Left, Modifiers::none());
        book.cx.run_until_parked();
        assert!(!book.drawn("board-drop-line"));
    }
    book.keys("escape");
    assert_eq!(persisted(&mut book).structure, before.structure);
    assert!(!book.drawn("undo-binder"));
}

#[gpui::test]
fn scrolling_across_wrapped_rows_keeps_the_target_under_the_pointer(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let before = persisted(&mut book);
    book.cx.simulate_resize(size(px(960.), px(600.)));
    book.cx.run_until_parked();
    let bounds = book.cx.debug_bounds("card-p").unwrap();
    let from = bounds.center();
    let edge = point(bounds.right() - px(10.), book.cx.debug_bounds("corkboard").unwrap().bottom() - px(24.));
    book.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
    book.cx.simulate_mouse_move(edge, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    book.cx.executor().advance_clock(std::time::Duration::from_secs(2));
    book.cx.run_until_parked();
    let target = book.cx.debug_bounds("card-r").unwrap();
    let to = point(target.right() - px(10.), target.center().y);
    book.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    assert!(book.drawn("board-drop-line"));
    book.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    book.cx.run_until_parked();
    verify(&mut book, "AaBbcdqCefErp", &before);
}
