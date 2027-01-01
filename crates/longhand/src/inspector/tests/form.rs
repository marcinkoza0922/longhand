//! Document fields in Details.

use gpui::TestAppContext;
use longhand_core::scene::DocumentMeta;

use super::*;

fn bare(id: &str) -> DocumentInfo {
    let meta = DocumentMeta::new(slug(id), "Untitled scene");
    DocumentInfo { meta, ..scene(id, "") }
}

#[gpui::test]
fn details_show_all_fields_on_each_scene(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Document(bare("one")));
    for id in ["one", "two"] {
        show(&inspector, Subject::Document(bare(id)), cx);
        redraw(cx);
        for field in ["inspector-location", "inspector-author", "inspector-time", "inspector-threads"] {
            assert!(cx.debug_bounds(field).is_some(), "{field} on {id}");
        }
    }
    assert!(events.borrow().is_empty());
}
