//! A pending Codex edit and a missing scene must each be resolved before leaving.

use super::*;
use crate::workspace::Doc;

const SHEET: &str = "codex/characters/mara.md";

fn check(
    ws: &Entity<Workspace>,
    cx: &mut VisualTestContext,
    root: &Path,
    original: &[u8],
    copied: bool,
    saved: bool,
) {
    ws.read_with(cx, |ws, cx| {
        let mut scenes = 0;
        let mut sheets = 0;
        for pane in ws.panes() {
            assert!(pane.pending_save.is_none());
            match pane.open.as_ref().map(|open| &open.doc) {
                Some(Doc::Document(editor)) => {
                    scenes += 1;
                    assert_eq!(editor.read(cx).text(cx), "Mine.");
                    assert!(matches!(pane.save_state, SaveState::Conflict));
                    assert!(pane.missing.is_some());
                }
                Some(Doc::Entity(sheet)) => {
                    sheets += 1;
                    assert_eq!(sheet.read(cx).prose(cx), "A pilot.");
                    assert_eq!(pane.is_saved(), saved);
                    if !saved {
                        assert!(matches!(pane.save_state, SaveState::Pending));
                    }
                }
                None => assert!(pane.is_saved()),
                _ => panic!("unexpected document"),
            }
        }
        assert_eq!(scenes, usize::from(!copied));
        assert_eq!(sheets, 1);
        assert!(ws.export_dialog.is_none());
    });
    assert!(!root.join(SCENE).exists());
    let bytes = fs::read(root.join(SHEET)).unwrap();
    if saved {
        assert!(String::from_utf8(bytes).unwrap().contains("A pilot."));
    } else {
        assert_eq!(bytes, original);
    }
    let copies: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("Recovered-")
        })
        .collect();
    assert_eq!(copies.len(), usize::from(copied));
    if let Some(copy) = copies.first() {
        assert_eq!(scene(&copy.join("untitled-scene.html")), "Mine.");
    }
    assert!(longhand_core::vcs::snapshot::list(root).unwrap().is_empty());
}

#[gpui::test]
fn pending_codex_and_recovery_block_leaving_export_and_snapshot(cx: &mut TestAppContext) {
    // docs/spec/persistence.md#save-017
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let id = project
        .create_entity(&Slug::new("character").unwrap(), "Mara")
        .unwrap();
    let root = project.root();
    let original = fs::read(root.join(SHEET)).unwrap();
    let (ws, view) = open_with_root(cx, root, UiStateStore::none());
    view.simulate_input("Mine.");
    view.run_until_parked();
    drive(Action::Delete, root, &ws, view);
    drive(Action::Refresh, root, &ws, view);
    ws.update_in(view, |ws, window, cx| {
        ws.open_to_side(BinderRef::Entity(id), window, cx)
    });
    view.run_until_parked();
    view.simulate_keystrokes("ctrl-alt-p");
    view.run_until_parked();
    view.simulate_input("A pilot.");
    view.run_until_parked();
    check(&ws, view, root, &original, false, false);

    for codex_leads in [true, false] {
        ws.read_with(view, |ws, _| {
            assert_eq!(
                matches!(ws.pane.target(), Some(BinderRef::Entity(_))),
                codex_leads
            );
        });
        view.simulate_keystrokes("ctrl-shift-x");
        view.run_until_parked();
        check(&ws, view, root, &original, false, false);
        view.dispatch_action(crate::workspace::SaveSnapshot);
        view.run_until_parked();
        view.simulate_input("Blocked draft");
        view.simulate_keystrokes("enter");
        view.run_until_parked();
        check(&ws, view, root, &original, false, false);
        view.simulate_keystrokes("escape");
        view.run_until_parked();
        ws.update_in(view, |ws, window, cx| ws.switch_pane(window, cx));
        view.run_until_parked();
    }
    let ask = |view: &mut VisualTestContext| {
        ws.update_in(view, |ws, window, cx| {
            assert!(!ws.save_all_to_leave(cx));
            ws.ask_to_leave(|_, _| {}, window, cx);
        });
        view.run_until_parked();
    };
    ask(view);
    click("leave-cancel", view);
    check(&ws, view, root, &original, false, false);
    ws.update_in(view, |ws, window, cx| ws.switch_pane(window, cx));
    view.run_until_parked();
    ask(view);
    click("leave-save", view);
    check(&ws, view, root, &original, true, false);
    ask(view);
    click("leave-save", view);
    check(&ws, view, root, &original, true, true);
    assert!(ws.update(view, |ws, cx| ws.save_all_to_leave(cx)));
}
