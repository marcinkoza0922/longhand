//! Scene fields in Details.

use gpui::TestAppContext;
use longhand_core::scene::SceneMeta;

use super::*;

fn bare(id: &str) -> SceneInfo {
    let meta = SceneMeta::new(slug(id), "Untitled scene");
    SceneInfo { meta, show_title: true, ..scene(id, "") }
}

#[gpui::test]
fn details_show_all_fields_on_each_scene(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Scene(bare("one")));
    for id in ["one", "two"] {
        show(&inspector, Subject::Scene(bare(id)), cx);
        redraw(cx);
        for field in ["inspector-location", "inspector-author", "inspector-time", "inspector-threads"] {
            assert!(cx.debug_bounds(field).is_some(), "{field} on {id}");
        }
    }
    assert!(events.borrow().is_empty());
}
