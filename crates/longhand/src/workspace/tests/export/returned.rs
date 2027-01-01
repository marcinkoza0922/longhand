//! Compare through the palette and file chooser. Review survives reopening
//! and only Apply changes the prose. Undo must reopen that suggestion.

use std::io::{Cursor, Write as _};

use longhand_core::annotation::Status;
use longhand_core::{Project, Slug};

use super::super::open_with_root;
use super::*;
use crate::ui_state::UiStateStore;

const ORIGINAL: &str = "She *walked* home.[^a]\n\nThe rain stopped.\n\n[^a]: Late.";
const RETURN: &str = "<w:p><w:r><w:t>She ran home.</w:t></w:r></w:p>
    <w:p><w:r><w:t>The rain </w:t></w:r><w:ins w:author='Jo'><w:r><w:t>finally </w:t></w:r></w:ins>
    <w:r><w:t>stopped.</w:t></w:r></w:p>";

fn word(path: &Path, body: &str, comments: &str) {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, part) in [
        ("word/document.xml", format!("<w:document xmlns:w='urn:test'><w:body>{body}</w:body></w:document>")),
        ("word/comments.xml", format!("<w:comments xmlns:w='urn:test'>{comments}</w:comments>")),
    ] {
        zip.start_file(path, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(part.as_bytes()).unwrap();
    }
    fs::write(path, zip.finish().unwrap().into_inner()).unwrap();
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn record(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    cx.simulate_input(ORIGINAL);
    let dialog = open_dialog(ws, cx);
    dialog.update(cx, |d, cx| {
        d.record = true;
        d.set_format(Format::Docx, cx);
    });
    cx.run_until_parked();
    export_as("sent.docx", cx);
}

fn compare(path: &Path, cx: &mut VisualTestContext) {
    run(cx, "ctrl-shift-p");
    cx.simulate_input("compare returned draft");
    run(cx, "enter");
    run(cx, "enter");
    assert!(cx.did_prompt_for_paths());
    let file = path.to_owned();
    cx.simulate_path_prompt_response(move |_| Some(vec![file]));
    cx.run_until_parked();
    assert!(cx.debug_bounds("return-preview").is_some());
}

fn count(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> usize {
    ws.update(cx,|ws,cx|{ws.refresh_feedback(cx);ws.story_doc.feedback.open_count()})
}

fn text(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    ws.read_with(cx, |ws, cx| ws.annotated_editor(cx).map_or_else(||ws.project.document(ws.project.structure.documents().next().unwrap()).unwrap().prose().to_owned(),|e|e.read(cx).text(cx)))
}

#[gpui::test]
fn compare_cancel_review_reopen_reject_apply_undo_and_repeat(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Port").unwrap().root().to_owned();
    let returned = dir.path().join("From Jo.docx");
    word(&returned, RETURN, "");
    let bytes = fs::read(&returned).unwrap();
    let id = Slug::new("untitled-scene").unwrap();
    super::super::init(cx);
    {
        let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
        record(&ws, cx);
        compare(&returned, cx);
        run(cx, "space escape");
        assert!(Project::open(&root).unwrap().annotations(&id).is_empty());
        compare(&returned, cx);
        run(cx, "space right space ctrl-enter");
        assert_eq!(count(&ws, cx), 2);
        assert_eq!(text(&ws, cx), ORIGINAL);
        ws.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    run(cx, "ctrl-shift-r");
    assert_eq!(count(&ws, cx), 2);
    run(cx, "ctrl-alt-x");
    assert_eq!(count(&ws, cx), 1);
    assert_eq!(text(&ws, cx), ORIGINAL);
    run(cx, "ctrl-alt-a ctrl-s");
    assert_eq!(text(&ws, cx), ORIGINAL.replace("rain stopped", "rain finally stopped"));
    assert_eq!(count(&ws, cx), 0);
    run(cx, "ctrl-z ctrl-s");
    assert_eq!(text(&ws, cx), ORIGINAL);
    assert_eq!(count(&ws, cx), 1);
    run(cx, "ctrl-shift-r ctrl-alt-x ctrl-s");
    assert_eq!(count(&ws, cx), 0);
    assert_eq!(text(&ws, cx), ORIGINAL);
    compare(&returned, cx);
    assert!(cx.debug_bounds("return-select").is_none());
    run(cx, "escape");
    let notes = Project::open(&root).unwrap().annotations(&id);
    assert_eq!(notes.iter().map(|(a, _)| a.status).collect::<Vec<_>>(), [Status::Rejected, Status::Rejected]);
    assert!(notes.iter().any(|(a, _)| a.author == "reader:Jo"));
    assert_eq!(fs::read(&returned).unwrap(), bytes);
}

#[gpui::test]
fn place_a_detached_reader_comment_and_reply(cx: &mut TestAppContext) {
    let (dir, root, ws, cx) = setup_with_root(cx);
    record(&ws, cx);
    let path = dir.path().join("returned.docx");
    word(
        &path,
        "<w:p><w:r><w:t>She walked home.</w:t></w:r></w:p>",
        "<w:comment w:id='1' w:author='Jo'><w:p><w:r><w:t>Which day?</w:t></w:r></w:p></w:comment>",
    );
    compare(&path, cx);
    run(cx, "p");
    cx.simulate_input("rain");
    run(cx, "enter");
    run(cx, "ctrl-enter");
    assert_eq!(count(&ws, cx), 1);
    run(cx, "ctrl-shift-r enter ctrl-alt-r");
    cx.simulate_input("Tuesday");
    run(cx, "ctrl-enter ctrl-s");
    let notes = Project::open(&root).unwrap().annotations(&Slug::new("untitled-scene").unwrap());
    let comment = notes.iter().next().unwrap().0;
    assert_eq!(comment.author, "reader:Jo");
    assert!(comment.anchor.as_ref().unwrap().quote.contains("rain"));
    assert_eq!(notes.replies(&comment.id).next().unwrap().body, "Tuesday");
    assert_eq!(text(&ws, cx), ORIGINAL);
}

#[gpui::test]
fn comparison_requires_a_recorded_word_export_with_history(cx: &mut TestAppContext) {
    use crate::workspace::returned::{prerequisite, RECORD_DOCX};
    use longhand_core::vcs::snapshot;

    let (_dir, root, ws, cx) = setup_with_root(cx);
    assert_eq!(prerequisite(&snapshot::list(&root).unwrap()), Some(RECORD_DOCX));
    run(cx, "ctrl-shift-p");
    cx.simulate_input("compare returned draft");
    cx.run_until_parked();
    assert!(crate::picker::testing::rows(cx).contains(&"(Compare returned draft…)".into()));
    run(cx, "enter");
    assert!(!cx.did_prompt_for_paths());
    record(&ws, cx);
    let mut saved = snapshot::list(&root).unwrap();
    assert_eq!(prerequisite(&saved), None);
    saved[0].1 = false;
    assert_eq!(prerequisite(&saved), Some("History unavailable"));
    saved[0].1 = true;
    saved[0].0.submission.as_mut().unwrap().format = "pdf".into();
    assert_eq!(prerequisite(&saved), Some(RECORD_DOCX));
    cx.dispatch_action(crate::workspace::ShowSnapshots);
    cx.run_until_parked();
    let selector = Box::leak(format!("return-{}", saved[0].0.id).into_boxed_str());
    let point = cx.debug_bounds(selector).unwrap().center();
    cx.simulate_click(point, gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths());
    let returned = root.parent().unwrap().join("From Jo.docx");
    word(
        &returned,
        &format!("{RETURN}<w:p><w:r><w:commentReference w:id='1'/></w:r></w:p>"),
        "<w:comment w:id='1' w:author='Jo'><w:p><w:r><w:t>Which day?</w:t></w:r></w:p></w:comment>",
    );
    let copy = returned.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![copy]));
    cx.run_until_parked();
    assert!(cx.debug_bounds("return-preview").is_some());
    run(cx, "escape");

    // Import Document on the very same file should show new prose and warnings.
    cx.dispatch_action(crate::import::ImportManuscript);
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(move |_| Some(vec![returned]));
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        let view = ws.import_view().unwrap();
        let plan = view.read(cx).plan();
        assert!(plan.flat);
        assert_eq!(plan.scene_count(), 1);
        assert!(plan.warnings.iter().any(|w| w.contains("Comments")));
    });
    run(cx, "escape");
    assert_eq!(count(&ws, cx), 0);
    assert_eq!(text(&ws, cx), ORIGINAL);
}
