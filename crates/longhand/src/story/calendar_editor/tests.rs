//! Tests for the calendar editor.
use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use longhand_core::story::calendar::GREGORIAN_TOML;
use longhand_core::{Project, Slug};

use super::{CalendarEditor, EditorMode, GoToProblem};
use crate::story::StoryEvent;

const CALDER: &str = "name = \"Calder\"\n\n[[month]]\nname = \"Thaw\"\ndays = 30\n";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// An editor for `id` (with its file's text, or the built-in Gregorian's)
/// in a project with the Calder calendar, and how many `Changed` it emits.
fn open<'a>(
    cx: &'a mut TestAppContext,
    id: &str,
) -> (tempfile::TempDir, Entity<CalendarEditor>, Rc<RefCell<usize>>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    fs::create_dir_all(root.join("codex/calendars")).unwrap();
    fs::write(root.join("codex/calendars/calder.toml"), CALDER).unwrap();
    let project = Project::open(&root).unwrap();
    let id = slug(id);
    let text = project.calendar_text(&id).unwrap_or(GREGORIAN_TOML).to_owned();
    let changes = Rc::new(RefCell::new(0));
    let slot = Rc::new(RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let (slot, changes) = (slot.clone(), changes.clone());
        move |window, cx| {
            let editor = cx.new(|cx| CalendarEditor::new(id, text, &project, window, cx));
            cx.subscribe(&editor, move |_, _, event: &StoryEvent, _| {
                if matches!(event, StoryEvent::Changed) {
                    *changes.borrow_mut() += 1;
                }
            })
            .detach();
            *slot.borrow_mut() = Some(editor.clone());
            gpui_kit::base::Root::new(editor, window, cx)
        }
    });
    cx.run_until_parked();
    let editor = slot.borrow_mut().take().unwrap();
    (dir, editor, changes, cx)
}

#[gpui::test]
fn calendar_fields_keep_their_width_and_focus_when_the_converter_moves(cx: &mut TestAppContext) {
    use gpui::{Focusable as _, px, size};

    let (_dir, editor, changes, cx) = open(cx, "calder");
    editor.update_in(cx, |e, w, cx| e.focus(w, cx));
    cx.simulate_keystrokes("tab tab");
    for (width, stacked) in [(990., false), (610., true), (360., true), (990., false)] {
        cx.simulate_resize(size(px(width), px(750.)));
        cx.run_until_parked();
        let form = cx.debug_bounds("calendar-visual").unwrap();
        let panel = cx.debug_bounds("calendar-preview").unwrap();
        let era = cx.debug_bounds("calendar-era").unwrap();
        let hours = cx.debug_bounds("calendar-hours").unwrap();
        assert!(hours.size.width >= px(72.) && hours.right() <= form.right(), "{width} {hours:?}");
        assert!(era.size.width >= px(120.) && era.right() <= form.right(), "{width} {era:?}");
        assert!(panel.size.height > px(120.) && form.size.height > px(240.));
        assert_eq!(panel.top() >= form.bottom(), stacked, "{width} {form:?} {panel:?}");
        cx.update(|window, cx| {
            let field = editor.read(cx).visual.hours_per_day.read(cx);
            assert!(field.focus_handle(cx).is_focused(window));
            assert_eq!(field.value(), "24");
        });
    }
    assert_eq!(*changes.borrow(), 0);
}

#[gpui::test]
fn typing_updates_the_preview_and_what_can_be_saved(cx: &mut TestAppContext) {
    let (_dir, editor, changes, cx) = open(cx, "calder");
    assert!(editor.read_with(cx, |e, cx| e.can_save(cx) && !e.is_read_only()));
    let months = editor.read_with(cx, |e, _| e.preview().as_ref().unwrap().months.clone());
    assert_eq!(months, [("Thaw".to_string(), 30, 0)]);

    editor.update_in(cx, |e, window, cx| {
        e.set_mode(EditorMode::Toml, window, cx);
        e.focus(window, cx);
    });
    cx.simulate_keystrokes("ctrl-end");
    cx.simulate_input("[[month]]\nname = \"Frost\"\ndays = ");
    cx.run_until_parked();
    assert!(*changes.borrow() > 0);
    assert!(!editor.read_with(cx, |e, cx| e.can_save(cx)));
    let problem = editor.read_with(cx, |e, _| e.preview().as_ref().unwrap_err().clone());
    assert_eq!(problem.line, Some(8), "{problem:?}");

    // F8 goes to the problem.
    cx.simulate_keystrokes("ctrl-home");
    cx.dispatch_action(GoToProblem);
    cx.run_until_parked();
    let span = problem.span.unwrap();
    assert_eq!(editor.read_with(cx, |e, cx| e.state.read(cx).cursor()), span.start);

    cx.simulate_keystrokes("ctrl-end");
    cx.simulate_input("40\n");
    cx.run_until_parked();
    assert!(editor.read_with(cx, |e, cx| e.can_save(cx)));
    let preview = editor.read_with(cx, |e, _| e.preview().as_ref().unwrap().clone());
    assert_eq!(preview.year, "A year has 2 months and 70 days.");
    assert!(editor.read_with(cx, |e, cx| e.text(cx)).ends_with("days = 40\n"));
}

#[gpui::test]
fn gregorian_is_shown_read_only(cx: &mut TestAppContext) {
    let (_dir, editor, changes, cx) = open(cx, "gregorian");
    assert!(editor.read_with(cx, |e, cx| e.is_read_only() && !e.can_save(cx)));
    editor.update_in(cx, |e, window, cx| {
        e.set_mode(EditorMode::Toml, window, cx);
        e.focus(window, cx);
    });
    cx.simulate_input("x");
    cx.simulate_keystrokes("enter backspace");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), GREGORIAN_TOML);
    assert_eq!(*changes.borrow(), 0);
    let preview = editor.read_with(cx, |e, _| e.preview().as_ref().unwrap().clone());
    assert_eq!(preview.months.len(), 12);
    // Without one set in longhand.toml, it's the default calendar.
    assert!(preview.placement[0].starts_with("It's the default calendar"));
    assert_eq!(preview.placement[1], "Its 1-01-01 is 1 Thaw 1 in Calder.");
}

#[gpui::test]
fn visual_editor_updates_day_length_weeks_months_and_festivals(cx: &mut TestAppContext) {
    let (_dir, editor, changes, cx) = open(cx, "calder");
    assert_eq!(editor.read_with(cx, |e, _| e.mode()), EditorMode::Visual);

    // Add a weekday and a month, and add a 7-day festival via visual controls.
    editor.update_in(cx, |e, window, cx| {
        e.add_weekday(window, cx);
        e.add_weekday(window, cx);
        e.add_month(window, cx);
        e.visual.new_holiday_name.update(cx, |s, cx| s.set_value("Seven-Day Lantern Festival", window, cx));
        e.visual.new_holiday_day.update(cx, |s, cx| s.set_value("14", window, cx));
        e.visual.new_holiday_days.update(cx, |s, cx| s.set_value("7", window, cx));
        e.visual.new_holiday_note.update(cx, |s, cx| s.set_value("Harbour lanterns.", window, cx));
        e.add_holiday(window, cx);
    });
    cx.run_until_parked();
    assert!(*changes.borrow() > 0);
    assert!(editor.read_with(cx, |e, cx| e.can_save(cx)));
    let text = editor.read_with(cx, |e, cx| e.text(cx));
    assert!(text.contains("weekdays = [\"Day 1\", \"Day 2\"]"), "{text}");
    assert!(text.contains("name = \"Month 2\""), "{text}");
    assert!(text.contains("name = \"Seven-Day Lantern Festival\""), "{text}");
    assert!(text.contains("days = 7"), "{text}");
}
