//! Multi-level outlining in Outline and Corkboard: drilling down into acts and
//! chapters, navigating back up to parent levels, expanding/collapsing lower
//! levels, section synopses, smart pattern-based creation prompts, chapter-view
//! title inheritance, and frictionless deletion of blank entries.

use gpui::{ScrollDelta, ScrollEvent, TestAppContext, point, px, size};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use longhand_core::levels::ProjectPreset;
use longhand_core::{Project, Slug};

use super::{Novel, UiStateStore, init, open, slug};
use crate::binder::{BinderRef, ManuscriptView};

fn three_level_novel(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let levels = ProjectPreset::ActChapter.levels();
    let mut project = Project::create_with_levels(dir.path().join("epic"), "Epic", levels).unwrap();
    let ch1 = project.structure.sections[0].id.clone();
    let act1 = project.create_section(&slug("act"), "Act I", None).unwrap();
    project.move_section(&ch1, Some(&act1)).unwrap();
    let ch2 = project.create_section(&slug("chapter"), "Chapter 2", Some(&act1)).unwrap();
    project.append_document(&ch2, "The Storm").unwrap();
    let act2 = project.create_section(&slug("act"), "Act II", None).unwrap();
    let _ = act2;
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_resize(size(px(1400.), px(900.)));
    cx.run_until_parked();
    Novel { _dir: dir, workspace, cx }
}

#[gpui::test]
fn whole_manuscript_cards_show_documents_across_folders_and_clear_filters(cx: &mut TestAppContext) {
    let mut novel = three_level_novel(cx);
    novel.keys("ctrl-alt-v c");
    novel.filter_cards("filter-status", "Final");
    novel.click("whole-manuscript");
    assert_eq!(novel.at().0, Some(BinderRef::Manuscript(ManuscriptView::Corkboard)));
    novel.workspace.read_with(novel.cx, |ws, cx| {
        assert!(!ws.planning.filters.active());
        let board = ws.manuscript().unwrap();
        for id in ["untitled-scene", "the-storm"] {
            assert!(board.shows(&slug(id), cx), "missing {id}");
        }
    });
}

#[gpui::test]
fn table_command_shows_the_whole_tree_from_inside_a_chapter(cx: &mut TestAppContext) {
    let mut novel = three_level_novel(cx);
    novel.keys("ctrl-alt-v o");
    assert!(novel.drawn("whole-manuscript"));
    assert!(novel.drawn("planning-table"));
    novel.keys("ctrl-shift-p");
    novel.type_text("table");
    novel.keys("enter");
    assert_eq!(novel.at().0, Some(BinderRef::Manuscript(ManuscriptView::Outline)));
    for item in ["columns", "outline-untitled-scene", "outline-the-storm"] {
        assert!(novel.drawn(item), "missing {item}");
    }
}

#[gpui::test]
fn table_actions_share_the_selected_and_hovered_row_backgrounds(cx: &mut TestAppContext) {
    let mut novel = super::setup(cx);
    novel.keys("ctrl-alt-v o backspace alt-z c escape home down right");
    let check = |novel: &mut Novel<'_>, row, selected, hovered| {
        let pointer = novel.cx.debug_bounds(row).unwrap().center();
        novel.cx.update(|window, cx| window.simulate_mouse_move(pointer, cx));
        novel.cx.run_until_parked();
        let active = novel.cx.debug_bounds(selected).unwrap().center();
        let hover = novel.cx.debug_bounds(hovered).unwrap().center();
        novel.cx.update(|window, cx| {
            let scale = window.scale_factor();
            let quads = window.painted_quads();
            // A second coat of the same translucent fill darkens just the button
            // (docs/spec/planning.md#plan-012). Compare every layer with the rest of the row.
            for (icon, fill) in [(active, cx.theme().list_active), (hover, cx.theme().list_hover)] {
                let layers = |x| {
                    let at = point(x, icon.y).scale(scale);
                    quads.iter()
                        .filter(|q| q.bounds.contains(&at) && q.content_mask.bounds.contains(&at))
                        .filter(|q| !q.background.is_transparent())
                        .map(|q| q.background)
                        .collect::<Vec<_>>()
                };
                let row = layers(pointer.x);
                assert!(row.contains(&fill.into()));
                assert_eq!(layers(icon.x), row);
            }
        });
        novel.cx.update(|window, cx| window.simulate_mouse_move(hover, cx));
        novel.cx.run_until_parked();
        novel.cx.update(|window, cx| {
            let at = hover.scale(window.scale_factor());
            assert!(window.painted_quads().iter().any(|q| {
                q.bounds.contains(&at) && q.content_mask.bounds.contains(&at) && q.background == cx.theme().danger.into()
            }));
        });
    };
    check(&mut novel, "outline-harbour", "delete-scene-untitled-scene", "delete-scene-harbour");
    novel.keys("up");
    let title = novel.cx.debug_bounds("outline-heading-Chapter 2").unwrap();
    check(&mut novel, "outline-section-chapter-2", "delete-section-chapter-1", "delete-section-chapter-2");
    let buttons = novel.cx.debug_bounds("drill-chapter-2").unwrap();
    let shortened = novel.cx.debug_bounds("outline-heading-Chapter 2").unwrap();
    assert!(shortened.right() <= buttons.left());
    assert!(title.right() > buttons.right(), "hidden actions leave space for the title");
    novel.keys("down");
    assert!(!novel.drawn("delete-section-chapter-2"));
    assert_eq!(novel.cx.debug_bounds("outline-heading-Chapter 2"), Some(title));
}

#[gpui::test]
fn outline_drills_down_steps_up_expands_and_edits_section_synopsis(cx: &mut TestAppContext) {
    let mut novel = three_level_novel(cx);
    novel.keys("ctrl-alt-v o backspace backspace");
    assert!(novel.drawn("outline-section-act-i"));
    assert!(!novel.drawn("outline-section-chapter-1"));
    assert!(!novel.drawn("outline-the-storm"));
    novel.keys("alt-z");
    assert!(novel.drawn("outline-section-chapter-1"));
    assert!(novel.drawn("outline-the-storm"));

    // Collapse all rolls everything up to Act I and Act II only.
    novel.click("collapse-all");
    assert!(novel.drawn("outline-section-act-i"));
    assert!(novel.drawn("outline-section-act-ii"));
    assert!(!novel.drawn("outline-section-chapter-1"));
    assert!(!novel.drawn("outline-the-storm"));

    // Drill down into Act I: now Chapters are the top level, with parent nav back to Project.
    novel.click("outline-section-act-i");
    novel.click("drill-act-i");
    assert!(novel.drawn("planning-up-parent"));
    assert!(novel.drawn("outline-section-chapter-1"));
    assert!(novel.drawn("outline-section-chapter-2"));
    assert!(!novel.drawn("outline-section-act-ii"));

    // Expand all inside Act I reveals all scenes across all chapters in Act I.
    novel.click("expand-all");
    assert!(novel.drawn("outline-untitled-scene"));
    assert!(novel.drawn("outline-the-storm"));

    // Collapse Chapter 2 individually hides only its scenes.
    novel.click("outline-toggle-chapter-2");
    assert!(!novel.drawn("outline-the-storm"));
    assert!(novel.drawn("outline-untitled-scene"));

    // Edit Chapter 1's synopsis directly in the inspector after selecting its row.
    novel.keys("ctrl-alt-i");
    novel.click("outline-section-chapter-1");
    assert_eq!(novel.selected(), Some(BinderRef::Section(slug("chapter-1"))));
    novel.click("inspector-section-synopsis");
    novel.type_text("A quiet harbour morning.");
    novel.cx.run_until_parked();
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert_eq!(ws.project.structure.section(&slug("chapter-1")).unwrap().synopsis, "A quiet harbour morning.");
    });

    // Navigate back up to Project via the parent nav link.
    novel.click("planning-up-parent");
    assert!(!novel.drawn("planning-up-parent"));
    assert!(novel.drawn("outline-section-act-i"));
    assert!(novel.drawn("outline-section-act-ii"));
}

#[gpui::test]
fn corkboard_drills_down_and_edits_folder_synopses(cx: &mut TestAppContext) {
    let mut novel = three_level_novel(cx);
    novel.keys("ctrl-alt-v c backspace backspace");
    assert!(novel.drawn("card-section-act-i"));
    assert!(novel.drawn("card-section-act-ii"));
    assert!(!novel.drawn("card-the-storm"));

    // Edit Act I's synopsis directly on its section card.
    novel.click("card-synopsis-section-act-i");
    novel.type_text("The setup.");
    novel.keys("escape");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert_eq!(ws.project.structure.section(&slug("act-i")).unwrap().synopsis, "The setup.");
    });

    // Each scope shows just its direct children.
    novel.click("drill-act-i");
    assert!(novel.drawn("planning-up-parent"));
    assert!(novel.drawn("card-section-chapter-1"));
    assert!(novel.drawn("card-section-chapter-2"));
    assert!(!novel.drawn("card-the-storm"));
    novel.click("drill-chapter-2");
    assert!(novel.drawn("card-the-storm"));

    novel.keys("backspace");
    assert_eq!(novel.selected(), Some(BinderRef::Section(slug("chapter-2"))));
    novel.click("planning-up-parent");
    assert_eq!(novel.at().0, Some(BinderRef::Manuscript(ManuscriptView::Corkboard)));
    assert!(novel.drawn("card-section-act-i"));
}

#[gpui::test]
fn adding_from_outline_and_smart_delete_handles_blank_items(cx: &mut TestAppContext) {
    let mut novel = three_level_novel(cx);
    novel.keys("ctrl-alt-v o backspace backspace");

    // Add an empty folder at the project root.
    novel.click("planning-add");
    novel.click("menu-item-New folder…");
    assert!(novel.cx.update(|w, cx| w.has_active_dialog(cx)));
    novel.type_text("Act III");
    novel.keys("enter");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert_eq!(ws.project.structure.section(&slug("act-iii")).unwrap().title, "Act III");
    });

    // The default title on the empty Act II lets the writer delete it immediately.
    novel.click("outline-section-act-ii");
    novel.click("delete-section-act-ii");
    assert!(!novel.cx.update(|w, cx| w.has_active_dialog(cx)), "blank section deletes without modal");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert!(ws.project.structure.section(&slug("act-ii")).is_none());
    });
    novel.click("undo-binder");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert!(ws.project.structure.section(&slug("act-ii")).is_some());
    });

    // Adding a scene inside Chapter 2 via its inline '+' prompts for a title.
    novel.keys("alt-z");
    novel.click("outline-section-chapter-2");
    novel.click("add-in-chapter-2");
    novel.click("menu-item-New document…");
    assert!(novel.cx.update(|w, cx| w.has_active_dialog(cx)));
    novel.type_text("Aftermath");
    novel.keys("enter");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert_eq!(ws.project.document(&slug("aftermath")).unwrap().meta().title, "Aftermath");
    });

    // Deleting a non-blank scene ("Aftermath") asks for confirmation first.
    novel.click("outline-aftermath");
    novel.click("delete-scene-aftermath");
    assert!(novel.cx.update(|w, cx| w.has_active_dialog(cx)), "named scene asks for confirmation");
    novel.keys("escape");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert!(ws.project.document(&slug("aftermath")).is_some());
    });

    // Deleting a blank scene ("untitled-scene") skips confirmation and supports Undo.
    novel.keys("backspace home enter alt-z");
    novel.click("outline-untitled-scene");
    novel.click("delete-scene-untitled-scene");
    assert!(!novel.cx.update(|w, cx| w.has_active_dialog(cx)), "blank scene deletes immediately");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert!(ws.project.document(&slug("untitled-scene")).is_none());
    });
    novel.click("undo-binder");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert!(ws.project.document(&slug("untitled-scene")).is_some());
    });
}

#[gpui::test]
fn palette_names_immediate_scene_creation_in_a_chapter(cx: &mut TestAppContext) {
    let mut novel = three_level_novel(cx);
    novel.workspace.update_in(novel.cx, |ws, w, cx| {
        ws.open_item(BinderRef::Section(slug("chapter-2")), true, w, cx);
    });
    novel.cx.run_until_parked();
    novel.keys("ctrl-shift-p");
    novel.type_text("New scene");
    assert_eq!(crate::picker::testing::rows(novel.cx).first().map(String::as_str), Some("New scene"));
}

#[gpui::test]
fn new_scene_from_chapter_text_editor_inherits_chapter_name_without_prompting(cx: &mut TestAppContext) {
    let mut novel = three_level_novel(cx);
    novel.workspace.update_in(novel.cx, |ws, w, cx| {
        ws.project.rename_section(&slug("chapter-2"), "The Tempest").unwrap();
        ws.structure_changed(cx);
        ws.open_item(BinderRef::Section(slug("chapter-2")), true, w, cx);
    });
    novel.cx.run_until_parked();
    assert!(novel.drawn("reading-header-new"));

    // Clicking "New scene" in the chapter Read header creates immediately without prompting,
    // inheriting the chapter's title.
    novel.click("reading-header-new");
    assert!(!novel.cx.update(|w, cx| w.has_active_dialog(cx)), "no prompt from chapter text editor");
    novel.workspace.read_with(novel.cx, |ws, _| {
        let scenes: Vec<Slug> = ws.project.structure.documents_in(&slug("chapter-2")).cloned().collect();
        assert_eq!(scenes.len(), 2);
        let added = ws.project.document(&scenes[1]).unwrap();
        assert_eq!(added.meta().title, "The Tempest");
    });
}

#[gpui::test]
fn outline_vertical_and_horizontal_scrolling_keep_columns_anchored(cx: &mut TestAppContext) {
    let mut novel = three_level_novel(cx);
    novel.workspace.update(novel.cx, |ws, cx| {
        let ch2 = slug("chapter-2");
        for i in 1..=40 {
            ws.project.append_document(&ch2, &format!("Scene {i}")).unwrap();
        }
        ws.structure_changed(cx);
    });
    novel.keys("ctrl-alt-v o backspace backspace alt-z c escape");
    novel.pick("c", "Show all columns");

    let wheel = |novel: &mut Novel<'_>, delta: ScrollDelta| {
        let pos = novel.cx.debug_bounds("outline").unwrap().center();
        novel.cx.simulate_event(ScrollEvent { position: pos, delta, ..Default::default() });
        novel.cx.run_until_parked();
    };

    // 1. Wide window (all columns fit, zero horizontal overflow): vertical scrolling
    //    must not shift the page horizontally.
    novel.cx.simulate_resize(size(px(1900.), px(900.)));
    novel.cx.run_until_parked();
    let title_left = novel.cx.debug_bounds("outline-sort-title").unwrap().left();
    let status_left = novel.cx.debug_bounds("outline-sort-status").unwrap().left();
    for delta in [
        ScrollDelta::Pixels(point(px(0.), px(-80.))),
        ScrollDelta::Lines(point(0., -3.)),
        ScrollDelta::Pixels(point(px(-3.), px(-40.))),
        ScrollDelta::Pixels(point(px(0.), px(-160.))),
        ScrollDelta::Pixels(point(px(0.), px(400.))),
    ] {
        wheel(&mut novel, delta);
        assert_eq!(
            novel.cx.debug_bounds("outline-sort-title").unwrap().left(),
            title_left,
            "vertical scroll must not shift the title column"
        );
        assert_eq!(
            novel.cx.debug_bounds("outline-sort-status").unwrap().left(),
            status_left,
            "vertical scroll must not scroll columns horizontally"
        );
    }

    // Verify vertical scrolling actually moved the list down.
    assert!(novel.drawn("outline-scene-1"));
    for _ in 0..8 {
        wheel(&mut novel, ScrollDelta::Pixels(point(px(0.), px(-120.))));
    }
    assert!(!novel.drawn("outline-scene-1"), "vertical scroll should move past the top scenes");
    assert!(novel.drawn("outline-scene-25"), "vertical scroll should bring lower scenes into view");
    assert_eq!(novel.cx.debug_bounds("outline-sort-title").unwrap().left(), title_left);
    assert_eq!(novel.cx.debug_bounds("outline-sort-status").unwrap().left(), status_left);

    // Scroll back to the top so scene-1 is visible for alignment checks below.
    for _ in 0..10 {
        wheel(&mut novel, ScrollDelta::Pixels(point(px(0.), px(200.))));
    }
    assert!(novel.drawn("outline-scene-1"));

    // 2. Narrower window (columns overflow horizontally): vertical scroll still stays vertical,
    // horizontal scroll moves only the non-title columns, and overscroll never shifts the page.
    novel.cx.simulate_resize(size(px(900.), px(700.)));
    novel.cx.run_until_parked();
    let title_left = novel.cx.debug_bounds("outline-sort-title").unwrap().left();
    let status_left = novel.cx.debug_bounds("outline-sort-status").unwrap().left();

    wheel(&mut novel, ScrollDelta::Pixels(point(px(0.), px(-90.))));
    assert_eq!(novel.cx.debug_bounds("outline-sort-title").unwrap().left(), title_left);
    assert_eq!(novel.cx.debug_bounds("outline-sort-status").unwrap().left(), status_left);

    wheel(&mut novel, ScrollDelta::Pixels(point(px(-120.), px(0.))));
    let scrolled_status = novel.cx.debug_bounds("outline-sort-status").unwrap().left();
    assert_eq!(novel.cx.debug_bounds("outline-sort-title").unwrap().left(), title_left);
    assert!(scrolled_status < status_left, "horizontal scroll should move columns left");
    assert_eq!(
        novel.cx.debug_bounds("outline-scene-1-status").unwrap().left(),
        scrolled_status,
        "header and rows must stay horizontally aligned"
    );

    // Vertical scroll while horizontally scrolled keeps the horizontal position intact.
    wheel(&mut novel, ScrollDelta::Pixels(point(px(0.), px(-60.))));
    assert_eq!(novel.cx.debug_bounds("outline-sort-title").unwrap().left(), title_left);
    assert_eq!(novel.cx.debug_bounds("outline-sort-status").unwrap().left(), scrolled_status);

    // Overscrolling past the right edge and past the left edge must not shift the page or desync headers.
    wheel(&mut novel, ScrollDelta::Pixels(point(px(-5000.), px(0.))));
    let right_threads = novel.cx.debug_bounds("outline-sort-threads").unwrap().left();
    assert_eq!(novel.cx.debug_bounds("outline-sort-title").unwrap().left(), title_left);
    assert_eq!(novel.cx.debug_bounds("outline-scene-1-threads").unwrap().left(), right_threads);

    wheel(&mut novel, ScrollDelta::Pixels(point(px(5000.), px(0.))));
    assert_eq!(novel.cx.debug_bounds("outline-sort-title").unwrap().left(), title_left);
    assert_eq!(novel.cx.debug_bounds("outline-sort-status").unwrap().left(), status_left);
    assert_eq!(novel.cx.debug_bounds("outline-scene-1-status").unwrap().left(), status_left);
}

#[gpui::test]
fn compact_table_resizes_without_sorting(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton};

    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let (workspace, cx) = open(cx, project.root(), store.clone());
    cx.simulate_resize(size(px(1400.), px(900.)));
    cx.run_until_parked();
    let mut novel = Novel { _dir: dir, workspace, cx };
    novel.keys("ctrl-alt-v c");
    let display = novel.cx.debug_bounds("corkboard-display").unwrap();
    assert!(display.left() >= novel.cx.debug_bounds("filter-missing").unwrap().right());
    novel.keys("ctrl-alt-v o c escape");
    assert!(!novel.drawn("outline-sort-synopsis"));
    let before = novel.cx.debug_bounds("outline-sort-status").unwrap();
    let from = novel.cx.debug_bounds("outline-resize-status").unwrap().center();
    let to = from + point(px(42.), px(0.));
    novel.cx.simulate_mouse_move(from, None, Modifiers::none());
    novel.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    for at in [from + point(px(8.), px(0.)), to] {
        novel.cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
        novel.cx.run_until_parked();
    }
    novel.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    novel.cx.run_until_parked();
    let after = novel.cx.debug_bounds("outline-sort-status").unwrap();
    assert_eq!(after.right(), before.right() + px(42.));
    assert_eq!(store.load().views["outline"]["widths"]["status"].as_integer(), Some(162));
    assert!(!novel.drawn("restore-order"));
    novel.keys("ctrl-alt-v c ctrl-alt-v o");
    assert_eq!(novel.cx.debug_bounds("outline-sort-status").unwrap().size.width, after.size.width);
}
