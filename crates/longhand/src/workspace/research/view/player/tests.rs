//! A delayed recording check must respect more recent playback commands.
use super::{Index, ItemPath, Marks, Observation, Session, Uuid};
use crate::workspace::{Doc, tests::setup_with_root};

#[gpui::test]
fn related_jump_yields_to_a_seek_during_verification(cx: &mut gpui::TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let path = "research/interview.ogg";
    std::fs::write(root.join(path), "interview").unwrap();
    let mark = Uuid::new_v4();
    let (view, id) = workspace.update_in(cx, |ws, window, cx| {
        ws.project.enable_item_links().unwrap();
        let index = Index::read(&root).unwrap();
        let id = index.find(&ItemPath::parse(path).unwrap()).unwrap();
        Marks {
            observations: vec![Observation {
                id: mark.to_string(),
                digest: blake3::hash(b"interview").to_hex().to_string(),
                start_ms: 3200,
                end_ms: None,
                text: "Ferry".into(),
            }],
        }
        .save(&root, id, &Marks::default())
        .unwrap();
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), false, window, cx);
        let Doc::Research(view) = &ws.pane.open.as_ref().unwrap().doc else {
            panic!("recording")
        };
        (view.clone(), id)
    });
    view.update(cx, |v, cx| {
        for seek in [false, true] {
            let p = v.player.as_mut().unwrap();
            p.session = None;
            p.verified = None;
            assert!(v.show_related(id, mark, cx));
            let session = Session::fixture(&root, path, 0);
            if seek {
                session.state().seek(6400, true);
            }
            v.player.as_mut().unwrap().session = Some(session);
            v.tick(cx);
            let state = v.player.as_ref().unwrap().state().unwrap();
            assert_eq!(state.position(), if seek { 6400 } else { 3200 });
            assert_eq!(state.playing(), seek);
        }
    });
}
