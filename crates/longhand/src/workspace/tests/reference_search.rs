//! Find and navigate in a read-only reference with each preset.
use super::*;
use crate::config::Config;

fn reference_search(cx: &mut TestAppContext, preset: crate::config::Preset, keys: [&str; 3]) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let mut config = Config::default();
        config.keymap.preset = preset;
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel")
        .unwrap()
        .root()
        .to_path_buf();
    let path = "research/Interview.rtf";
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(root.join(path), r"{\rtf1 Tide and tide.}").unwrap();
    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    ws.update_in(cx, |ws, w, cx| ws.open_research(path.into(), true, w, cx));
    cx.run_until_parked();
    let [find, next, previous] = keys;
    cx.simulate_keystrokes(find);
    cx.simulate_input("TIDE");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let selected = |cx: &mut VisualTestContext| {
        ws.read_with(cx, |ws, cx| {
            let super::super::Doc::Research(view) = &ws.pane.open.as_ref().unwrap().doc
            else {
                panic!("Expected a reference");
            };
            view.read(cx).document_match()
        })
    };
    assert_eq!(selected(cx), Some(0..4));
    cx.simulate_keystrokes(next);
    assert_eq!(selected(cx), Some(9..13));
    cx.simulate_keystrokes(previous);
    assert_eq!(selected(cx), Some(0..4));
    if crate::pdf_worker::supported() {
        let path = "research/Route.pdf";
        fs::write(root.join(path), research::pdf::reference_pdf()).unwrap();
        ws.update_in(cx, |ws, w, cx| {
            ws.refresh_from_disk(w, cx);
            ws.open_research(path.into(), true, w, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes(find);
        cx.simulate_input("FERRY");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_keystrokes("home");
        cx.run_until_parked();
        cx.simulate_keystrokes(next);
        cx.run_until_parked();
        ws.read_with(cx, |ws, cx| {
            let states = ws.current_view_states(cx);
            assert_eq!(states[&format!("pdf-{path}")]["page"].as_integer(), Some(2));
        });
    }
}

#[gpui::test]
fn standard_reference_search(cx: &mut TestAppContext) {
    reference_search(
        cx,
        crate::config::Preset::Standard,
        ["ctrl-f", "f3", "shift-f3"],
    );
}

#[gpui::test]
fn vim_reference_search(cx: &mut TestAppContext) {
    reference_search(cx, crate::config::Preset::Vim, ["/", "n", "shift-n"]);
}

#[gpui::test]
fn helix_reference_search(cx: &mut TestAppContext) {
    reference_search(cx, crate::config::Preset::Helix, ["/", "n", "shift-n"]);
}
