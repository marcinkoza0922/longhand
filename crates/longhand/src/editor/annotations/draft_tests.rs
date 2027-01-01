//! Tests for TODO and provisional rounded-box highlights and unmarking in the
//! prose editor.

use std::ops::Range;

use gpui::{TestAppContext, px};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::RangeDecorationStyle;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind, DocumentAnnotations};

use crate::editor::{MarkSettings, ProseKind, ProseEditor};

const SAMPLE: &str = "Mara crossed the harbour before dusk.";

fn make_annotations(text: &str, items: Vec<(Kind, Range<usize>)>) -> DocumentAnnotations {
    let mut all = DocumentAnnotations::default();
    for (kind, range) in items {
        all.add(Annotation::new(kind, AUTHOR_HUMAN), Some(range), text);
    }
    all
}

#[gpui::test]
fn todo_and_provisional_marks_get_rounded_boxes_and_context_unmark(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let annotations = make_annotations(
        SAMPLE,
        vec![
            (Kind::Comment, 0..4),
            (Kind::Todo, 5..12),
            (Kind::Provisional, 17..24),
        ],
    );
    let (editor, cx) = cx.add_window_view(|window, cx| {
        ProseEditor::new_with(SAMPLE, ProseKind::Formatted, window, cx, |e, _, cx| {
            e.set_annotations(annotations, cx);
        })
    });
    cx.run_until_parked();

    editor.read_with(cx, |e, cx| {
        let theme = cx.theme();
        let ranges = e.frame_decorations(cx);
        // Each draft mark emits a rounded Fill and a rounded Frame; comments emit neither.
        assert_eq!(ranges.len(), 4, "TODO and provisional should each emit a fill and a frame");
        assert!(ranges.iter().all(|d| d.corner_radius() == px(4.) && d.padding() == px(2.)));

        let todo_fill = ranges
            .iter()
            .find(|d| d.range() == &(5..12) && d.style() == RangeDecorationStyle::Fill)
            .expect("TODO fill");
        let todo_frame = ranges
            .iter()
            .find(|d| d.range() == &(5..12) && d.style() == RangeDecorationStyle::Frame)
            .expect("TODO frame");
        assert_eq!(todo_fill.color(), Some(theme.warning.opacity(0.28)));
        assert_eq!(todo_frame.color(), Some(theme.warning.opacity(0.95)));

        let prov_fill = ranges
            .iter()
            .find(|d| d.range() == &(17..24) && d.style() == RangeDecorationStyle::Fill)
            .expect("provisional fill");
        let prov_frame = ranges
            .iter()
            .find(|d| d.range() == &(17..24) && d.style() == RangeDecorationStyle::Frame)
            .expect("provisional frame");
        assert_eq!(prov_fill.color(), Some(theme.cyan.opacity(0.24)));
        assert_eq!(prov_frame.color(), Some(theme.cyan.opacity(0.9)));

        // Draft marks no longer add a background or underline, so spelling and
        // grammar underlines show normally inside them.
        let decos = e.decorations(cx);
        let todo_text = decos.iter().find(|d| d.range == (5..12)).expect("TODO text style");
        assert!(todo_text.style.background_color.is_none());
        assert!(todo_text.style.underline.is_none());
        let prov_text = decos.iter().find(|d| d.range == (17..24)).expect("provisional text style");
        assert!(prov_text.style.background_color.is_none());
        assert!(prov_text.style.underline.is_none());
    });

    // Context menu offers clear actions when the cursor is inside a draft mark.
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(7..7, cx)));
    cx.run_until_parked();
    let notes = |editor: &gpui::Entity<ProseEditor>, cx: &mut gpui::VisualTestContext| {
        editor.read_with(cx, |e, cx| {
            e.context_menu_groups(cx)
                .get(1)
                .map(|g| g.iter().map(|(label, _)| label.to_string()).collect::<Vec<_>>())
                .unwrap_or_default()
        })
    };
    let todo_menu = notes(&editor, cx);
    assert!(todo_menu.iter().any(|l| l == "Clear TODO mark"));
    assert!(!todo_menu.iter().any(|l| l.contains("TODO text") || l.contains("provisional text")));

    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(19..19, cx)));
    cx.run_until_parked();
    let prov_menu = notes(&editor, cx);
    assert!(prov_menu.iter().any(|l| l == "Clear provisional mark"));
    assert!(!prov_menu.iter().any(|l| l.contains("TODO text") || l.contains("provisional text")));

    // Selecting across a marked passage hides Mark as TODO / Mark as provisional too.
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(17..24, cx)));
    cx.run_until_parked();
    let selected_prov_menu = notes(&editor, cx);
    assert!(!selected_prov_menu.iter().any(|l| l == "Mark as TODO…" || l == "Mark as provisional…"));

    // Outside any draft mark, the context menu offers adding marked text.
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(0..0, cx)));
    cx.run_until_parked();
    let unmarked_menu = notes(&editor, cx);
    assert!(unmarked_menu.iter().any(|l| l == "Add TODO text…"));
    assert!(unmarked_menu.iter().any(|l| l == "Add provisional text…"));

    // Clean page still shows TODO and provisional rounded boxes.
    editor.update(cx, |e, cx| e.set_mark_settings(MarkSettings::quiet(), cx));
    editor.read_with(cx, |e, cx| {
        assert_eq!(e.frame_decorations(cx).len(), 4);
    });

    // Hiding draft marks removes them.
    editor.update(cx, |e, cx| {
        e.set_mark_settings(MarkSettings { hide_draft_marks: true, ..Default::default() }, cx);
    });
    editor.read_with(cx, |e, cx| {
        assert!(e.frame_decorations(cx).is_empty());
    });
}

#[gpui::test]
fn todo_and_provisional_are_mutually_exclusive(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| {
        ProseEditor::new_with(SAMPLE, ProseKind::Formatted, window, cx, |e, _, cx| {
            e.set_annotations(DocumentAnnotations::default(), cx);
        })
    });
    cx.run_until_parked();

    let draft_kinds = |e: &ProseEditor| {
        e.annotations()
            .iter()
            .filter(|(a, _)| a.is_draft_mark())
            .map(|(a, r)| (a.kind.clone(), r.cloned()))
            .collect::<Vec<_>>()
    };

    // Mark "crossed" as TODO, then mark overlapping "crossed the" as provisional.
    editor.update(cx, |e, cx| {
        e.add_annotation(Annotation::new(Kind::Todo, AUTHOR_HUMAN), Some(5..12), cx);
        e.add_annotation(Annotation::new(Kind::Provisional, AUTHOR_HUMAN), Some(5..16), cx);
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(draft_kinds(e), vec![(Kind::Provisional, Some(5..16))]);
    });

    // Marking a subset back as TODO replaces the overlapping provisional mark.
    editor.update(cx, |e, cx| {
        e.add_annotation(Annotation::new(Kind::Todo, AUTHOR_HUMAN), Some(8..12), cx);
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(draft_kinds(e), vec![(Kind::Todo, Some(8..12))]);
    });

    // Non-overlapping provisional mark coexists with TODO.
    editor.update(cx, |e, cx| {
        e.add_annotation(Annotation::new(Kind::Provisional, AUTHOR_HUMAN), Some(17..24), cx);
    });
    editor.read_with(cx, |e, _| {
        assert_eq!(draft_kinds(e).len(), 2);
    });

    // Placing an orphaned provisional mark onto the TODO removes the TODO.
    let mut orphan_id = String::new();
    editor.update(cx, |e, cx| {
        let mut orphan = Annotation::new(Kind::Provisional, AUTHOR_HUMAN);
        orphan.anchor = Some(longhand_core::annotation::Anchor { quote: "missing".into(), ..Default::default() });
        orphan_id = e.add_annotation(orphan, None, cx).expect("enabled");
        e.place_annotation(&orphan_id, 8..12, cx);
    });
    editor.read_with(cx, |e, _| {
        let kinds = draft_kinds(e);
        assert!(kinds.iter().all(|(k, _)| *k == Kind::Provisional));
        assert_eq!(kinds.len(), 2);
    });
}

#[gpui::test]
fn undo_and_redo_draft_marks(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| {
        ProseEditor::new_with(SAMPLE, ProseKind::Formatted, window, cx, |e, _, cx| {
            e.set_annotations(DocumentAnnotations::default(), cx);
        })
    });
    cx.run_until_parked();

    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(7..7, cx)));
    cx.update(|window, cx| editor.update(cx, |e, cx| e.focus(window, cx)));
    cx.run_until_parked();

    let draft_kinds = |e: &ProseEditor| {
        e.annotations()
            .iter()
            .filter(|(a, _)| a.is_draft_mark())
            .map(|(a, r)| (a.kind.clone(), r.cloned()))
            .collect::<Vec<_>>()
    };

    // Add TODO mark, undo removes it, redo restores it.
    let mut todo_id = String::new();
    editor.update(cx, |e, cx| {
        todo_id = e.add_annotation(Annotation::new(Kind::Todo, AUTHOR_HUMAN), Some(5..12), cx).expect("enabled");
    });
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(draft_kinds(e), vec![(Kind::Todo, Some(5..12))]));

    cx.dispatch_action(gpui_kit::component::input::Undo);
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert!(draft_kinds(e).is_empty(), "ctrl-z undoes TODO mark"));

    cx.dispatch_action(gpui_kit::component::input::Redo);
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(draft_kinds(e), vec![(Kind::Todo, Some(5..12))]));

    // Switch TODO -> Provisional, undo restores TODO.
    editor.update(cx, |e, cx| e.switch_draft_mark(&todo_id, Kind::Provisional, cx));
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(draft_kinds(e), vec![(Kind::Provisional, Some(5..12))]));

    cx.dispatch_action(gpui_kit::component::input::Undo);
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(draft_kinds(e), vec![(Kind::Todo, Some(5..12))]));

    // Remove TODO mark, undo restores it.
    editor.update(cx, |e, cx| e.remove_annotation(&todo_id, cx));
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert!(draft_kinds(e).is_empty()));

    cx.dispatch_action(gpui_kit::component::input::Undo);
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(draft_kinds(e), vec![(Kind::Todo, Some(5..12))]));

    // Overwrite overlapping TODO with Provisional, undo restores the TODO.
    editor.update(cx, |e, cx| {
        e.add_annotation(Annotation::new(Kind::Provisional, AUTHOR_HUMAN), Some(5..16), cx);
    });
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(draft_kinds(e), vec![(Kind::Provisional, Some(5..16))]));

    cx.dispatch_action(gpui_kit::component::input::Undo);
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(draft_kinds(e), vec![(Kind::Todo, Some(5..12))]));
}
