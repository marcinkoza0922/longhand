//! The Manuscript document: the corkboard and the outline, what is edited
//! and moved in them, and the binder's selection going along.

mod continuity;
mod corkboard;
mod outlining;
mod overview;
mod planning;
mod threads;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};
use longhand_core::manifest::StartupOpen;
use longhand_core::scene::{SceneMeta, SceneStatus};
use longhand_core::{Project, Slug};

use super::{init, open_with_root as open};
use crate::binder::{BinderRef, ManuscriptView};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn scene(id: &str) -> BinderRef {
    BinderRef::Scene(slug(id))
}

pub(super) struct Novel<'a> {
    _dir: tempfile::TempDir,
    pub(super) workspace: Entity<Workspace>,
    pub(super) cx: &'a mut VisualTestContext,
}

impl Novel<'_> {
    fn drawn(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    pub(super) fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    pub(super) fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    pub(super) fn click(&mut self, selector: &'static str) {
        let at = self.cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn")).center();
        self.cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        self.cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        self.cx.run_until_parked();
    }

    pub(super) fn double_click(&mut self, selector: &'static str) {
        let position = self.cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
        for click_count in [1, 2] {
            self.cx.simulate_event(gpui::MouseDownEvent { position, click_count, ..Default::default() });
            self.cx.simulate_event(gpui::MouseUpEvent { position, click_count, ..Default::default() });
        }
        self.cx.run_until_parked();
    }

    /// What is open, what is selected in it and what the binder has selected.
    pub(super) fn at(&mut self) -> (Option<BinderRef>, Option<BinderRef>, Option<BinderRef>) {
        self.workspace.read_with(self.cx, |ws, cx| (ws.pane.target().cloned(), ws.view_selection(cx), ws.target(cx)))
    }

    pub(super) fn selected(&mut self) -> Option<BinderRef> {
        let (_, view, binder) = self.at();
        assert_eq!(view, binder, "the binder goes along");
        view
    }

    pub(super) fn order(&mut self) -> Vec<String> {
        self.workspace.read_with(self.cx, |ws, _| ws.project.structure.scenes().map(ToString::to_string).collect())
    }

    pub(super) fn meta(&mut self, id: &str) -> SceneMeta {
        self.workspace.update(self.cx, |ws, cx| ws.save_now(cx));
        self.cx.run_until_parked();
        self.workspace.read_with(self.cx, |ws, _| ws.project.scene(&slug(id)).unwrap().meta().clone())
    }
}

/// Two chapters: "untitled-scene" and "harbour" in the first, "storm" in the
/// second.
fn setup(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    start(cx, &[])
}

/// Open the novel, with this in its scenes.
pub(super) fn start<'a>(cx: &'a mut TestAppContext, prose: &[(&str, &str)]) -> Novel<'a> {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let first = project.structure.sections[0].id.clone();
    project.create_scene(&first, "Harbour").unwrap();
    let second = project.create_section(&slug("chapter"), "Chapter 2", None).unwrap();
    project.create_scene(&second, "Storm").unwrap();
    for (id, text) in prose {
        project.save_scene_prose(&slug(id), text).unwrap();
    }
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_resize(size(px(1400.), px(900.)));
    cx.run_until_parked();
    Novel { _dir: dir, workspace, cx }
}

#[gpui::test]
fn the_manuscript_row_opens_the_view_shown_last(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.click("binder-group:manuscript");
    let corkboard = BinderRef::Manuscript(ManuscriptView::Corkboard);
    assert_eq!(
        novel.at(),
        (Some(corkboard), Some(BinderRef::Section(slug("chapter-1"))), None),
        "Manuscript row stays highlighted in the binder"
    );
    novel.keys("ctrl-alt-v o");
    let outline = Some(BinderRef::Manuscript(ManuscriptView::Outline));
    assert_eq!(novel.at().0, outline);
    novel.workspace.update_in(novel.cx, |ws, window, cx| ws.open_item(scene("storm"), true, window, cx));
    novel.click("binder-group:manuscript");
    assert_eq!(
        novel.at(),
        (outline, Some(scene("storm")), None),
        "opens at the scene the writer comes from while keeping Manuscript highlighted"
    );
}

#[gpui::test]
fn card_details_leads_to_settings_before_the_first_field(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-v c d");
    assert!(novel.drawn("planning-choice-Open project settings"));
    novel.keys("enter");
    assert!(novel.drawn("settings-page-Schemas"));
}

#[gpui::test]
fn moves_between_cards_and_opens_one(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    novel.keys("right");
    assert_eq!(novel.selected(), Some(scene("harbour")));
    novel.keys("down");
    assert_eq!(novel.selected(), Some(scene("storm")), "a shorter row: its last card");
    novel.keys("up home");
    assert_eq!(novel.selected(), Some(scene("untitled-scene")));
    novel.keys("right");
    novel.keys("enter");
    assert_eq!(novel.at().0, Some(scene("harbour")));
    novel.keys("alt-left");
    assert_eq!(novel.at().0, Some(BinderRef::Manuscript(ManuscriptView::Corkboard)), "Back to the board");
    assert_eq!(novel.selected(), Some(BinderRef::Section(slug("chapter-1"))));
}

#[gpui::test]
fn a_scene_selected_on_the_board_opens_from_the_binder(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    novel.keys("right");
    novel.click("binder-scene:harbour");
    assert_eq!(novel.at().0, Some(scene("harbour")));
}

#[gpui::test]
fn writes_a_synopsis_on_its_card(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    novel.keys("right space");
    // Letters, spaces and the like are text there, not the board's keys.
    novel.type_text("The ship is late.");
    novel.keys("escape");
    assert_eq!(novel.meta("harbour").synopsis, "The ship is late.");
    novel.keys("left");
    assert_eq!(novel.selected(), Some(scene("untitled-scene")), "the keyboard is back on the board");
    novel.click("card-synopsis-storm");
    novel.type_text("Rain.");
    // One that has a synopsis is selected first, then edited.
    novel.click("card-synopsis-harbour");
    novel.keys("right left");
    novel.click("card-synopsis-harbour");
    novel.type_text(" And early.");
    assert_eq!(novel.meta("harbour").synopsis, "The ship is late. And early.");
    assert_eq!(novel.meta("storm").synopsis, "Rain.");
    assert_eq!(novel.at().0, Some(BinderRef::Manuscript(ManuscriptView::Corkboard)), "saving doesn't leave the board");
}

#[gpui::test]
fn moves_a_card_with_the_keyboard_and_the_mouse(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    novel.keys("right alt-up");
    assert_eq!(novel.order(), ["harbour", "untitled-scene", "storm"]);
    assert_eq!(novel.selected(), Some(scene("harbour")));
    // Onto the right half of the last card: after it, in its chapter.
    let from = novel.cx.debug_bounds("card-harbour").unwrap().center();
    let over = novel.cx.debug_bounds("card-storm").unwrap();
    let to = point(over.right() - px(20.), over.center().y);
    novel.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    novel.cx.simulate_mouse_move(from + point(px(6.), px(0.)), MouseButton::Left, Modifiers::none());
    novel.cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    novel.cx.run_until_parked();
    assert!(novel.cx.debug_bounds("board-drop-line").is_some(), "a mark shows where it goes");
    novel.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    novel.cx.run_until_parked();
    assert_eq!(novel.order(), ["untitled-scene", "storm", "harbour"]);
    assert_eq!(novel.at().0, Some(BinderRef::Manuscript(ManuscriptView::Corkboard)));
}

#[gpui::test]
fn a_new_scene_is_described_where_it_was_made(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    novel.keys("ctrl-n enter");
    novel.type_text("A letter comes.");
    assert_eq!(novel.order(), ["untitled-scene", "untitled-scene-2", "harbour", "storm"]);
    assert_eq!(novel.meta("untitled-scene-2").synopsis, "A letter comes.");
    novel.keys("ctrl-alt-v o ctrl-n");
    novel.type_text("The letter");
    novel.keys("enter");
    assert_eq!(novel.meta("the-letter").title, "The letter");
}

#[gpui::test]
fn clearing_the_title_in_the_outline_or_rename_dialog_restores_the_opening(cx: &mut TestAppContext) {
    init(cx);
    let mut novel = start(cx, &[("harbour", "High tide.")]);
    novel.keys("ctrl-alt-v o down space backspace enter");
    assert_eq!(novel.meta("harbour").title, "Untitled scene");
    novel.keys("f2");
    novel.type_text("Docks");
    novel.keys("enter");
    assert_eq!(novel.meta("harbour").title, "Docks");
    novel.keys("f2 backspace enter");
    assert_eq!(novel.meta("harbour").title, "Untitled scene");
    novel.workspace.read_with(novel.cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().label.as_ref(), "High tide.");
    });
}

#[gpui::test]
fn edits_the_outlines_cells(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    // GPUI delivers the input's blur event only in an active window.
    novel.cx.update(|window, _| window.activate_window());
    novel.cx.run_until_parked();
    novel.keys("ctrl-alt-v o v t a b l e enter down space");
    novel.type_text("The quay");
    let status = novel.meta("harbour").status;
    novel.keys("enter right space enter");
    assert_eq!(novel.meta("harbour").title, "The quay");
    assert_eq!(novel.meta("harbour").status, status, "Enter accepts the current status");
    novel.keys("space down enter");
    assert_ne!(novel.meta("harbour").status, SceneStatus::default(), "picked from the list");
    novel.keys("right right right space");
    novel.type_text("x12");
    assert!(novel.meta("harbour").goal_words.is_none(), "not a number");
    novel.keys("backspace backspace backspace");
    novel.type_text("1,200");
    novel.keys("enter");
    assert_eq!(novel.meta("harbour").goal_words, Some(1200));
    novel.keys("space 2 0");
    assert_eq!(novel.meta("harbour").goal_words, Some(1200), "a save ignores incomplete edits");
    novel.keys("x enter");
    assert_eq!(novel.meta("harbour").goal_words, Some(1200));
    novel.keys("backspace tab");
    assert_eq!(novel.meta("harbour").goal_words, Some(20), "Enter kept the invalid draft editable");
    novel.keys("left space 2 0 x ctrl-1");
    assert!(!novel.drawn("outline-edit-harbour-Goal"));
    assert_eq!(novel.meta("harbour").goal_words, Some(20));
    novel.keys("ctrl-2");
    assert_eq!(novel.selected(), Some(scene("harbour")));
    novel.keys("left left left left space");
    assert!(novel.drawn("outline-edit-harbour-Title"));
    novel.type_text("An accidental change");
    novel.keys("escape");
    assert!(!novel.drawn("outline-edit-harbour-Title"));
    assert_eq!(novel.meta("harbour").title, "The quay");
}

#[gpui::test]
fn explicit_save_commits_an_outline_cell(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-v o down space");
    assert!(novel.drawn("outline-edit-harbour-Title"));
    novel.type_text("A new title");
    novel.keys("ctrl-s");
    assert!(!novel.drawn("outline-edit-harbour-Title"));
    assert_eq!(novel.meta("harbour").title, "A new title");
    assert_eq!(novel.at().0, Some(BinderRef::Manuscript(ManuscriptView::Outline)));
}

#[gpui::test]
fn sorting_the_outline_leaves_the_manuscript_alone(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    let before = novel.order();
    novel.keys("ctrl-alt-v o s home");
    assert_eq!(novel.selected(), Some(scene("harbour")));
    novel.click("outline-sort-title");
    novel.keys("home");
    assert_eq!(novel.selected(), Some(scene("untitled-scene")), "the other way");
    novel.keys("s home down down down down");
    assert_eq!(novel.selected(), Some(scene("storm")), "the manuscript's order again");
    assert_eq!(novel.order(), before);
}

#[gpui::test]
fn the_inspector_and_the_views_show_the_same(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    novel.keys("right f2");
    novel.type_text("Quay");
    novel.keys("enter");
    assert_eq!(novel.meta("harbour").title, "Quay");
    novel.keys("ctrl-3");
    let inspected = novel.workspace.read_with(novel.cx, |ws, _| ws.inspected_scene());
    assert_eq!(inspected, Some(slug("harbour")));
}

#[gpui::test]
fn deleting_a_card_selects_the_next(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    novel.keys("right delete");
    assert_eq!(novel.order(), ["untitled-scene", "harbour", "storm"]);
    novel.keys("enter");
    assert_eq!(novel.order(), ["untitled-scene", "storm"]);
    assert_eq!(novel.selected(), Some(scene("storm")));
    novel.click("undo-binder");
    assert_eq!(novel.order(), ["untitled-scene", "harbour", "storm"]);
    assert_eq!(novel.selected(), Some(scene("harbour")));
}

#[gpui::test]
fn planning_views_confirm_and_undo_with_the_keyboard(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;

    let mut novel = setup(cx);
    let original = novel.order();
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    for keys in ["right", "ctrl-alt-v o home down down"] {
        novel.keys(keys);
        assert_eq!(novel.selected(), Some(scene("harbour")));
        novel.keys("delete");
        assert!(novel.cx.update(|w, cx| w.has_active_dialog(cx)), "{keys}");
        novel.keys("escape");
        assert_eq!(novel.order(), original);
        assert_eq!(novel.selected(), Some(scene("harbour")));
        novel.keys("delete");
        assert!(novel.cx.update(|w, cx| w.has_active_dialog(cx)), "{keys} after cancelling");
        novel.keys("enter");
        assert_eq!(novel.order(), ["untitled-scene", "storm"], "{keys}");
        novel.keys("ctrl-z");
        assert_eq!(novel.order(), original);
        assert_eq!(novel.selected(), Some(scene("harbour")));
    }
}

#[gpui::test]
fn opens_with_the_project(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| cx.global_mut::<crate::config::Config>().startup.open = StartupOpen::Corkboard);
    let mut novel = start(cx, &[]);
    assert_eq!(novel.at().0, Some(BinderRef::Manuscript(ManuscriptView::Corkboard)));
}

#[gpui::test]
fn reads_a_chapter_and_opens_a_scene_where_it_was_clicked(cx: &mut TestAppContext) {
    init(cx);
    let prose = [("untitled-scene", "The *ship* came in."), ("harbour", "She ran.\n\nNobody saw her go.")];
    let mut novel = start(cx, &prose);
    let chapter = novel.workspace.read_with(novel.cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    novel.click(format!("binder-section:{chapter}").leak());
    assert_eq!(
        novel.at(),
        (Some(BinderRef::Section(chapter.clone())), None, Some(BinderRef::Section(chapter.clone())))
    );
    assert!(novel.cx.debug_bounds("reading-scene-harbour").is_some(), "both scenes, one after the other");
    assert!(novel.cx.debug_bounds("reading-editor-harbour").is_some(), "inline editor mounted for each child");
    assert!(novel.cx.debug_bounds("reading-scene-storm").is_none(), "and no other chapter's");

    let check_header = |cx: &mut VisualTestContext, folder| {
        let header = cx.debug_bounds("pane-header-single").unwrap();
        assert!(cx.debug_bounds("pane-progress-single").is_none());
        for name in ["pane-words-single", "open-reading-mode"] {
            let control = cx.debug_bounds(name).unwrap();
            assert!(header.contains(&control.center()), "{name} belongs in the pane header");
        }
        let add = cx.debug_bounds("reading-header-new");
        assert_eq!(add.is_some(), folder);
        if let Some(add) = add {
            assert!(header.contains(&add.center()));
            let glasses = cx.debug_bounds("open-reading-mode").unwrap();
            let corkboard = cx.debug_bounds("pane-view-corkboard").unwrap();
            assert!(glasses.right() <= corkboard.left());
        }
    };
    check_header(novel.cx, true);
    novel.workspace.update(novel.cx, |_, cx| {
        cx.global_mut::<crate::config::Config>().editor.pane_word_count = false;
        cx.notify();
    });
    novel.cx.run_until_parked();
    assert!(novel.cx.debug_bounds("pane-words-single").is_none());
    assert!(novel.cx.debug_bounds("reading-header-new").is_some());
    novel.cx.update(|_, cx| cx.global_mut::<crate::config::Config>().editor.pane_word_count = true);
    // Double-clicking a scene's title opens it standalone; Back returns to the parent page.
    novel.double_click("reading-scene-harbour");
    check_header(novel.cx, false);
    assert_eq!(novel.at().0, Some(scene("harbour")));
    novel.keys("alt-left");
    assert_eq!(novel.at().0, Some(BinderRef::Section(chapter)), "Back to the page");
}

#[gpui::test]
fn reading_and_editing_use_the_same_page_in_focus_mode(cx: &mut TestAppContext) {
    init(cx);
    let mut novel = start(cx, &[("untitled-scene", "The ship came in.")]);
    novel.cx.simulate_resize(size(px(1920.), px(900.)));
    novel.keys("ctrl-alt-v r");
    let column = |novel: &mut Novel<'_>| novel.cx.debug_bounds("reading-editor-untitled-scene").unwrap().size.width;
    let normal = column(&mut novel);
    novel.keys("ctrl-alt-z");
    let wide = column(&mut novel);
    assert!(wide > normal);
    novel.keys("enter");
    let sheet = novel.cx.debug_bounds("sheet").unwrap().size.width;
    assert_eq!(sheet, wide);
    novel.keys("ctrl-k r");
    assert_eq!(column(&mut novel), wide);
    novel.keys("ctrl-alt-z");
    assert_eq!(column(&mut novel), normal);
}

#[gpui::test]
fn reads_the_whole_novel(cx: &mut TestAppContext) {
    init(cx);
    let long = "A line of the story.\n\n".repeat(60);
    let mut novel = start(cx, &["untitled-scene", "harbour", "storm"].map(|id| (id, long.as_str())));
    let top = |novel: &mut Novel<'_>| {
        novel.workspace.read_with(novel.cx, |ws, cx| ws.manuscript().unwrap().place(cx).map(|id| id.to_string()))
    };
    novel.keys("ctrl-alt-v r");
    assert_eq!(top(&mut novel).as_deref(), Some("untitled-scene"));
    novel.keys("] ]");
    assert_eq!(top(&mut novel).as_deref(), Some("harbour"));
    novel.keys("pagedown [");
    assert_eq!(top(&mut novel).as_deref(), Some("harbour"), "first to the start of this one");
    novel.keys("pagedown enter");
    assert_eq!(novel.at().0, Some(scene("harbour")));
    let cursor = novel.workspace.read_with(novel.cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).cursor(cx));
    assert!(cursor > 0, "at the paragraph at the top of the page");
    // The other views show the scene read, and reading starts at the one selected.
    novel.keys("ctrl-alt-v c");
    novel.click("board-level-scenes");
    novel.keys("end ctrl-alt-v r");
    assert_eq!(top(&mut novel).as_deref(), Some("storm"));
}

#[gpui::test]
fn a_chapter_read_follows_its_id_and_goes_when_deleted(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    let chapter = novel.workspace.read_with(novel.cx, |ws, _| ws.project.chapters().nth(1).unwrap().id.clone());
    novel.workspace.update_in(novel.cx, |ws, window, cx| {
        ws.open_item(BinderRef::Section(chapter.clone()), true, window, cx);
    });
    novel.keys("shift-f2 ctrl-a");
    novel.type_text("two");
    novel.keys("enter");
    assert_eq!(novel.at().0, Some(BinderRef::Section(slug("two"))));
    assert!(novel.cx.debug_bounds("reading-scene-storm").is_some());
    novel.workspace.update(novel.cx, |ws, cx| {
        ws.project.delete_section(&slug("two")).unwrap();
        ws.structure_changed(cx);
    });
    novel.cx.run_until_parked();
    assert_eq!(novel.workspace.read_with(novel.cx, |ws, _| ws.pane.target().cloned()), None);
}
