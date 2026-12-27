//! Color picker interaction in a narrow workspace.
use super::{editor_text,select,setup_with_root};
use gpui::{TestAppContext,px,size};
#[gpui::test]
fn custom_color_rejects_partial_input_and_applies_to_the_original_selection(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(900.), px(640.)));
    cx.simulate_input("Dear Mara");
    select(&workspace, 5..9, cx);
    cx.dispatch_action(crate::editor::draft::TextColor);
    cx.run_until_parked();
    cx.simulate_input("#2449");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear Mara");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("#244989");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear [Mara]{.run color=#244989}");
}
