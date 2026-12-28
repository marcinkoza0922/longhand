//! Issues selection across navigation and split panes.
use super::{ReviewKey,TestAppContext,setup,run,slug,reveal,selected};

#[gpui::test]
fn issues_keeps_a_filtered_selection_across_back_and_split(cx:&mut TestAppContext){
    let (_dir,_root,workspace,cx)=setup(cx);
    run(cx,"ctrl-shift-r");
    let key=ReviewKey::Scene(slug("harbour"),"c2".into());
    reveal(&workspace,cx,key.clone());
    run(cx,"enter");
    assert_eq!(workspace.read_with(cx,|ws,_|ws.open_scene_id().cloned()),Some(slug("harbour")));
    run(cx,"alt-left");
    assert!(workspace.read_with(cx,|ws,_|ws.issues().is_some()),"Back should return to Issues");
    assert_eq!(selected(&workspace,cx).summary.key,key);
    workspace.update_in(cx,|ws,window,cx|{
        ws.open_to_side(crate::binder::BinderRef::Scene(slug("harbour")),window,cx);
    });
    cx.run_until_parked();
    run(cx,"ctrl-shift-r");
    assert!(workspace.read_with(cx,|ws,_|ws.issues().is_some()),"Open issues should focus the other pane");
    assert_eq!(selected(&workspace,cx).summary.key,key);
    workspace.read_with(cx,|ws,_|assert!(ws.is_beside(&crate::binder::BinderRef::Scene(slug("harbour")))));
}

#[gpui::test]
fn type_dropdown_cancels_and_returns_to_the_issues_list(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    run(cx, "ctrl-shift-r");
    let original = selected(&workspace, cx).summary.key.clone();
    run(cx, "t down escape");
    assert_eq!(selected(&workspace, cx).summary.key, original);
    run(cx, "t down down enter");
    assert_eq!(selected(&workspace, cx).summary.kind, longhand_core::review::Kind::Comment);
    run(cx, "s");
    assert!(workspace.read_with(cx, |ws, _| ws.issues().is_some()));
}
