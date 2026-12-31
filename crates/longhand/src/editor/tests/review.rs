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
    assert!(matches!(
        location(text.len() - 8..text.len(), cx),
        Some(RangeLocation::Below(_))
    ));
    state.update(cx, |s, cx| {
        s.set_scroll_offset(point(px(0.), px(-1500.)), cx)
    });
    cx.run_until_parked();
    let Some(RangeLocation::Above(x)) = location(0..6, cx) else {
        panic!("above")
    };
    let Some(RangeLocation::Below(y)) = location(text.len() - 8..text.len(), cx) else {
        panic!("below")
    };
    let viewport = state.read_with(cx, |s, _| s.text_bounds().unwrap());
    assert!(x < viewport.center().x && y <= viewport.right());
    let Some(RangeLocation::Visible(fragment)) = location(range, cx) else {
        panic!("visible middle")
    };
    assert!(state.read_with(cx, |s, _| {
        s.text_bounds().unwrap().contains(&fragment.center())
    }));
}

#[gpui::test]
fn offscreen_passages_follow_their_position_on_the_line(cx: &mut TestAppContext) {
    use gpui_base::input::RangeLocation;
    let text = format!(
        "{}First words and some more words at the end.",
        "Paragraph\n".repeat(200)
    );
    let (editor, cx) = editor(cx, ProseKind::Formatted, &text);
    let start = text.find("First").unwrap();
    let end = text.find("end.").unwrap();
    editor.read_with(cx, |editor, cx| {
        let state = editor.state().read(cx);
        let Some(RangeLocation::Below(left)) = state.range_location(&(start..start + 5)) else {
            panic!("first")
        };
        let Some(RangeLocation::Below(right)) = state.range_location(&(end..end + 3)) else {
            panic!("last")
        };
        assert!(left < right);
    });
}
