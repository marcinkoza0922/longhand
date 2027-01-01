//! Opening and editing side by side.
use std::fs;
use std::path::PathBuf;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, px, size};
use longhand_core::{Project, Slug};

use super::{init, open_with_root as open, select};
use crate::binder::{BinderRef, ManuscriptView, StoryView};
use crate::ui_state::UiStateStore;
use crate::workspace::{SaveState, Workspace};
mod navigation_tests;
mod motion;
mod related;
mod desktop;
fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn scene(id: &str) -> BinderRef {
    BinderRef::Document(slug(id))
}
fn entity(id: &str) -> BinderRef {
    BinderRef::Entity(slug(id))
}

/// A project with two scenes ("untitled-scene", empty and open, and
/// "harbour") and two characters.
fn project(dir: &tempfile::TempDir) -> PathBuf {
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.append_document(&chapter, "Harbour").unwrap();
    project.create_entity(&slug("character"), "Mara").unwrap();
    project.create_entity(&slug("character"), "Tobin").unwrap();
    project.root().to_path_buf()
}

struct Novel<'a> {
    dir: tempfile::TempDir,
    root: PathBuf,
    workspace: Entity<Workspace>,
    cx: &'a mut VisualTestContext,
}

impl Novel<'_> {
    fn go(&mut self, item: BinderRef) {
        self.workspace.update_in(self.cx, |ws, window, cx| ws.open_item(item, true, window, cx));
        self.cx.run_until_parked();
    }

    fn beside(&mut self, item: BinderRef) {
        self.workspace.update_in(self.cx, |ws, window, cx| ws.open_to_side(item, window, cx));
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    /// What the left pane and the right one show, and whether the right leads.
    fn panes(&mut self) -> (Option<BinderRef>, Option<BinderRef>, bool) {
        self.workspace.read_with(self.cx, |ws, _| {
            let lead = ws.pane.target().cloned();
            let beside = ws.beside.as_ref().and_then(|pane| pane.target().cloned());
            if ws.lead_right && ws.beside.is_some() { (beside, lead, true) } else { (lead, beside, false) }
        })
    }

    /// The text of the pane that doesn't lead.
    fn text_beside(&mut self) -> String {
        self.workspace.read_with(self.cx, |ws, cx| {
            let open = ws.beside.as_ref().unwrap().open.as_ref().unwrap();
            open.prose(cx).unwrap().read(cx).text(cx)
        })
    }

    fn click(&mut self, selector: &'static str) {
        let at = self.cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn")).center();
        self.cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        self.cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn save(&mut self) {
        self.workspace.update(self.cx, |ws, cx| ws.save_now(cx));
        self.cx.run_until_parked();
    }
}

fn setup(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_resize(size(px(1600.), px(900.)));
    cx.run_until_parked();
    Novel { dir, root, workspace, cx }
}

#[gpui::test]
fn text_color_in_focus_mode_targets_the_second_pane(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("First.");
    novel.beside(scene("harbour"));
    novel.type_text("Second.");
    select(&novel.workspace, 0..6, novel.cx);
    novel.cx.dispatch_action(crate::workspace::ToggleFocusMode);
    novel.cx.run_until_parked();
    novel.cx.dispatch_action(crate::editor::draft::TextColor);
    novel.cx.run_until_parked();
    novel.type_text("123456");
    novel.keys("enter");
    assert_eq!(novel.text_beside(), "First.");
    assert_eq!(super::editor_text(&novel.workspace, novel.cx), "[Second]{.run color=#123456}.");
}

#[gpui::test]
fn selected_prose_in_the_other_pane_cannot_supply_a_passage(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("First.");
    select(&novel.workspace, 0..5, novel.cx);
    novel.beside(scene("harbour"));
    novel.type_text("Second.");
    novel.keys("ctrl-alt-m");
    assert!(novel.cx.debug_bounds("prompt-hint").is_none());
    novel.workspace.read_with(novel.cx, |ws, _| assert!(ws.notice.as_deref().unwrap().contains("select text")));
    novel.keys("ctrl-shift-p");
    let rows = crate::picker::testing::rows(novel.cx);
    assert!(rows.contains(&"Suggest change…".into()));
    for title in ["Add comment…", "Move selection to cuts", "Send selection to notes"] {
        assert!(rows.contains(&format!("({title})")), "{title}");
    }
    novel.keys("escape f6 ctrl-alt-m");
    assert!(novel.cx.debug_bounds("prompt-hint").is_some());
}

#[gpui::test]
fn opens_to_the_side_and_the_keyboard_goes_there(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("Mara came in.");
    novel.beside(entity("mara"));
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("mara")), true));
    assert!(novel.cx.debug_bounds("pane-left").is_some() && novel.cx.debug_bounds("pane-right").is_some());

    novel.keys("ctrl-alt-p");
    novel.type_text("A pilot.");
    novel.save();
    assert_eq!(novel.text_beside(), "Mara came in.");
    let sheet = fs::read_to_string(novel.root.join("codex/characters/mara.md")).unwrap();
    assert!(sheet.contains("A pilot."), "{sheet}");

    // Opening something else opens it in the pane with the keyboard.
    novel.go(entity("tobin"));
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("tobin")), true));
    novel.beside(entity("mara"));
    assert_eq!(novel.panes(), (Some(entity("mara")), Some(entity("tobin")), false));
}

#[gpui::test]
fn toggling_clean_page_updates_both_panes_without_changing_the_lead(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-h");
    for (side, text) in [(false, "Left."), (true, "Right.")] {
        if side {
            novel.beside(scene("harbour"));
        }
        novel.type_text(text);
        select(&novel.workspace, 0..4, novel.cx);
        novel.keys("ctrl-alt-m");
        novel.type_text("Check this.");
        novel.keys("ctrl-enter");
    }
    let before = novel.panes();
    let marks = |novel: &mut Novel<'_>| {
        novel.workspace.read_with(novel.cx, |ws, cx| {
            ws.prose_editors(cx).iter().map(|e| e.read(cx).marks().len()).collect::<Vec<_>>()
        })
    };
    assert_eq!(marks(&mut novel), [1, 1]);
    novel.keys("ctrl-alt-h");
    assert_eq!(marks(&mut novel), [0, 0]);
    assert_eq!(novel.panes(), before);
    novel.keys("ctrl-alt-h");
    assert_eq!(marks(&mut novel), [1, 1]);
    assert_eq!(novel.panes(), before);
}

#[gpui::test]
fn the_pane_with_the_keyboard_leads(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.beside(scene("harbour"));
    let shown =
        |novel: &mut Novel| novel.workspace.read_with(novel.cx, |ws, cx| (ws.open_document_id().cloned(), ws.target(cx)));
    assert_eq!(shown(&mut novel), (Some(slug("harbour")), Some(scene("harbour"))));

    novel.keys("f6");
    assert_eq!(shown(&mut novel), (Some(slug("untitled-scene")), Some(scene("untitled-scene"))));
    novel.type_text("Left.");
    novel.click("pane-right");
    assert_eq!(shown(&mut novel), (Some(slug("harbour")), Some(scene("harbour"))));
    assert_eq!(novel.text_beside(), "Left.");
    let left = fs::read_to_string(novel.root.join(super::SCENE)).unwrap();
    assert!(left.contains("Left.</p>"), "what was typed is saved as the keyboard leaves: {left}");
}

#[gpui::test]
fn a_document_is_in_one_pane_at_a_time(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.beside(entity("mara"));
    novel.go(scene("untitled-scene"));
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("mara")), false), "it goes to its pane");

    // A second request for the open document offers a choice of companion.
    novel.go(scene("harbour"));
    novel.beside(scene("harbour"));
    novel.keys("escape");
    assert_eq!(novel.panes(), (Some(scene("harbour")), Some(entity("mara")), false));
}

#[gpui::test]
fn split_on_the_first_document_needs_no_history(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.beside(scene("untitled-scene"));
    assert!(crate::picker::testing::rows(novel.cx).iter().any(|name| name == "Outline"));
    novel.keys("escape");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), None, false));
    novel.keys("ctrl-1 ctrl-enter");
    novel.type_text("Outline");
    novel.keys("enter");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(BinderRef::Manuscript(ManuscriptView::Outline)), true));
}

#[gpui::test]
fn planning_buttons_and_split_menu_keep_the_original_scene(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("Wait.");
    let buttons = ["pane-view-corkboard", "pane-view-outline", "pane-view-threads"];
    for (button, view) in buttons.into_iter().zip(ManuscriptView::ALL) {
        novel.click(button);
        assert_eq!(novel.panes(), (Some(BinderRef::Section(slug("chapter-1"))), None, false));
        novel.workspace.read_with(novel.cx, |ws, _| assert_eq!(ws.manuscript().unwrap().view(), view));
        novel.keys("alt-left");
        assert_eq!(novel.panes(), (Some(scene("untitled-scene")), None, false));
    }
    let board = BinderRef::Manuscript(ManuscriptView::Corkboard);
    novel.type_text(" Now.");
    let split = novel.cx.debug_bounds("pane-split").unwrap();
    let glasses = novel.cx.debug_bounds("open-reading-mode").unwrap();
    assert!(glasses.center().x > split.center().x);
    novel.click("pane-split");
    novel.keys("down enter");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(board), true));
    assert_eq!(novel.text_beside(), "Wait. Now.");
}

#[gpui::test]
fn a_pane_closes(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("First.");
    novel.beside(scene("harbour"));
    novel.type_text("Second.");
    novel.keys("ctrl-w");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), None, false));
    novel.type_text(" More.");
    novel.save();
    let text = |path: &str| fs::read_to_string(novel.root.join(path)).unwrap();
    assert!(text(super::SCENE).contains("First. More.</p>"));
    assert!(text("manuscript/scenes/harbour.html").contains("Second.</p>"));

    // The button closes its own pane, whichever leads.
    novel.beside(scene("harbour"));
    novel.click("close-pane-left");
    assert_eq!(novel.panes(), (Some(scene("harbour")), None, false));
    assert!(novel.cx.debug_bounds("pane-header-single").is_some());
    assert!(novel.cx.debug_bounds("pane-split").is_some());
}

#[gpui::test]
fn the_binder_opens_to_the_side(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-1 down ctrl-enter");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(scene("harbour")), true));
    // Looking through the binder leaves a document in the other pane there.
    novel.keys("ctrl-1 up");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(scene("harbour")), true));
    novel.keys("enter");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(scene("harbour")), false));
}

#[gpui::test]
fn a_picker_opens_to_the_side(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-shift-e");
    novel.type_text("tobin");
    assert!(novel.cx.debug_bounds("picker-hint-Ctrl+Enter opens to the side   ·   Esc clears search").is_some());
    novel.keys("ctrl-enter");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("tobin")), true));
}

#[gpui::test]
fn a_name_opens_to_the_side(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("Mara came in.");
    select(&novel.workspace, 1..1, novel.cx);
    novel.keys("shift-f12");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("mara")), true));
}

#[gpui::test]
fn the_document_beside_follows_the_project(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("Mara came in.");
    novel.save();
    novel.beside(entity("mara"));

    // Another program writes to the scene that is beside.
    let path = novel.root.join(super::SCENE);
    let text = fs::read_to_string(&path).unwrap().replace("came in", "went out");
    fs::write(&path, text).unwrap();
    novel.workspace.update_in(novel.cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    novel.cx.run_until_parked();
    assert_eq!(novel.text_beside(), "Mara went out.");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("mara")), true), "and nothing else moved");

    // Deleting it closes its pane.
    fs::remove_file(&path).unwrap();
    novel.workspace.update_in(novel.cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    novel.cx.run_until_parked();
    assert_eq!(novel.panes(), (Some(entity("mara")), None, false));
}

#[gpui::test]
fn another_id_is_followed_in_both_panes(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.beside(entity("mara"));
    novel
        .workspace
        .update(novel.cx, |ws, cx| ws.change_document_id(&slug("untitled-scene"), &slug("arrival"), cx).unwrap());
    novel.cx.run_until_parked();
    assert_eq!(novel.panes(), (Some(scene("arrival")), Some(entity("mara")), true));
    novel.keys("f6");
    novel.type_text("Here.");
    novel.save();
    let text = fs::read_to_string(novel.root.join("manuscript/scenes/arrival.html")).unwrap();
    assert!(text.contains("Here.</p>"), "{text}");
}

#[gpui::test]
fn two_story_views_side_by_side(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    let view = |view| BinderRef::View(view);
    novel.go(view(StoryView::Timeline));
    novel.beside(view(StoryView::Knowledge));
    assert_eq!(novel.panes(), (Some(view(StoryView::Timeline)), Some(view(StoryView::Knowledge)), true));
}

#[gpui::test]
fn focus_mode_and_narrow_windows_show_one(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.keys("ctrl-alt-i");
    novel.beside(scene("harbour"));
    novel.keys("ctrl-alt-z");
    assert!(novel.cx.debug_bounds("pane-left").is_none(), "only the pane that leads");
    novel.keys("ctrl-alt-z");
    assert!(novel.cx.debug_bounds("pane-left").is_some());

    novel.cx.simulate_resize(size(px(700.), px(700.)));
    novel.cx.run_until_parked();
    assert!(novel.cx.debug_bounds("pane-left").is_none(), "no room for both");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(scene("harbour")), true), "but both are open");
    novel.keys("f6");
    let open = novel.workspace.read_with(novel.cx, |ws, _| ws.open_document_id().cloned());
    assert_eq!(open, Some(slug("untitled-scene")), "and it shows the one with the keyboard");
    novel.click("pane-tab-1");
    assert!(novel.panes().2);
    novel.cx.simulate_resize(size(px(940.), px(640.)));
    novel.cx.run_until_parked();
    novel.click("show-both");
    assert!(novel.cx.debug_bounds("pane-left").is_some());
    assert!(novel.cx.debug_bounds("inspector-rail").is_some());
    novel.cx.simulate_resize(size(px(1280.), px(800.)));
    novel.cx.run_until_parked();
    assert!(novel.cx.debug_bounds("pane-left").is_some());
    assert!(novel.cx.debug_bounds("inspector-rail").is_none());
}

#[gpui::test]
fn both_panes_are_back_the_next_time(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let store = dir.path().join("state.toml");
    {
        let (workspace, cx) = open(cx, &root, UiStateStore::at(store.clone()));
        workspace.update_in(cx, |ws, window, cx| ws.open_to_side(entity("mara"), window, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("f6");
        cx.run_until_parked();
    }
    let (workspace, cx) = open(cx, &root, UiStateStore::at(store));
    let mut novel = Novel { dir, root, workspace, cx };
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("mara")), false));
    novel.type_text("Here.");
    assert!(novel.dir.path().exists());
    let text = novel.workspace.read_with(novel.cx, |ws, cx| ws.document_editor().unwrap().read(cx).text(cx));
    assert_eq!(text, "Here.", "the keyboard is where it was");
}

/// A document that can't be saved stays in its pane, which says so, and
/// leaving the project asks about it.
#[gpui::test]
fn the_document_beside_can_be_in_conflict(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("Mine.");
    let path = novel.root.join(super::SCENE);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{text}\nTheirs.")).unwrap();
    novel.workspace.update_in(novel.cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    novel.cx.run_until_parked();
    novel.beside(entity("mara"));
    let state = |novel: &mut Novel| {
        novel.workspace.read_with(novel.cx, |ws, _| {
            let beside = ws.beside.as_ref().unwrap();
            (matches!(beside.save_state, SaveState::Conflict), matches!(ws.pane.save_state, SaveState::Saved))
        })
    };
    assert_eq!(state(&mut novel), (true, true));
    assert_eq!(novel.text_beside(), "Mine.", "the writer's text is kept");
    novel.cx.dispatch_action(crate::workspace::SaveSnapshot);
    novel.cx.run_until_parked();
    novel.type_text("Conflicted draft");
    novel.keys("enter");
    assert!(longhand_core::vcs::snapshot::list(&novel.root).unwrap().is_empty());
    assert_eq!(state(&mut novel), (true, true));
    novel.keys("ctrl-shift-x");
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert!(ws.export_dialog.is_none());
        assert!(ws.notice.as_ref().unwrap().contains("other pane"));
    });
    assert_eq!(state(&mut novel), (true, true));
    let may_leave = novel.workspace.update(novel.cx, |ws, cx| ws.save_all_to_leave(cx));
    assert!(!may_leave);
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("mara")), false), "it is the open one now");
}

#[gpui::test]
fn toolbar_targets_the_scene_beside_the_focused_sheet(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("First.");
    select(&novel.workspace, 0..5, novel.cx);
    novel.beside(entity("mara"));
    assert!(novel.panes().2);
    novel.click("fmt-underline");
    assert!(!novel.panes().2);
    assert_eq!(super::editor_text(&novel.workspace, novel.cx), "[First]{.run underline=yes}.");
    assert_eq!(novel.text_beside(), "");
}

#[gpui::test]
fn clicking_a_calendar_or_other_binder_item_opens_in_the_last_focused_pane(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.workspace.update(novel.cx, |ws, cx| {
        let toml = "name = \"Calder\"\n\n[[month]]\nname = \"Thaw\"\ndays = 365\n";
        ws.project.save_calendar_text(&slug("calder"), toml).unwrap();
        ws.set_binder_tab(crate::ui_state::BinderTab::Codex, cx);
        ws.story_changed(cx);
        ws.binder.update(cx, |tree, cx| tree.expand(&crate::binder::CALENDARS.id(), cx));
    });
    novel.cx.run_until_parked();
    let calder = BinderRef::Calendar(slug("calder"));
    let gregorian = BinderRef::Calendar(slug("gregorian"));
    let timeline = BinderRef::View(StoryView::Timeline);

    // Right pane was focused last: clicking a calendar opens it in the right pane.
    novel.beside(entity("mara"));
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("mara")), true));
    novel.click("binder-calendar:calder");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(calder.clone()), true));

    // Focus the left pane, then click another calendar and Timeline: both open on the left.
    novel.click("pane-left");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(calder.clone()), false));
    novel.click("binder-calendar:gregorian");
    assert_eq!(novel.panes(), (Some(gregorian.clone()), Some(calder.clone()), false));
    novel.click("binder-view:timeline");
    assert_eq!(novel.panes(), (Some(timeline.clone()), Some(calder.clone()), false));

    // Focus the right pane, filter the binder, and click a scene: opens on the right even while filter has focus.
    novel.click("pane-right");
    novel.keys("ctrl-1 ctrl-f");
    novel.type_text("harbour");
    novel.click("binder-scene:harbour");
    assert_eq!(novel.panes(), (Some(timeline), Some(scene("harbour")), true));
}
