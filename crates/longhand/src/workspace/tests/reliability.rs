//! Formatted prose through the real keymaps, the saved HTML and both
//! Office writers. Re-read the output to check paragraph and style runs.

use gpui::{ClipboardItem, TestAppContext, VisualTestContext};
use gpui_base::input::{Cut, Paste};
use longhand_core::Project;
use longhand_core::export::{self, ManuscriptOptions};
use longhand_core::import::{docx, odt, split::SourceKind};
use longhand_core::manuscript::{Book, BookOptions};

use super::{editor_text, open_with_root, select, setup_with_root};
use crate::config::{Config, KeymapConfig, Preset};
use crate::ui_state::UiStateStore;

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn office_round_trip(cx: &mut TestAppContext, preset: Preset) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Novel");
    Project::create(&root, "Novel").unwrap();
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    if preset != Preset::Standard {
        keys(cx, "i");
    }
    let html = "<p>A <i>quiet day</i>.</p><p><b>Wait</b> here.<br>Why?</p>";
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
        "A quiet day.\r\nWait here.\nWhy?".into(), format!("text/html:{html}"),
    ));
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    let pasted = "A *quiet day*.\n\n**Wait** here.\\\nWhy?";
    assert_eq!(editor_text(&workspace, cx), pasted);
    select(&workspace, 8..8, cx);
    keys(cx, "enter");
    let split = "A *quiet*\n\n*day*.\n\n**Wait** here.\\\nWhy?";
    assert_eq!(editor_text(&workspace, cx), split);
    // Cross a closing delimiter and a paragraph boundary, then undo.
    select(&workspace, 5..12, cx);
    keys(cx, "backspace");
    assert_eq!(editor_text(&workspace, cx), "A *quday*.\n\n**Wait** here.\\\nWhy?");
    keys(cx, if preset == Preset::Standard { "ctrl-z" } else { "escape u" });
    assert_eq!(editor_text(&workspace, cx), split);
    keys(cx, "ctrl-s");
    let reopened = Project::open(&root).unwrap();
    let scene = reopened.structure.scenes().next().unwrap();
    assert_eq!(reopened.scene(scene).unwrap().prose(), split);
    let book = Book::from_project(&reopened, None, &BookOptions::default()).unwrap();
    let options = ManuscriptOptions::default();
    for doc in [
        docx::read(&export::docx(&book, &options).unwrap()).unwrap(),
        odt::read(&export::odt(&book, &options).unwrap()).unwrap(),
    ] {
        let paragraphs: Vec<_> = doc.blocks.iter().filter(|b| b.kind == SourceKind::Paragraph)
            .map(|b| b.text.as_str()).collect();
        assert_eq!(paragraphs, ["A *quiet*", "*day*.", "**Wait** here.\\\nWhy?"]);
    }
}

#[gpui::test]
fn standard_to_office(cx: &mut TestAppContext) {
    office_round_trip(cx, Preset::Standard);
}

#[gpui::test]
fn helix_to_office(cx: &mut TestAppContext) {
    office_round_trip(cx, Preset::Helix);
}

#[gpui::test]
fn vim_to_office(cx: &mut TestAppContext) {
    office_round_trip(cx, Preset::Vim);
}

#[gpui::test]
fn balanced_cut_and_paste_each_undo_in_one_step(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let original = "Mara *ran home* early.";
    cx.simulate_input(original);
    select(&workspace, 10..16, cx);
    cx.dispatch_action(Cut);
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Mara *ran* early.");
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "*home* ");
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Mara *ran* *home* early.");
    keys(cx, "ctrl-z");
    assert_eq!(editor_text(&workspace, cx), "Mara *ran* early.");
    keys(cx, "ctrl-z");
    assert_eq!(editor_text(&workspace, cx), original);
}

#[gpui::test]
fn space_and_rich_paste_at_hidden_markers(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("A *word*.");
    select(&workspace, 3..7, cx);
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
        "name".into(), "text/html:<em>name</em>".into(),
    ));
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "A *name*.");
    select(&workspace, 7..7, cx);
    cx.simulate_input(" ");
    assert_eq!(editor_text(&workspace, cx), "A *name* .");
    keys(cx, "ctrl-z");
    assert_eq!(editor_text(&workspace, cx), "A *name*.");
}

#[gpui::test]
fn single_line_breaks_in_pasted_dialogue_are_paragraphs_only_in_formatted_scenes(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.write_to_clipboard(ClipboardItem::new_string("“Ready?”\n“Yes.”".into()));
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "“Ready?”\n\n“Yes.”");
    keys(cx, "ctrl-z ctrl-e");
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "“Ready?”\n“Yes.”");
}
