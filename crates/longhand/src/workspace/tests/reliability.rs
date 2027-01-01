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
        "A quiet day.\r\nWait here.\nWhy?".into(),
        format!("text/html:{html}"),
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
    let scene = reopened.structure.documents().next().unwrap();
    assert_eq!(reopened.document(scene).unwrap().prose(), split);
    let book = Book::from_project(&reopened, None, &BookOptions::default()).unwrap();
    let options = ManuscriptOptions::default();
    for doc in [
        docx::read(&export::docx(&book, &options).unwrap()).unwrap(),
        odt::read(&export::odt(&book, &options).unwrap()).unwrap(),
    ] {
        let paragraphs: Vec<_> =
            doc.blocks.iter().filter(|b| b.kind == SourceKind::Paragraph).map(|b| b.text.as_str()).collect();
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
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "home ");
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Mara *ran* *home* early.");
    keys(cx, "ctrl-z");
    assert_eq!(editor_text(&workspace, cx), "Mara *ran* early.");
    keys(cx, "ctrl-z");
    assert_eq!(editor_text(&workspace, cx), original);
}

#[gpui::test]
fn copy_keeps_break_markup_private(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let source = "One.\n\\\n*Two.*\n\nThree.\\\nC:\\Folder";
    cx.simulate_input(source);
    select(&workspace, 0..source.len(), cx);
    cx.dispatch_action(gpui_base::input::Copy);
    cx.run_until_parked();
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "One.\n\nTwo.\n\nThree.\nC:\\Folder");
    keys(cx, "backspace");
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), source);
}

#[gpui::test]
fn space_and_rich_paste_at_hidden_markers(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("A *word*.");
    select(&workspace, 3..7, cx);
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata("name".into(), "text/html:<em>name</em>".into()));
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
    keys(cx, "ctrl-z");
    assert_eq!(editor_text(&workspace, cx), "");
}

fn draft_keymap(cx: &mut TestAppContext, preset: Preset) {
    use crate::editor::draft::{AlignCenter, ToggleUnderline};
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Draft");
    Project::create(&root, "Draft").unwrap();
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    if preset != Preset::Standard {
        keys(cx, "i");
    }
    let html = r#"<p><span style="color:#244989;font-size:20pt">Dear Mara</span>.</p>"#;
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata("Dear Mara.".into(), format!("text/html:{html}")));
    cx.dispatch_action(Paste);
    cx.run_until_parked();
    let original = "[Dear Mara]{.run color=#244989 size=20}.";
    assert_eq!(editor_text(&workspace, cx), original);
    select(&workspace, 6..10, cx);
    cx.dispatch_action(ToggleUnderline);
    cx.run_until_parked();
    let styled = editor_text(&workspace, cx);
    assert!(styled.contains("[Mara]{.run color=#244989 size=20 underline=yes}"), "{styled}");
    select(&workspace, 2..2, cx);
    cx.dispatch_action(AlignCenter);
    cx.run_until_parked();
    assert!(editor_text(&workspace, cx).starts_with("[]{.para align=center}"));
    keys(cx, if preset == Preset::Standard { "ctrl-z" } else { "escape u" });
    assert_eq!(editor_text(&workspace, cx), styled);
    keys(cx, if preset == Preset::Standard { "ctrl-z" } else { "u" });
    assert_eq!(editor_text(&workspace, cx), original);
    keys(cx, "ctrl-s");
    let project = Project::open(&root).unwrap();
    assert_eq!(project.manifest.format, longhand_core::manifest::REVIEW_FORMAT);
    assert_eq!(project.documents().next().unwrap().1.prose(), original);
}

#[gpui::test]
fn draft_standard(cx: &mut TestAppContext) {
    draft_keymap(cx, Preset::Standard);
}

#[gpui::test]
fn draft_helix(cx: &mut TestAppContext) {
    draft_keymap(cx, Preset::Helix);
}

#[gpui::test]
fn draft_vim(cx: &mut TestAppContext) {
    draft_keymap(cx, Preset::Vim);
}

#[gpui::test]
fn format_dialog_changes_the_next_words_and_plain_paste_drops_spans(cx: &mut TestAppContext) {
    use crate::editor::draft::{FontSize, PastePlain};
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.dispatch_action(FontSize);
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_input("22");
    keys(cx, "enter");
    assert_eq!(editor_text(&workspace, cx), "");
    cx.simulate_input("Mara");
    assert_eq!(editor_text(&workspace, cx), "[Mara]{.run size=22}");
    keys(cx, "space");
    cx.simulate_input("Voss");
    assert_eq!(editor_text(&workspace, cx), "[Mara Voss]{.run size=22}");
    select(&workspace, 0..editor_text(&workspace, cx).len(), cx);
    cx.write_to_clipboard(crate::editor::copied("[Mara]{.run size=14}".into()));
    cx.dispatch_action(PastePlain);
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Mara");
}

#[gpui::test]
fn draft_create_and_edit_a_style_then_undo(cx: &mut TestAppContext) {
    use crate::editor::draft::{ChooseStyle, CreateStyle, ToggleUnderline};
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let click = |selector: &'static str, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let rect = cx.debug_bounds(selector).expect("format panel button");
        cx.simulate_click(rect.center(), gpui::Modifiers::none());
        cx.run_until_parked();
    };
    cx.simulate_input("Dear Mara");
    select(&workspace, 0..9, cx);
    cx.dispatch_action(ToggleUnderline);
    cx.run_until_parked();
    cx.dispatch_action(CreateStyle);
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_input("Letter");
    click("Save paragraph style", cx);
    let styled = "[]{.para style=letter}Dear Mara";
    assert_eq!(editor_text(&workspace, cx), styled);
    cx.dispatch_action(ChooseStyle);
    click("edit-style-letter", cx);
    keys(cx, "ctrl-a");
    cx.simulate_input("Dispatch");
    keys(cx, "enter");
    let style = || Project::open(&root).unwrap().manifest.styles.remove("letter").unwrap();
    assert_eq!(style().name, "Dispatch");
    assert!(style().properties.on("underline"));
    keys(cx, "ctrl-z");
    assert_eq!(style().name, "Letter");
    assert_eq!(editor_text(&workspace, cx), styled);
    keys(cx, "ctrl-z");
    assert_eq!(editor_text(&workspace, cx), "[Dear Mara]{.run underline=yes}");
}

#[gpui::test]
fn pending_font_mid_word_waits_until_typing(cx: &mut TestAppContext) {
    use longhand_core::draft::{Properties, edit::Change};
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("word");
    select(&workspace, 2..2, cx);
    let mut props = Properties::default();
    assert!(props.set("font", "Carlito"));
    let editor = workspace.read_with(cx, |w, _| w.document_editor().unwrap().clone());
    cx.update(|w, cx| {
        editor.update(cx, |e, cx| e.format_draft(&Change::Character(props.clone()), w, cx));
    });
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "word");
    assert_eq!(editor.read_with(cx, |e, cx| e.current_format(cx).value("font").to_owned()), "Carlito");
    select(&workspace, 4..4, cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.current_format(cx).value("font").to_owned()), "");
    assert_eq!(editor_text(&workspace, cx), "word");
    select(&workspace, 2..2, cx);
    cx.update(|w, cx| {
        editor.update(cx, |e, cx| e.format_draft(&Change::Character(props), w, cx));
    });
    cx.run_until_parked();
    cx.simulate_input("X");
    cx.simulate_input("Y");
    assert_eq!(editor_text(&workspace, cx), "wo[XY]{.run font=Carlito}rd");
}
