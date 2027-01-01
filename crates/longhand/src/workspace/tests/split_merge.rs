//! Splitting the open scene at the cursor and merging a scene with the next:
//! what opens, that editors don't put the old text back, the commits and the
//! session's words.

use gpui::TestAppContext;
use longhand_core::Slug;
use longhand_core::vcs::history;

use super::init;
use super::manuscript::{Novel, start};
use crate::binder::{BinderRef};
use crate::workspace::{MergeWithNextScene, MergeWithPreviousFile, SplitScene};

const TEXT: &str = "One ran.\n\nTwo sat.";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn scene(id: &str) -> BinderRef {
    BinderRef::Document(slug(id))
}

fn novel(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let novel = start(cx, &[("untitled-scene", TEXT), ("harbour", "Three."), ("storm", "Four.")]);
    novel.cx.run_until_parked();
    novel
}

impl Novel<'_> {
    fn open(&mut self, item: BinderRef) {
        self.workspace.update_in(self.cx, |ws, window, cx| ws.open_item(item, true, window, cx));
        self.cx.run_until_parked();
    }

    fn set_cursor(&mut self, at: usize) {
        self.workspace.update_in(self.cx, |ws, window, cx| {
            ws.prose_editor(cx).unwrap().update(cx, |editor, cx| editor.set_cursor(at, window, cx));
        });
    }


    fn split(&mut self) {
        self.cx.dispatch_action(SplitScene);
        self.cx.run_until_parked();
    }

    /// Merge, choosing the order in the combination preview.
    fn merge(&mut self, choice: &'static str) {
        self.cx.dispatch_action(MergeWithNextScene);
        self.cx.run_until_parked();
        self.click(choice);
    }

    /// A scene's text once everything is saved.
    fn prose(&mut self, id: &str) -> Option<String> {
        self.workspace.update(self.cx, |ws, cx| {
            ws.save_now(cx);
            ws.in_other_pane(cx, |ws, cx| ws.save_now(cx));
        });
        self.cx.run_until_parked();
        self.workspace.read_with(self.cx, |ws, _| ws.project.document(&slug(id)).map(|s| s.prose().to_owned()))
    }

    fn notice(&mut self) -> String {
        self.workspace.read_with(self.cx, |ws, _| ws.notice.clone().unwrap_or_default().to_string())
    }

    /// The last commits' messages, the newest first.
    fn commits(&mut self, count: usize) -> Vec<String> {
        let root = self.workspace.read_with(self.cx, |ws, _| ws.project.root().to_path_buf());
        let log = history::log(&root, None, count).unwrap();
        log.commits.into_iter().map(|commit| commit.summary).collect()
    }
}

#[gpui::test]
fn splits_at_the_cursor_and_opens_the_rest(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    novel.open(scene("untitled-scene"));
    novel.set_cursor(0);
    novel.type_text("Number ");
    novel.set_cursor("Number One ran.\n\n".len());
    novel.split();
    assert_eq!(novel.order(), ["untitled-scene", "untitled-scene-2", "harbour", "storm"]);
    let new = Some(scene("untitled-scene-2"));
    assert_eq!((novel.at().0, novel.at().2), (new.clone(), new));
    assert_eq!(novel.prose("untitled-scene").as_deref(), Some("Number One ran."));
    assert_eq!(novel.prose("untitled-scene-2").as_deref(), Some("Two sat."));
    assert!(novel.cx.debug_bounds("undo-binder").is_some());
    let commits = novel.commits(2);
    assert_eq!(commits[0], "Split “Untitled scene”: the rest is “Untitled scene 2”");
    assert_ne!(commits[0], commits[1]);

    let words = novel.workspace.read_with(novel.cx, |ws, _| ws.writing.running.clone().unwrap());
    assert_eq!((words.added, words.removed), (1, 0), "only what was typed");
    novel.type_text("And ");
    novel.keys("alt-left");
    assert_eq!(novel.at().0, Some(scene("untitled-scene")), "Back to the first");
    assert_eq!(novel.prose("untitled-scene").as_deref(), Some("Number One ran."));
    assert_eq!(novel.prose("untitled-scene-2").as_deref(), Some("And Two sat."));
}

#[gpui::test]
fn ctrl_z_undoes_typing_then_split(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    novel.open(scene("untitled-scene"));
    novel.set_cursor(10);
    novel.split();
    novel.type_text("And ");
    novel.keys("ctrl-z");
    assert_eq!(novel.order().len(), 4);
    novel.keys("ctrl-z");
    assert_eq!(novel.order().len(), 3);
    novel.workspace.read_with(novel.cx, |ws, cx| {
        let (id, editor) = ws.annotated_document(cx).unwrap();
        assert_eq!(id, slug("untitled-scene"));
        assert_eq!(editor.read(cx).cursor(cx), 10);
    });
    assert_eq!(novel.prose("untitled-scene").as_deref(), Some(TEXT));
}

#[gpui::test]
fn ctrl_z_only_reverses_a_split_in_the_second_scene(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    novel.open(scene("untitled-scene"));
    novel.set_cursor(10);
    novel.split();
    novel.open(scene("harbour"));
    novel.keys("ctrl-z");
    assert_eq!(novel.order().len(), 4);
    novel.open(scene("untitled-scene"));
    novel.set_cursor(0);
    novel.type_text("And ");
    novel.open(scene("untitled-scene-2"));
    novel.keys("ctrl-z");
    assert_eq!(novel.order().len(), 4);
    assert_eq!(novel.prose("untitled-scene").as_deref(), Some("And One ran."));
}

#[gpui::test]
fn binder_undo_reunites_a_split_but_protects_subsequent_edits(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    novel.open(scene("untitled-scene"));
    novel.set_cursor(10);
    novel.split();
    novel.cx.dispatch_action(crate::workspace::binder_undo::UndoBinder);
    novel.cx.run_until_parked();
    assert_eq!(novel.order(), ["untitled-scene", "harbour", "storm"]);
    assert_eq!(novel.prose("untitled-scene").as_deref(), Some(TEXT));
    assert_eq!(novel.prose("untitled-scene-2"), None);
    novel.open(scene("untitled-scene"));
    novel.set_cursor(10);
    novel.split();
    novel.type_text("And ");
    novel.cx.dispatch_action(crate::workspace::binder_undo::UndoBinder);
    novel.cx.run_until_parked();
    assert!(novel.notice().contains("Couldn't undo"), "{}", novel.notice());
    assert_eq!(novel.prose("untitled-scene-2").as_deref(), Some("And Two sat."));
}

#[gpui::test]
fn a_split_takes_the_next_number_that_is_free(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    let title = |novel: &mut Novel<'_>, of: &str| novel.workspace.read_with(novel.cx, |ws, _| ws.next_title(of));
    assert_eq!(title(&mut novel, "Untitled scene"), "Untitled scene 2");
    novel.open(scene("untitled-scene"));
    novel.set_cursor(10);
    novel.split();
    assert_eq!(title(&mut novel, "Untitled scene"), "Untitled scene 3");
    assert_eq!(title(&mut novel, "Untitled scene 2"), "Untitled scene 3");
    assert_eq!(title(&mut novel, "Berlin 1945"), "Berlin 1945 2");
}

#[gpui::test]
fn says_what_a_split_needs(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    novel.open(scene("untitled-scene"));
    novel.set_cursor(0);
    novel.split();
    assert!(novel.notice().contains("text before and after the cursor"), "{}", novel.notice());
    assert_eq!(novel.order().len(), 3);
}

#[gpui::test]
fn merges_with_the_next_file(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    novel.open(scene("untitled-scene"));
    novel.merge("combine-Append");
    assert_eq!(novel.order(), ["untitled-scene", "storm"]);
    assert_eq!(novel.at().0, Some(scene("untitled-scene")));
    assert_eq!(novel.prose("untitled-scene").as_deref(), Some("One ran.\n\nTwo sat.\n\nThree."));
    assert_eq!(novel.prose("harbour"), None);
    assert!(novel.commits(1)[0].starts_with("Combined files in “Untitled scene”"));

    novel.cx.dispatch_action(MergeWithNextScene);
    novel.cx.run_until_parked();
    assert!(novel.notice().contains("neighbouring file"), "storm is in the next: {}", novel.notice());
}

#[gpui::test]
fn merges_with_the_previous_file_and_keeps_the_selected_file(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    novel.open(scene("harbour"));
    novel.cx.dispatch_action(MergeWithPreviousFile);
    novel.cx.run_until_parked();
    novel.click("combine-Prepend");
    assert_eq!(novel.order(), ["harbour", "storm"]);
    assert_eq!(novel.prose("harbour").as_deref(), Some("One ran.\n\nTwo sat.\n\nThree."));
    novel.keys("ctrl-z");
    assert_eq!(novel.order(), ["untitled-scene", "harbour", "storm"]);
}

#[gpui::test]
fn merges_scenes_open_side_by_side(cx: &mut TestAppContext) {
    for (lead, beside) in [("untitled-scene", "harbour"), ("harbour", "untitled-scene")] {
        let mut novel = novel(cx);
        novel.open(scene(lead));
        novel.workspace.update_in(novel.cx, |ws, window, cx| ws.open_to_side(scene(beside), window, cx));
        novel.cx.run_until_parked();
        novel.set_cursor(0);
        novel.type_text("So ");
        novel.workspace.update_in(novel.cx, |ws, window, cx| {
            ws.combine_drop(&scene("untitled-scene"), &scene("harbour"), window, cx);
        });
        novel.cx.run_until_parked();
        novel.click("combine-Append");
        let text =
            if beside == "harbour" { "One ran.\n\nTwo sat.\n\nSo Three." } else { "So One ran.\n\nTwo sat.\n\nThree." };
        assert_eq!(novel.prose("untitled-scene").as_deref(), Some(text), "{beside} beside");
        assert_eq!(novel.prose("harbour"), None);
        assert_eq!(novel.at().0, Some(scene("untitled-scene")));
        assert!(novel.workspace.read_with(novel.cx, |ws, _| ws.beside.is_none()), "one pane is left");
    }
}

#[gpui::test]
fn merging_on_the_corkboard_stays_there(cx: &mut TestAppContext) {
    let mut novel = novel(cx);
    novel.keys("ctrl-alt-v c");
    novel.keys("home");
    novel.merge("combine-Append");
    assert_eq!(novel.at().0, Some(BinderRef::Section(slug("chapter-1"))));
    assert_eq!(novel.selected(), Some(scene("untitled-scene")));
    assert!(novel.cx.debug_bounds("card-harbour").is_none());
    assert_eq!(novel.prose("untitled-scene").as_deref(), Some("One ran.\n\nTwo sat.\n\nThree."));
}
