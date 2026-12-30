//! Findings in the editor: their marks, following edits, the card, and the
//! finding a command is about. The workspace's tests cover saving them.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::Slug;
use longhand_core::issue::{IssueKind, ScenePassage};

use super::{CardPassage, FindingCard, FindingRequest};
use crate::config::Config;
use crate::editor::links::Target;
use crate::editor::marks::MarkKind;
use crate::editor::{SceneEditor, SceneEditorEvent, ProseKind};

const TEXT: &str = "Mara left the harbour. The tide was out.";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn passage(finding: &str, passage: usize, range: Range<usize>) -> ScenePassage {
    ScenePassage { finding: slug(finding), passage, found: TEXT[range.clone()].to_owned(), range: Some(range) }
}

fn card(kind: IssueKind, passages: &[(&str, &str)]) -> FindingCard {
    let passages =
        passages.iter().map(|(s, n)| CardPassage { scene: (*s).to_owned(), note: (*n).to_owned() }).collect();
    FindingCard { kind, summary: "The tide is wrong.".into(), passages }
}

/// An editor with a contradiction on "harbour" (and a passage in another
/// scene), a loose end on "The tide was out", and a closed finding on
/// "Mara", which has no card.
fn editor(cx: &mut TestAppContext) -> (Entity<SceneEditor>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Config::default(), None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| SceneEditor::new(TEXT, ProseKind::PlainText, window, cx));
    let passages = vec![passage("closed", 0, 0..4), passage("tide", 0, 14..21), passage("loose", 0, 23..39)];
    let cards = BTreeMap::from([
        (slug("tide"), card(IssueKind::Contradiction, &[("Dock", "Low water here"), ("Arrival", "")])),
        (slug("loose"), card(IssueKind::LooseEnd, &[("Dock", "")])),
    ]);
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.set_findings(passages, Rc::new(cards), cx);
    });
    cx.run_until_parked();
    (editor, cx)
}

/// The findings marked in the gutter and on the ruler.
fn marked(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> Vec<(Range<usize>, IssueKind)> {
    editor.read_with(cx, |e, _| {
        (e.marks().iter())
            .filter_map(|m| match m.kind {
                MarkKind::Finding(kind, _) => Some((m.range.clone(), kind)),
                _ => None,
            })
            .collect()
    })
}

fn underlined(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext, range: Range<usize>) -> bool {
    editor.read_with(cx, |e, cx| {
        e.decorations(cx).iter().any(|d| d.range == range && d.style.underline.is_some())
    })
}

fn set_cursor(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext, at: usize) {
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn open_findings_are_marked_and_closed_ones_are_not(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx);
    assert_eq!(marked(&editor, cx), [(14..21, IssueKind::Contradiction), (23..39, IssueKind::LooseEnd)]);
    assert!(underlined(&editor, cx, 14..21) && underlined(&editor, cx, 23..39));
    assert!(!underlined(&editor, cx, 0..4), "a closed one isn't");
}

#[gpui::test]
fn passages_follow_edits(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx);
    set_cursor(&editor, cx, 0);
    cx.simulate_input("Then ");
    cx.run_until_parked();
    assert_eq!(marked(&editor, cx), [(19..26, IssueKind::Contradiction), (28..44, IssueKind::LooseEnd)]);
    assert!(underlined(&editor, cx, 19..26));
    let closed = editor.read_with(cx, |e, _| e.finding_passages()[0].clone());
    assert_eq!(closed.range, Some(5..9), "closed findings' passages move too: they are saved");

    // Deleting a passage's whole text leaves it without a place.
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(18..27, cx)));
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(marked(&editor, cx).len(), 1);
    assert_eq!(editor.read_with(cx, |e, _| e.finding_passages()[1].range.clone()), None);
}

#[gpui::test]
fn undo_recovers_a_deleted_issue_passage(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx);
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(13..22, cx)));
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(marked(&editor, cx).len(), 1);
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(marked(&editor, cx).first(), Some(&(14..21, IssueKind::Contradiction)));
    assert!(underlined(&editor, cx, 14..21));
}

#[gpui::test]
fn hidden_findings_are_still_followed(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx);
    editor.update(cx, |e, cx| e.set_mark_settings(crate::editor::MarkSettings { hide_findings: true, ..Default::default() }, cx));
    assert!(marked(&editor, cx).is_empty() && !underlined(&editor, cx, 14..21));
    assert_eq!(editor.read_with(cx, |e, _| e.finding_target_at(15)), None, "no card");
    set_cursor(&editor, cx, 0);
    cx.simulate_input("Oh. ");
    editor.update(cx, |e, cx| e.set_mark_settings(Default::default(), cx));
    assert_eq!(marked(&editor, cx).first(), Some(&(18..25, IssueKind::Contradiction)));
}

#[gpui::test]
fn the_card_acts_on_its_finding(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx);
    let asked: Rc<RefCell<Vec<FindingRequest>>> = Rc::default();
    let sink = asked.clone();
    cx.update(|_, cx| {
        cx.subscribe(&editor, move |_, event: &SceneEditorEvent, _| {
            if let SceneEditorEvent::Finding(request) = event {
                sink.borrow_mut().push(request.clone());
            }
        })
        .detach();
    });
    let show = |cx: &mut VisualTestContext| {
        assert!(editor.update_in(cx, |e, window, cx| e.reveal_passage(&slug("tide"), 0, window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    show(cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.selection(cx)), 14..21, "the passage is selected");
    assert!(matches!(editor.read_with(cx, |e, _| e.shown_card().cloned()), Some(Target::Issue { passage: 0, .. })));
    for (selector, request) in [
        ("finding-passage-1", FindingRequest::OpenPassage(slug("tide"), 1)),
        ("finding-dismiss", FindingRequest::Dismiss(slug("tide"))),
        ("finding-resolve", FindingRequest::Resolve(slug("tide"))),
    ] {
        show(cx);
        let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn"));
        cx.simulate_click(bounds.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        assert_eq!(asked.borrow().last(), Some(&request));
    }
}

#[gpui::test]
fn commands_mean_the_passage_under_the_cursor(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx);
    let target = |cx: &mut VisualTestContext| editor.read_with(cx, |e, cx| e.finding_for_command(cx));
    set_cursor(&editor, cx, 16);
    assert_eq!(target(cx), Some((slug("tide"), 0)));
    set_cursor(&editor, cx, 2);
    assert_eq!(target(cx), None, "a closed finding isn't marked, so it isn't what a command means");
    assert!(!editor.update_in(cx, |e, window, cx| e.reveal_passage(&slug("gone"), 0, window, cx)));
}
