//! Binder identities and navigation survive changes to planning metadata.

use super::*;
use crate::manuscript::model::tests::mixed_tree;
use longhand_core::structure::CollationHint;

fn mixed(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = mixed_tree(&dir.path().join("novel"));
    let (workspace, cx) = open(cx, project.root(), UiStateStore::none());
    Novel { _dir: dir, workspace, cx }
}

#[gpui::test]
fn ancestor_breadcrumb_selects_the_child_on_the_path(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    book.keys("ctrl-alt-v c");
    book.click("drill-a");
    book.click("drill-b");
    book.click("planning-crumb-0");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("a"))));
    book.keys("ctrl-alt-v o enter down enter");
    book.click("planning-crumb-0");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("a"))));
}

#[gpui::test]
fn legacy_levels_and_new_metadata_leave_the_same_root_items(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let mut project = mixed_tree(&root);
    project.set_section_synopsis(&slug("a"), "The arrival").unwrap();
    project.set_section_hint(&slug("a"), Some(CollationHint::Chapter)).unwrap();
    drop(project);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update(cx, |ws, _| {
        for view in ["corkboard", "outline"] {
            let state = toml::from_str("card_level = 'chapter'\n[levels]\nroot = 'part'").unwrap();
            ws.view_states.insert(view.into(), state);
        }
    });
    let mut book = Novel { _dir: dir, workspace, cx };
    book.keys("ctrl-alt-v c");
    assert!(book.drawn("card-synopsis-section-a"));
    assert!(book.drawn("card-q"));
    assert!(!book.drawn("card-b"));
    assert!(!book.drawn("board-level-contents"));
    book.keys("ctrl-alt-v o");
    assert!(book.drawn("outline-section-a"));
    assert!(book.drawn("outline-q"));
    assert!(!book.drawn("outline-section-b"));
    book.workspace.read_with(book.cx, |ws, cx| {
        let states = ws.current_view_states(cx);
        for view in ["corkboard", "outline"] {
            assert!(!states[view].contains_key("levels"));
            assert!(!states[view].contains_key("card_level"));
        }
    });
}

#[gpui::test]
fn outline_expansion_and_nested_selection_follow_the_writer(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    book.cx.simulate_resize(size(px(1400.), px(1000.)));
    book.keys("ctrl-alt-v o");
    assert!(!book.drawn("outline-toggle-e"));
    assert!(!book.drawn("outline-section-b"));
    book.click("outline-toggle-a");
    assert!(book.drawn("outline-d"));
    assert!(!book.drawn("outline-c"));
    book.keys("down down down z down down");
    assert_eq!(book.selected(), Some(scene("c")));
    book.keys("ctrl-alt-v c");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("a"))));
    book.keys("ctrl-alt-v o");
    assert_eq!(book.selected(), Some(scene("c")));
    book.click("outline-toggle-a");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("a"))));
    assert!(!book.drawn("outline-c"));
    book.keys("z");
    assert!(book.drawn("outline-c"), "B stayed expanded inside A");
    book.click("outline-c");
    book.keys("ctrl-alt-v c");
    book.click("card-q");
    book.keys("ctrl-alt-v o");
    assert_eq!(book.selected(), Some(scene("q")));
    book.keys("shift-z");
    assert!(!book.drawn("outline-c"));
    assert_eq!(book.selected(), Some(scene("q")));
}

#[gpui::test]
fn sorting_keeps_the_outline_tree_together(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    let order = book.order();
    book.cx.simulate_resize(size(px(1400.), px(1000.)));
    book.keys("ctrl-alt-v o alt-z s home");
    assert_eq!(book.selected(), Some(BinderRef::Section(slug("a"))));
    book.keys("down down down");
    assert_eq!(book.selected(), Some(scene("b")));
    book.keys("alt-down");
    assert_eq!(book.order(), order);
    book.keys("s home");
    assert_eq!(book.selected(), Some(scene("r")));
    book.keys("end");
    assert_eq!(book.selected(), Some(scene("a")));
    book.click("restore-order");
    book.keys("home down down down down down");
    assert_eq!(book.selected(), Some(scene("c")));
    assert_eq!(book.order(), order);
}

#[gpui::test]
fn scopes_and_expansions_are_independent_in_two_panes(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    book.cx.simulate_resize(size(px(1600.), px(1000.)));
    book.keys("ctrl-alt-v o down z enter");
    assert_eq!(book.at().0, Some(BinderRef::Section(slug("a"))));
    book.keys("down z");
    assert!(book.drawn("outline-c"));
    book.workspace.update_in(book.cx, |ws, window, cx| {
        ws.open_to_side(BinderRef::Manuscript(ManuscriptView::Corkboard), window, cx);
    });
    book.click("drill-c");
    assert_eq!(book.at().0, Some(BinderRef::Section(slug("c"))));
    book.keys("f6");
    assert_eq!(book.at().0, Some(BinderRef::Section(slug("a"))));
    assert!(book.drawn("outline-c"));
    book.keys("ctrl-alt-v c ctrl-alt-v o");
    assert!(book.drawn("outline-c"));
    book.keys("backspace");
    assert!(book.drawn("outline-section-b"));
    assert!(!book.drawn("outline-c"), "B expands independently in each scope");
}

#[gpui::test]
fn switching_commits_the_active_table_cell_with_distinct_document_ids(cx: &mut TestAppContext) {
    let mut book = mixed(cx);
    book.keys("ctrl-alt-v o c escape");
    book.double_click("outline-q-title");
    assert!(book.drawn("outline-edit-q-Title"));
    book.type_text("The quay");
    book.keys("ctrl-alt-v c");
    assert_eq!(book.selected(), Some(scene("q")));
    assert_eq!(book.meta("q").title, "The quay");
    book.workspace.read_with(book.cx, |ws, _| {
        assert_eq!(ws.project.structure.section_of(&slug("q")).unwrap().id, slug("document-q"));
    });
}
