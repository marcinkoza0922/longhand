//! The actual export dialog, including its asynchronous preview and
//! the recheck after the native file chooser.
use gpui::Modifiers;
use longhand_core::Project;
use longhand_core::project::edition::{Edition, Matter, Restart};
use std::time::Duration;

use super::*;

fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(250));
    cx.run_until_parked();
}

#[gpui::test]
fn submission_records_the_bundled_pdf_family(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Out into the harbour.");
    let dialog = open_dialog(&ws, cx);
    dialog.update_in(cx, |d, window, cx| {
        d.select_preset(1, window, cx);
        d.set_format(Format::Pdf, cx);
        d.record = true;
    });
    settle(cx);
    let proof = dialog.update(cx, |d, cx| d.confirmed(cx).unwrap());
    assert!(proof.request.standard());
    let file = root.join("exports/Submission.pdf");
    let summary = proof.save(&file).unwrap().unwrap();
    assert_eq!(summary.font.as_deref(), Some("Tinos"));
    assert_eq!(fs::read(file).unwrap(), proof.pdf.unwrap().bytes);
}

#[gpui::test]
fn a_new_edition_can_be_saved_reopened_and_exported_without_changing_a_submission(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Out into the harbour.");
    let dialog = open_dialog(&ws, cx);
    let source = fs::read(root.join(super::super::SCENE)).unwrap();
    let standard = dialog.update_in(cx, |d, w, cx| {
        d.select_preset(1, w, cx);
        d.limit.update(cx, |s, cx| s.set_value("50", w, cx));
        let standard = d.request(cx);
        d.select_preset(0, w, cx);
        d.set_format(Format::Pdf, cx);
        standard
    });
    cx.run_until_parked();
    let new = cx.debug_bounds("new-edition").unwrap();
    cx.simulate_click(new.center(), Modifiers::none());
    settle(cx);
    let edition = dialog.read_with(cx, |d, cx| *d.request(cx).edition.unwrap().unwrap());
    assert_eq!(edition, Edition::default());
    let save = cx.debug_bounds("save-edition").unwrap();
    cx.simulate_click(save.center(), Modifiers::none());
    cx.run_until_parked();
    let original = Project::open(&root).unwrap().editions(None).unwrap();
    assert_eq!(original.values().next(), Some(&edition));
    let large = Edition {
        name: "Large print".into(),
        points: 17.,
        restart: Restart::Chapter,
        front: vec![Matter::Title, Matter::Contents, Matter::Blank],
        ..edition.clone()
    };
    dialog.update_in(cx, |d, w, cx| {
        d.edit_edition(None, large.clone(), w, cx);
        cx.emit(crate::export::ExportEvent::SaveEdition);
    });
    settle(cx);
    let saved = Project::open(&root).unwrap().editions(None).unwrap();
    assert_eq!(saved.len(), 2);
    let (key, _) = saved.iter().find(|(_, e)| **e == large).unwrap();
    dialog.update_in(cx, |d, w, cx| {
        d.select_preset(1, w, cx);
        assert_eq!(d.request(cx), standard);
        assert!(d.request(cx).standard());
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let dialog = open_dialog(&ws, cx);
    dialog.update_in(cx, |d, w, cx| {
        d.set_format(Format::Pdf, cx);
        d.edit_edition(Some(key.clone()), large, w, cx);
    });
    settle(cx);
    let proof = dialog.update(cx, |d, cx| d.confirmed(cx).unwrap());
    let pdf = proof.pdf.unwrap();
    assert_eq!(pdf.chapters, [4]);
    assert_eq!(pdf.pages[4].folio, Some(1));
    let dir = export_as("Large", cx);
    assert_eq!(fs::read(dir.join("Large.pdf")).unwrap(), pdf.bytes);
    assert_eq!(fs::read(root.join(super::super::SCENE)).unwrap(), source);
}

#[gpui::test]
fn stale_pages_are_labelled_and_cannot_be_saved_after_invalid_or_superseded_changes(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Words.");
    let dialog = open_dialog(&ws, cx);
    dialog.update(cx, |d, cx| d.set_format(Format::Pdf, cx));
    cx.run_until_parked();
    assert!(dialog.update(cx, |d, cx| d.confirmed(cx).unwrap().pdf.is_some()));
    for width in [0., 5., 6.] {
        dialog.update_in(cx, |d, w, cx| {
            d.edit_edition(None, Edition { width, ..Default::default() }, w, cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("pdf-status").is_some());
        assert!(dialog.update(cx, |d, cx| d.confirmed(cx).is_none()));
        assert!(!cx.did_prompt_for_new_path());
    }
    settle(cx);
    let pdf = dialog.update(cx, |d, cx| d.confirmed(cx).unwrap().pdf.unwrap());
    assert!((pdf.pages[0].width_pt - 432.).abs() < 0.01);
    assert!(cx.debug_bounds("pdf-status").is_none());
}

#[gpui::test]
fn changing_the_edition_during_the_chooser_leaves_the_destination_alone(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("The sea.");
    let e = Edition::default();
    let key = ws.update(cx, |ws, _| ws.project.save_edition(None, None, &e).unwrap());
    let dialog = open_dialog(&ws, cx);
    dialog.update_in(cx, |d, w, cx| {
        d.set_format(Format::Pdf, cx);
        d.edit_edition(Some(key.clone()), e.clone(), w, cx);
    });
    settle(cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path());
    let file = root.join("exports/Old.pdf");
    fs::write(&file, "previous").unwrap();
    let other = Edition { points: 14., ..e.clone() };
    Project::open(&root).unwrap().save_edition(None, Some((&key, &e)), &other).unwrap();
    cx.simulate_new_path_selection(|_| Some(file.clone()));
    settle(cx);
    assert_eq!(fs::read_to_string(&file).unwrap(), "previous");
    dialog.read_with(cx, |d, cx| {
        assert!(d.message.as_ref().unwrap().contains("changed"));
        assert_eq!(*d.request(cx).edition.unwrap().unwrap(), other);
    });
}
