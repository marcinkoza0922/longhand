//! Diagnostics in the editor, with a stand-in for Harper: every "teh" is a
//! spelling mistake, every "could of" a grammar mistake with one fix, and
//! every "hmm" a style note without fixes.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};
use longhand_core::language::{Diagnostic, DiagnosticKind, Fix};

use super::super::marks::{Mark, MarkKind};
use super::super::{SceneEditor, SceneEditorEvent, ProseKind};
use super::{CHECK_DELAY, Lint};
use crate::config::{Config, KeymapConfig, Preset};
use crate::editor::links::Target;

struct Fake {
    calls: Arc<AtomicUsize>,
}

impl Lint for Fake {
    fn check(&self, text: &str) -> Vec<Diagnostic> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let rules: [(&str, DiagnosticKind, &[&str]); 3] = [
            ("teh", DiagnosticKind::Spelling, &["the", "ten"]),
            ("could of", DiagnosticKind::Grammar, &["could have"]),
            ("hmm", DiagnosticKind::Style, &[]),
        ];
        let mut found: Vec<_> = rules
            .iter()
            .flat_map(|(word, kind, fixes)| {
                text.match_indices(word).map(move |(at, _)| {
                    let range = at..at + word.len();
                    let fixes = (fixes.iter())
                        .map(|f| Fix { range: range.clone(), text: (*f).into(), label: format!("Replace with “{f}”") })
                        .collect();
                    Diagnostic { range, kind: *kind, rule: "Fake".into(), message: format!("“{word}”?"), fixes }
                })
            })
            .collect();
        found.sort_by_key(|d| d.range.start);
        found
    }
}

struct Setup<'a> {
    editor: Entity<SceneEditor>,
    cx: &'a mut VisualTestContext,
    calls: Arc<AtomicUsize>,
}

/// An editor on `text` in a window with GPUI Kit's root view (which the
/// fix picker's dialog needs), checked by [`Fake`].
fn setup<'a>(cx: &'a mut TestAppContext, preset: Preset, text: &str) -> Setup<'a> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
        cx.set_reduce_motion(true);
    });
    let slot = Rc::new(RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let (slot, text) = (slot.clone(), text.to_owned());
        move |window, cx| {
            let editor = cx.new(|cx| SceneEditor::new(&text, ProseKind::PlainText, window, cx));
            *slot.borrow_mut() = Some(editor.clone());
            gpui_kit::base::Root::new(editor, window, cx)
        }
    });
    let editor = slot.borrow_mut().take().unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.set_lint(Some(Arc::new(Fake { calls: calls.clone() })), cx);
    });
    cx.run_until_parked();
    Setup { editor, cx, calls }
}

impl Setup<'_> {
    fn ranges(&mut self) -> Vec<Range<usize>> {
        self.editor.read_with(self.cx, |e, _| e.diagnostics().iter().map(|d| d.range.clone()).collect())
    }

    fn text(&mut self) -> String {
        self.editor.read_with(self.cx, |e, cx| e.text(cx))
    }

    fn cursor(&mut self) -> usize {
        self.editor.read_with(self.cx, |e, cx| e.state.read(cx).selected_range().start)
    }

    fn set_cursor(&mut self, at: usize) {
        self.editor.update(self.cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn wait(&mut self, by: std::time::Duration) {
        self.cx.executor().advance_clock(by);
        self.cx.run_until_parked();
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn card(&mut self) -> Option<Target> {
        self.editor.read_with(self.cx, |e, _| e.shown_card().cloned())
    }

    /// Wavy underlines, as (range, wavy).
    fn squiggles(&mut self) -> Vec<Range<usize>> {
        self.editor.read_with(self.cx, |e, cx| {
            (e.decorations(cx).iter())
                .filter(|d| d.style.underline.is_some_and(|u| u.wavy))
                .map(|d| d.range.clone())
                .collect()
        })
    }

    fn events(&mut self) -> Rc<RefCell<Vec<String>>> {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        self.cx.update(|_, cx| {
            cx.subscribe(&self.editor, move |_, event: &SceneEditorEvent, _| match event {
                SceneEditorEvent::AddToDictionary(word) => sink.borrow_mut().push(format!("add {word}")),
                SceneEditorEvent::IgnoreDiagnostic { rule, text } => {
                    sink.borrow_mut().push(format!("ignore {rule}:{text}"))
                }
                SceneEditorEvent::AnnotationsChanged => sink.borrow_mut().push("annotations".into()),
                _ => {}
            })
            .detach()
        });
        seen
    }
}

#[gpui::test]
fn diagnostics_appear_when_the_checker_is_set(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "The cat sat on teh mat. It could of rained. https://a.test");
    s.editor.update(s.cx, |e, cx| e.enable_web(None, cx));
    s.cx.run_until_parked();
    assert_eq!(s.calls(), 1);
    assert_eq!(s.ranges(), vec![15..18, 27..35]);
    assert_eq!(s.squiggles(), vec![15..18]);
    assert!(s.editor.read_with(s.cx,|e,cx|e.decorations(cx).iter().any(|d|d.range== (27..35) && d.style.underline.is_some_and(|u|!u.wavy))));
    let marks = s.editor.read_with(s.cx, |e, _| e.marks());
    assert_eq!(
        marks,
        vec![Mark { range: 15..18, kind: MarkKind::Spelling }, Mark { range: 27..35, kind: MarkKind::Grammar }]
    );

    s.editor.update(s.cx, |e, cx| e.set_lint(None, cx));
    s.cx.run_until_parked();
    assert!(s.ranges().is_empty(), "checking off");
    assert!(s.squiggles().is_empty());
    assert!(s.editor.read_with(s.cx, |e, _| e.marks()).is_empty());
}

#[gpui::test]
fn checks_again_once_typing_pauses(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "A cat.");
    assert_eq!(s.calls(), 1);
    s.set_cursor(6);
    s.cx.simulate_input(" teh");
    s.wait(CHECK_DELAY / 2);
    s.cx.simulate_input(" dog");
    s.wait(CHECK_DELAY / 2);
    assert_eq!(s.calls(), 1, "still typing");
    assert!(s.ranges().is_empty());
    s.wait(CHECK_DELAY);
    assert_eq!(s.calls(), 2, "one check after the pause");
    assert_eq!(s.ranges(), vec![7..10]);
}

#[gpui::test]
fn diagnostics_follow_edits(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "teh cat and teh dog.");
    assert_eq!(s.ranges(), vec![0..3, 12..15]);

    // An edit between them moves the second, fix included.
    s.set_cursor(4);
    s.cx.simulate_input("big ");
    s.cx.run_until_parked();
    assert_eq!(s.ranges(), vec![0..3, 16..19]);
    assert_eq!(s.squiggles(), vec![0..3, 16..19]);
    let fix = s.editor.read_with(s.cx, |e, _| e.diagnostics()[1].fixes[0].range.clone());
    assert_eq!(fix, 16..19);

    // An edit touching one drops it until the next check.
    s.set_cursor(3);
    s.cx.simulate_input("s");
    s.cx.run_until_parked();
    assert_eq!(s.ranges(), vec![17..20]);
    let marks = s.editor.read_with(s.cx, |e, _| e.marks());
    assert_eq!(marks, vec![Mark { range: 17..20, kind: MarkKind::Spelling }]);

    s.wait(CHECK_DELAY * 2);
    assert_eq!(s.text(), "tehs big cat and teh dog.");
    assert_eq!(s.ranges(), vec![0..3, 17..20], "checked again");
}

#[gpui::test]
fn out_of_date_results_are_dropped(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "A cat.");
    let finish = |back: u64, text: &str, found: Vec<Diagnostic>, s: &mut Setup| {
        s.editor.update(s.cx, |e, cx| {
            let generation = e.diagnostics.generation - back;
            e.check_finished(generation, text, found, cx);
        });
    };
    let teh = |at: usize| Fake { calls: Arc::default() }.check(&format!("{}teh", " ".repeat(at)));
    s.set_cursor(0);
    s.cx.simulate_input("x");
    assert_eq!(s.text(), "xA cat.");
    finish(1, "xA cat.", teh(0), &mut s);
    assert!(s.ranges().is_empty(), "started before the last edit");
    finish(0, "A cat.", teh(0), &mut s);
    assert!(s.ranges().is_empty(), "computed for other text");
    finish(0, "xA cat.", teh(5), &mut s);
    assert!(s.ranges().is_empty(), "past the end: a confused checker");
    finish(0, "xA cat.", teh(0), &mut s);
    assert_eq!(s.ranges(), vec![0..3], "up to date");
}

#[gpui::test]
fn the_card_s_fix_is_one_undo_step(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "Fix teh cat.");
    s.keys("f8");
    assert_eq!(s.cursor(), 4);
    assert_eq!(s.card(), Some(Target::Diagnostic { range: 4..7, index: 0 }), "F8 shows the card");
    s.cx.update(|window, cx| window.draw(cx).clear(cx));
    let ten = s.cx.debug_bounds("diagnostic-fix-1").expect("the second fix");
    s.cx.simulate_click(ten.center(), Modifiers::none());
    s.cx.run_until_parked();
    assert_eq!(s.text(), "Fix ten cat.");
    assert_eq!(s.cursor(), 7, "after the fix");
    assert!(s.ranges().is_empty());
    assert_eq!(s.card(), None);

    s.keys("ctrl-z");
    assert_eq!(s.text(), "Fix teh cat.");
    s.wait(CHECK_DELAY * 2);
    assert_eq!(s.ranges(), vec![4..7]);
}

#[gpui::test]
fn next_and_previous_wrap_around(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "teh a teh b could of c");
    s.set_cursor(0);
    s.keys("f8");
    assert_eq!(s.cursor(), 6);
    s.keys("f8");
    assert_eq!(s.cursor(), 12);
    s.keys("f8");
    assert_eq!(s.cursor(), 0, "wraps to the first");
    s.keys("shift-f8");
    assert_eq!(s.cursor(), 12, "wraps to the last");
    s.set_cursor(14); // Inside "could of": back to its start.
    s.keys("shift-f8");
    assert_eq!(s.cursor(), 12);
    assert_eq!(s.card(), Some(Target::Diagnostic { range: 12..20, index: 2 }));
}

#[gpui::test]
fn helix_and_vim_brackets(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Helix, "a teh b teh");
    s.set_cursor(0);
    s.keys("] d");
    assert_eq!(s.cursor(), 2);
    s.keys("] d");
    assert_eq!(s.cursor(), 8);
    s.keys("[ d");
    assert_eq!(s.cursor(), 2);
    assert_eq!(s.text(), "a teh b teh", "no keys typed");
}

#[gpui::test]
fn vim_brackets_and_spelling_keys(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Vim, "a teh b teh");
    let events = s.events();
    s.set_cursor(0);
    s.keys("] d");
    assert_eq!(s.cursor(), 2);
    s.keys("z g");
    assert_eq!(*events.borrow(), vec!["add teh"]);
    assert!(s.ranges().is_empty(), "the word isn't flagged any more");
    assert_eq!(s.text(), "a teh b teh");
}

#[gpui::test]
fn ignored_occurrences_survive_late_checks(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "teh teh");
    s.editor.update(s.cx, |e, cx| {
        let issue = e.diagnostics().last().unwrap().clone();
        let mut notes = e.annotations().clone();
        assert!(notes.ignore(&longhand_core::review::TextSlot::Notes, e.text_str(), &issue, "teh"));
        e.set_ignored(notes.ignored().to_vec(), cx);
        let generation = e.diagnostics.generation;
        let text = e.text_str().to_owned();
        let raw = e.diagnostics.raw.clone();
        e.check_finished(generation, &text, raw, cx);
    });
    assert_eq!(s.ranges(), vec![0..3]);
    s.editor.update(s.cx, |e, cx| e.set_ignored(vec![], cx));
    assert_eq!(s.ranges(), vec![0..3, 4..7]);
}

#[gpui::test]
fn fixing_with_one_fix_offers_a_choice(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "It could of rained.");
    s.set_cursor(5);
    s.keys("ctrl-.");
    assert_eq!(s.text(), "It could of rained.");
    s.cx.simulate_input("have");
    s.keys("enter");
    assert_eq!(s.text(), "It could have rained.");
    assert_eq!(s.cursor(), 13);
}

#[gpui::test]
fn fixing_a_misspelling_picks_from_its_fixes(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "Fix teh cat.");
    s.set_cursor(5);
    s.keys("ctrl-.");
    assert_eq!(s.text(), "Fix teh cat.", "a picker, not a fix");
    s.cx.simulate_input("ten");
    s.keys("enter");
    assert_eq!(s.text(), "Fix ten cat.");
    s.keys("ctrl-z");
    assert_eq!(s.text(), "Fix teh cat.", "one undo step, and focus is back in the text");

    // The picker offers "Add to dictionary" too.
    let events = s.events();
    s.wait(CHECK_DELAY * 2);
    s.set_cursor(5);
    s.keys("ctrl-.");
    s.cx.simulate_input("dictionary");
    s.keys("enter");
    assert_eq!(*events.borrow(), vec!["add teh"]);
    assert_eq!(s.text(), "Fix teh cat.");
}

#[gpui::test]
fn a_diagnostic_without_fixes_does_not_auto_ignore(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "Well, hmm.");
    s.set_cursor(7);
    s.keys("ctrl-.");
    assert_eq!(s.ranges(), vec![6..9]);
    s.keys("escape");
    assert_eq!(s.text(), "Well, hmm.");
}

#[gpui::test]
fn add_to_dictionary_from_the_card_and_the_command(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "teh Calder teh");
    let events = s.events();
    s.set_cursor(0);
    s.editor.update_in(s.cx, |e, window, cx| e.go_to_diagnostic(true, window, cx));
    s.cx.run_until_parked();
    s.cx.update(|window, cx| window.draw(cx).clear(cx));
    let add = s.cx.debug_bounds("diagnostic-add-word").expect("a spelling card offers it");
    s.cx.simulate_click(add.center(), Modifiers::none());
    s.cx.run_until_parked();
    assert_eq!(*events.borrow(), vec!["add teh"]);
    assert!(s.ranges().is_empty(), "every “teh” at once");
    assert_eq!(s.card(), None);

    // Without a diagnostic there, the command takes the word at the cursor.
    s.set_cursor(6);
    s.cx.dispatch_action(super::AddWordToDictionary);
    s.cx.run_until_parked();
    assert_eq!(*events.borrow(), vec!["add teh", "add Calder"]);
}

#[gpui::test]
fn ignore_diagnostic_from_the_card_menu_and_command(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "could of rained, could of snowed. hmm.");
    let events = s.events();

    // Grammar card offers Ignore (not Add to dictionary).
    s.set_cursor(0);
    s.editor.update_in(s.cx, |e, window, cx| e.go_to_diagnostic(true, window, cx));
    s.cx.run_until_parked();
    s.cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(menu_labels(&mut s)[0], ["Replace with “could have”", "Ignore here", "Ignore in this project"]);
    let ignore = s.cx.debug_bounds("diagnostic-ignore").expect("a grammar card offers Ignore");
    s.cx.simulate_click(ignore.center(), Modifiers::none());
    s.cx.run_until_parked();
    assert_eq!(*events.borrow(), vec!["ignore Fake:could of"]);
    assert_eq!(s.ranges(), vec![34..37], "both “could of” gone, “hmm” remains");
    assert_eq!(s.card(), None);

    // The command ignores the remaining style diagnostic at the cursor.
    s.set_cursor(35);
    s.cx.dispatch_action(super::IgnoreDiagnostic);
    s.cx.run_until_parked();
    assert_eq!(*events.borrow(), vec!["ignore Fake:could of", "ignore Fake:hmm"]);
    assert!(s.ranges().is_empty());
}

#[gpui::test]
fn direct_fixes_leave_annotations_empty_and_conversion_is_absent_from_palette(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "teh cat could of hmm.");
    s.cx.update(|_, cx| {
        let commands = crate::commands::all(cx);
        assert!(commands.iter().any(|cmd| cmd.name == "scene_editor::FixDiagnostic"));
        assert!(!commands.iter().any(|cmd| cmd.name == "scene_editor::TurnDiagnosticsIntoSuggestions"));
    });
    s.set_cursor(1);
    s.keys("shift-f10 down enter");
    assert_eq!(s.text(), "the cat could of hmm.");
    assert!(s.editor.read_with(s.cx, |e, _| e.annotations().iter().next().is_none()));
}

/// The context menu's labels, by group.
fn menu_labels(s: &mut Setup) -> Vec<Vec<String>> {
    let groups = s.editor.read_with(s.cx, |e, cx| e.context_menu_groups(cx));
    groups.into_iter().map(|g| g.into_iter().map(|(label, _)| label.to_string()).collect()).collect()
}

#[gpui::test]
fn the_context_menu_offers_the_fixes_under_the_cursor(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "A cat sat on teh mat.");
    s.set_cursor(2);
    let paste_only: Vec<Vec<String>> = vec![vec![], vec![], vec![], vec!["Paste".into()], vec![]];
    assert_eq!(menu_labels(&mut s), paste_only, "no issue, no selection, no annotations here");
    s.set_cursor(14);
    assert_eq!(menu_labels(&mut s)[0], ["Replace with “the”", "Replace with “ten”", "Ignore here", "Add to dictionary"]);
    s.editor.update(s.cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(2..5, cx)));
    assert_eq!(menu_labels(&mut s)[3], ["Cut", "Copy", "Send selection to notes", "Paste"]);

    // A right-click on the word opens the menu there; its first item applies.
    s.set_cursor(0);
    s.cx.update(|window, cx| window.draw(cx).clear(cx));
    let teh = s.editor.read_with(s.cx, |e, cx| e.state.read(cx).range_to_bounds(&(13..16))).unwrap();
    s.cx.simulate_mouse_down(teh.center(), gpui::MouseButton::Right, Modifiers::none());
    s.cx.simulate_mouse_up(teh.center(), gpui::MouseButton::Right, Modifiers::none());
    s.cx.run_until_parked();
    assert_eq!(s.cursor(), 14, "the cursor goes where the click was");
    let in_editor = s.editor.read_with(s.cx, |e, cx| gpui_kit::Focusable::focus_handle(e.state.read(cx), cx));
    let menu_has_keys = s.cx.update(|window, _| !in_editor.is_focused(window));
    assert!(menu_has_keys, "the menu is open");
    s.keys("down enter");
    assert_eq!(s.text(), "A cat sat on the mat.");

    // The Menu key opens it at the cursor.
    s.set_cursor(14);
    s.keys("shift-f10");
    let menu_has_keys = s.cx.update(|window, _| !in_editor.is_focused(window));
    assert!(menu_has_keys, "the menu is open");
    s.keys("escape");
    let back = s.cx.update(|window, _| in_editor.is_focused(window));
    assert!(back, "Escape gives the editor the keyboard back");
}

#[gpui::test]
fn hiding_spelling_keeps_the_checker_running(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "teh mat");
    s.editor.update(s.cx, |editor, cx| {
        editor.set_mark_settings(crate::editor::MarkSettings { hide_diagnostics: true, ..Default::default() }, cx);
    });
    s.set_cursor(0);
    s.cx.simulate_input("On ");
    s.wait(CHECK_DELAY * 2);
    assert_eq!(s.ranges(), vec![3..6]);
    assert!(s.squiggles().is_empty());
    assert!(s.editor.read_with(s.cx, |e, _| e.marks().is_empty() && e.target_at(4).is_none()));
    s.editor.update(s.cx, |e, cx| e.set_mark_settings(Default::default(), cx));
    assert_eq!(s.squiggles(), vec![3..6]);
}

#[gpui::test]
fn undo_restores_an_ignored_occurrence(cx: &mut TestAppContext) {
    let mut s = setup(cx, Preset::Standard, "teh teh");
    s.editor.update(s.cx, |e, cx| {
        let mut notes = e.annotations().clone();
        assert!(notes.ignore(&longhand_core::review::TextSlot::Notes, e.text_str(), e.diagnostics().first().unwrap(), "teh"));
        e.set_ignored(notes.ignored().to_vec(), cx);
    });
    s.set_cursor(1);
    s.keys("backspace");
    s.wait(CHECK_DELAY * 2);
    assert_eq!(s.ranges(), vec![3..6]);
    s.keys("ctrl-z");
    s.wait(CHECK_DELAY * 2);
    assert_eq!(s.ranges(), vec![4..7]);
    s.keys("ctrl-y");
    s.wait(CHECK_DELAY * 2);
    assert_eq!(s.ranges(), vec![3..6]);
}
