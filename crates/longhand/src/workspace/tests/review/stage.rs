//! Stage priority and selection in the Issues document.

use super::*;

#[gpui::test]
fn stage_priority_reorders_feedback_without_losing_selection(cx: &mut TestAppContext) {
    use longhand_core::review::Kind;
    let (_dir, _root, ws, cx) = setup(cx);
    let key = ReviewKey::Scene(slug("untitled-scene"), "w1".into());
    run(cx, "ctrl-shift-r");
    reveal(&ws, cx, key.clone());
    ws.update(cx, |ws, cx| {
        ws.write_novel_setting("manuscript.stage", Some(&"editing".into()), cx).unwrap();
        ws.refresh_feedback(cx);
    });
    cx.run_until_parked();
    assert_eq!(selected(&ws, cx).summary.key, key);
    ws.read_with(cx, |ws, cx| {
        let page = ws.issues().unwrap();
        let page = page.read(cx);
        assert_eq!(page.scope(), &crate::story::issues_view::Scope::Project);
        assert_eq!(page.first_kind(), Some(Kind::Suggestion));
    });
}
