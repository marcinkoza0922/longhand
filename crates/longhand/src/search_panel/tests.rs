//! Keyboard actions in Find and Replace with the Standard keymap.

use gpui_kit::{Modifiers, TestAppContext, VisualTestContext};
use longhand_core::Slug;
use longhand_core::search::{Corpus, Doc, Options, SearchIn};

use super::{SearchEvent, SearchPanel};

fn toggle_replace(cx: &mut VisualTestContext) {
    let checkbox = cx.debug_bounds("search-show-replace").unwrap();
    cx.simulate_click(checkbox.center(), Modifiers::default());
    cx.run_until_parked();
}

#[gpui_kit::test]
fn replacement_shortcuts_require_a_visible_replacement_field(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let (panel, cx) = cx.add_window_view(|window, cx| {
        SearchPanel::new(Options::default(), SearchIn::default(), false, false, window, cx)
    });
    panel.update_in(cx, |panel, window, cx| {
        panel.set_query("ship", window, cx);
        let corpus =
            Corpus { docs: vec![Doc::document(Slug::new("arrival").unwrap(), "Arrival", "Port", "The ship came in.")] };
        panel.run(corpus, panel.compiled(cx).unwrap().unwrap(), cx);
        panel.focus_query(window, cx);
    });
    cx.run_until_parked();
    assert!(panel.read_with(cx, |panel, _| panel.selected().is_some()));

    let mut events = cx.events(&panel);
    cx.simulate_keystrokes("ctrl-shift-enter ctrl-alt-enter");
    cx.run_until_parked();
    assert!(events.try_recv().is_err(), "Find must never replace a match with an empty string");

    toggle_replace(cx);
    assert_eq!(events.try_recv().unwrap(), SearchEvent::Changed);
    panel.update_in(cx, |panel, window, cx| {
        panel.set_replacement("boat", window, cx);
        panel.focus_results(window, cx);
    });
    cx.simulate_keystrokes("ctrl-shift-enter ctrl-alt-enter");
    cx.run_until_parked();
    assert_eq!(events.try_recv().unwrap(), SearchEvent::Replace(0));
    assert_eq!(events.try_recv().unwrap(), SearchEvent::ReplaceAll);

    toggle_replace(cx);
    assert_eq!(events.try_recv().unwrap(), SearchEvent::Changed);
    panel.update_in(cx, |panel, window, cx| panel.focus_results(window, cx));
    cx.simulate_keystrokes("ctrl-shift-enter ctrl-alt-enter");
    cx.run_until_parked();
    assert!(events.try_recv().is_err(), "Find must never reuse a hidden replacement");
}
