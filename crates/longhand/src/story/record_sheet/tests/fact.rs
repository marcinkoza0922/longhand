//! A fact's sheet: its characters and their changes.

use gpui::TestAppContext;
use gpui_kit::component::select::SelectEvent;
use longhand_core::story::records::{Anchor, KnowledgeState};

use super::{open, slug};
use crate::binder::BinderRef;

#[gpui::test]
fn a_facts_characters_and_changes(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Fact(slug("a-secret")));
    let truth = f.sheet.read_with(f.cx, |s, _| s.fact().unwrap().truth.clone());
    truth.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("false".into())))));
    f.cx.run_until_parked();
    assert!(!f.fact().truth);

    // A change's state, belief and source.
    let (state, belief, source) = f.sheet.read_with(f.cx, |s, _| {
        let row = &s.fact().unwrap().rows[0][1];
        (row.state.clone(), row.belief.clone(), row.source.clone())
    });
    state.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("suspects".into())))));
    f.cx.update(|window, cx| belief.update(cx, |i, cx| i.focus(window, cx)));
    f.retype("She is a bastard. ");
    f.cx.update(|window, cx| source.update(cx, |i, cx| i.focus(window, cx)));
    f.retype("tobin");
    let change = f.fact().states[0].changes[1].clone();
    assert_eq!(change.state, KnowledgeState::Suspects);
    assert_eq!(change.belief.as_deref(), Some("She is a bastard."));
    assert_eq!(change.source.as_deref(), Some("tobin"));
    assert_eq!(change.note.as_deref(), Some("kept"), "what the form doesn't show stays");
    assert_eq!(change.anchor(), Some(Anchor::Event(slug("the-letter"))));
    let label = f.sheet.read_with(f.cx, |s, _| s.anchor_label(&change));
    assert_eq!(label, ("At event: The letter".into(), true));

    // The source from a picker of entities.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick_source(0, 1, window, cx));
    f.pick("mara");
    assert_eq!(f.fact().states[0].changes[1].source.as_deref(), Some("mara-voss"));
    assert_eq!(source.read_with(f.cx, |i, _| i.value().to_string()), "mara-voss");

    // The anchor: start, a scene or an event.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick_anchor(0, 1, window, cx));
    f.pick("untitled");
    assert_eq!(f.fact().states[0].changes[1].anchor(), Some(Anchor::Scene(slug("untitled-scene"))));

    // A new change asks where it happens.
    f.sheet.update_in(f.cx, |s, window, cx| s.add_change(0, window, cx));
    f.pick("wedding");
    let changes = f.fact().states[0].changes.clone();
    assert_eq!(changes.len(), 3);
    assert_eq!(
        (changes[2].state, changes[2].anchor()),
        (KnowledgeState::Knows, Some(Anchor::Event(slug("the-wedding"))))
    );
    f.sheet.update_in(f.cx, |s, window, cx| s.remove_change(0, 0, window, cx));
    assert_eq!(f.fact().states[0].changes.len(), 2);
    // The rows were made again, and still edit the right change.
    let state = f.sheet.read_with(f.cx, |s, _| s.fact().unwrap().rows[0][1].state.clone());
    state.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("forgot".into())))));
    f.cx.run_until_parked();
    assert_eq!(f.fact().states[0].changes[1].state, KnowledgeState::Forgot);

    // Characters: the reader is offered, and those present aren't.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick_character(window, cx));
    f.pick("reader");
    f.sheet.update_in(f.cx, |s, window, cx| s.pick_character(window, cx));
    f.pick("tobin");
    let fact = f.fact();
    let whos: Vec<&str> = fact.states.iter().map(|s| s.who.as_str()).collect();
    assert_eq!(whos, ["mara-voss", "@reader", "tobin"]);
    assert_eq!(fact.states[2].changes[0].anchor(), Some(Anchor::Start));
    assert_eq!(fact.states[2].changes[0].state, KnowledgeState::Unaware);
    f.sheet.update_in(f.cx, |s, window, cx| s.remove_character(1, window, cx));
    let whos: Vec<String> = f.fact().states.iter().map(|s| s.who.clone()).collect();
    assert_eq!(whos, ["mara-voss", "tobin"]);
    assert!(f.sheet.read_with(f.cx, |s, _| s.fact().unwrap().rows.len()) == 2);
}
