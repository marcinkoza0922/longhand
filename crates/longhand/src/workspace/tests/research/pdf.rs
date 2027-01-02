//! Reading, marking and recognizing text on PDF pages.
use super::*;
/// Two physical pages, one outline destination and one searchable passage.
pub(in crate::workspace::tests) fn reference_pdf() -> String {
    use std::fmt::Write as _;
    let text = "BT /F1 18 Tf 20 80 Td (Ferry crossing) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R >>",
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] /MediaBox [0 0 200 300] >>",
        "<< /Type /Page /Parent 2 0 R >>",
        "<< /Type /Page /Parent 2 0 R /Contents 5 0 R /Resources << /Font << /F1 6 0 R >> >> >>",
        &format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>",
        "<< /Title (Route) /Parent 7 0 R /Dest [4 0 R /Fit] >>",
    ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut table = String::from("xref\n0 9\n0000000000 65535 f \n");
    for (i, object) in objects.iter().enumerate() {
        writeln!(table, "{:010} 00000 n ", pdf.len()).unwrap();
        writeln!(pdf, "{} 0 obj\n{object}\nendobj", i + 1).unwrap();
    }
    format!(
        "{pdf}{table}trailer\n<< /Size 9 /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
        pdf.len()
    )
}

#[gpui::test]
fn pdf_reader_finds_pages_and_resumes_only_the_same_edition(cx: &mut TestAppContext) {
    if !crate::pdf_worker::supported() {
        return;
    }
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let path = "notes/Route.PDF";
    let other = "research/Route.pdf";
    for file in [path, other] {
        fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        fs::write(root.join(file), reference_pdf()).unwrap();
    }
    let open = |path: &str, cx: &mut gpui::VisualTestContext| {
        workspace.update_in(cx, |ws, window, cx| {
            ws.refresh_from_disk(window, cx);
            ws.open_research(path.into(), true, window, cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("pdf-reader").is_some());
        assert!(cx.debug_bounds("research-image").is_some());
    };
    let page = |cx: &mut gpui::VisualTestContext| {
        workspace.read_with(cx, |ws, cx| {
            ws.current_view_states(cx)[&format!("pdf-{path}")]["page"]
                .as_integer()
                .unwrap()
        })
    };
    open(path, cx);
    assert_eq!(page(cx), 1);
    let center = cx.debug_bounds("research-image").unwrap().center();
    cx.simulate_click(center, gpui::Modifiers::none());
    cx.simulate_keystrokes("pageup o");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(page(cx), 2);
    open(other, cx);
    open(path, cx);
    assert_eq!(page(cx), 2);
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    assert_eq!(page(cx), 1);
    cx.simulate_keystrokes("/");
    cx.simulate_input("FERRY");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(page(cx), 2);
    open(other, cx);
    fs::write(root.join(path), reference_pdf().replace("Ferry", "River")).unwrap();
    open(path, cx);
    assert_eq!(page(cx), 1);
}

#[gpui::test]
fn pdf_reader_annotations_follow_page_and_edition(cx: &mut TestAppContext) {
    use longhand_core::items::{ItemPath, records::Index};
    use longhand_core::research::visual::{Album, Kind};
    if !crate::pdf_worker::supported() {
        return;
    }
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let path = "notes/Chart.pdf";
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join(path), reference_pdf()).unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.project.enable_item_links().unwrap();
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), true, window, cx);
    });
    cx.run_until_parked();
    let count = |cx: &mut gpui::VisualTestContext| {
        workspace.read_with(cx, |ws, cx| {
            let super::super::super::Doc::Research(view) = &ws.pane.open.as_ref().unwrap().doc
            else {
                panic!()
            };
            view.read(cx).visible_marks()
        })
    };
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    cx.simulate_keystrokes("l enter right down enter ctrl-enter");
    cx.run_until_parked();
    assert_eq!(count(cx), 1);
    cx.simulate_keystrokes("p");
    let center = cx.debug_bounds("research-image").unwrap().center();
    cx.simulate_click(center, gpui::Modifiers::none());
    cx.simulate_input("Dock");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert_eq!(count(cx), 2);
    let index = Index::read(&root).unwrap();
    let id = index.find(&ItemPath::parse(path).unwrap()).unwrap();
    let album = Album::read(&index, id).unwrap();
    assert_eq!(album.details[0].kind, Kind::Highlight);
    assert_eq!(album.details[1].text, "Dock");
    assert!(album.details.iter().all(|d| d.page == Some(2)));
    assert_eq!(
        fs::read_to_string(root.join(path)).unwrap(),
        reference_pdf()
    );
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    assert_eq!(count(cx), 0);
    cx.simulate_keystrokes("n enter");
    cx.run_until_parked();
    assert_eq!(count(cx), 2);
    let other = "notes/Other.pdf";
    fs::write(root.join(other), reference_pdf()).unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.open_research(other.into(), true, window, cx);
    });
    cx.run_until_parked();
    fs::write(root.join(path), reference_pdf().replace("Ferry", "River")).unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), true, window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    assert_eq!(count(cx), 0);
}

#[gpui::test]
fn pdf_reader_ocr_reads_raster_when_tesseract_is_available(cx: &mut TestAppContext) {
    if !crate::pdf_worker::supported()
        || !std::process::Command::new("tesseract")
            .arg("--list-langs")
            .output()
            .is_ok_and(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .any(|l| l == "eng")
            })
    {
        return;
    }
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let path = "notes/Chart.pdf";
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join(path), reference_pdf()).unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), true, window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    cx.simulate_keystrokes("x");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let super::super::super::Doc::Research(view) = &ws.pane.open.as_ref().unwrap().doc else {
            panic!()
        };
        assert!(view.read(cx).ocr_text().contains("Ferry"));
    });
}

#[gpui::test]
fn related_highlight_overrides_resume_on_cold_open(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    use crate::workspace::notes::{Relate, RelatedItems};
    use longhand_core::related::Relations;
    if !crate::pdf_worker::supported() {
        return;
    }
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let path = "research/Chart.pdf";
    fs::write(root.join(path), reference_pdf()).unwrap();
    workspace.update_in(cx, |ws, w, cx| {
        ws.project.enable_item_links().unwrap();
        ws.refresh_from_disk(w, cx);
        ws.open_to_side(BinderRef::Research(path.into()), w, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    cx.simulate_keystrokes("l enter right down enter ctrl-enter");
    cx.run_until_parked();
    cx.dispatch_action(Relate);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let data = Relations::read(&root).unwrap();
    let row = &data.rows()[0];
    assert!(row.detail.is_some());
    assert!(cx.debug_bounds("arrival-highlight").is_none());
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    cx.dispatch_action(RelatedItems);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let super::super::super::Doc::Research(view) = &ws.pane.open.as_ref().unwrap().doc else {
            panic!("PDF should open beside the scene")
        };
        assert_eq!(view.read(cx).related_selection(), row.detail);
        assert_eq!(view.read(cx).visible_marks(), 1);
    });
    let caption = cx.debug_bounds("image-caption").unwrap();
    assert!(caption.contains(&cx.debug_bounds("arrival-highlight").unwrap().center()));
}
