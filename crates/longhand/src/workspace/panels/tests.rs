//! Fitted and restored panel dimensions.

// Not `use super::*`: GPUI's `test` attribute would come with it.
use super::{BINDER, fit, px};

#[test]
fn panels_give_up_room_in_proportion() {
    let min = [px(160.), px(220.)];
    assert_eq!(fit([px(260.), px(300.)], min, px(560.)), [px(260.), px(300.)], "they fit");
    assert_eq!(fit([px(260.), px(320.)], min, px(480.)), [px(210.), px(270.)]);
    assert_eq!(fit([px(260.), px(320.)], min, px(100.)), min, "no less than their minimums");
}

#[test]
fn sizes_from_the_ui_state_are_kept_in_range() {
    assert_eq!(BINDER.size(None), px(260.));
    assert_eq!(BINDER.size(Some(333.)), px(333.));
    assert_eq!(BINDER.size(Some(5.)), px(160.));
    assert_eq!(BINDER.size(Some(9000.)), px(520.));
    assert_eq!(BINDER.size(Some(f32::NAN)), px(260.));
}
