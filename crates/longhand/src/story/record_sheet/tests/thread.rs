//! A thread's sheet: its events in order, its kind and its color.

use gpui::TestAppContext;
use gpui_kit::component::select::SelectEvent;
use longhand_core::story::records::ThreadKind;

use super::super::{Form, ListField, MoveItemDown, RemoveItem};
use super::{open, slug};
use crate::binder::BinderRef;

#[gpui::test]
fn a_threads_events_in_order(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Thread(slug("the-inheritance")));
    // The Letter names the thread but isn't in its list.
    assert_eq!(f.sheet.read_with(f.cx, |s, _| s.naming_only()), [slug("the-letter")]);

    f.sheet.update(f.cx, |s, cx| s.move_id(ListField::Events, &slug("the-wedding"), -1, cx));
    assert_eq!(f.thread().events, [slug("the-wedding"), slug("tobin-leaves")]);
    f.sheet.update(f.cx, |s, cx| s.move_id(ListField::Events, &slug("the-wedding"), -1, cx));
    assert_eq!(f.thread().events, [slug("the-wedding"), slug("tobin-leaves")], "already first");
    assert_eq!(f.changes(), 1);

    // Putting a naming event in the order.
    f.sheet.update(f.cx, |s, cx| s.add_id(ListField::Events, slug("the-letter"), cx));
    assert_eq!(f.thread().events.len(), 3);
    assert!(f.sheet.read_with(f.cx, |s, _| s.naming_only()).is_empty());

    // From the keyboard: Tab to an item, then move it and remove it.
    let handle = f.sheet.update(f.cx, |s, cx| s.item_focus(ListField::Events, &slug("the-wedding"), cx));
    f.cx.update(|window, cx| handle.focus(window, cx));
    f.cx.dispatch_action(MoveItemDown);
    f.cx.run_until_parked();
    assert_eq!(f.thread().events, [slug("tobin-leaves"), slug("the-wedding"), slug("the-letter")]);
    f.cx.simulate_keystrokes("alt-down");
    f.cx.run_until_parked();
    assert_eq!(f.thread().events, [slug("tobin-leaves"), slug("the-letter"), slug("the-wedding")]);
    f.cx.dispatch_action(RemoveItem);
    f.cx.run_until_parked();
    assert_eq!(f.thread().events, [slug("tobin-leaves"), slug("the-letter")]);
    // Focus went to the item before; delete removes that too.
    f.cx.simulate_keystrokes("delete");
    f.cx.run_until_parked();
    assert_eq!(f.thread().events, [slug("tobin-leaves")]);

    // Adding from the picker, which leaves out what's listed.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Events, window, cx));
    f.pick("wedding");
    assert_eq!(f.thread().events, [slug("tobin-leaves"), slug("the-wedding")]);
}

#[gpui::test]
fn a_threads_kind_and_color(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Thread(slug("the-inheritance")));
    let (kind, color) = f.sheet.read_with(f.cx, |s, _| match &s.form {
        Form::Thread(t) => (t.kind.clone(), t.color.clone()),
        _ => panic!(),
    });
    kind.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("arc".into())))));
    color.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("thread-4".into())))));
    f.cx.run_until_parked();
    let thread = f.thread();
    assert_eq!((thread.kind, thread.color.as_deref()), (ThreadKind::Arc, Some("thread-4")));
    color.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(None))));
    f.cx.run_until_parked();
    assert_eq!(f.thread().color, None, "automatic");
    assert_eq!(f.changes(), 3);
}
