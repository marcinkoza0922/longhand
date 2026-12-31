//! Passage geometry in the editor viewport.

use super::*;

#[gpui::test]
fn review_location_tracks_a_wrapped_passage_across_the_viewport(cx: &mut TestAppContext) {
    use gpui_base::input::RangeLocation;
    let text = "A long *paragraph* of prose. ".repeat(500);
    let (editor, cx) = editor(cx, ProseKind::Formatted, &text);
    let state = editor.read_with(cx, |editor, _| editor.state().clone());
    let range = 0..text.len();
    let location =
        |range, cx: &mut VisualTestContext| state.read_with(cx, |s, _| s.range_location(&range));
    assert_eq!(
        location(text.len() - 8..text.len(), cx),
        Some(RangeLocation::Below)
    );
    state.update(cx, |s, cx| {
        s.set_scroll_offset(point(px(0.), px(-1500.)), cx)
    });
    cx.run_until_parked();
    assert_eq!(location(0..6, cx), Some(RangeLocation::Above));
    assert_eq!(
        location(text.len() - 8..text.len(), cx),
        Some(RangeLocation::Below)
    );
    let Some(RangeLocation::Visible(fragment)) = location(range, cx) else {
        panic!("visible middle")
    };
    assert!(state.read_with(cx, |s, _| {
        s.text_bounds().unwrap().contains(&fragment.center())
    }));
}
