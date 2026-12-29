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

#[gpui::test]
fn video_fits_remaining_space_and_centers_transport(cx: &mut gpui::TestAppContext) {
    use gpui::{px, size};
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let path = "research/video.mp4";
    std::fs::write(root.join(path), "video").unwrap();
    let view = workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), false, window, cx);
        let Doc::Research(view) = &ws.pane.open.as_ref().unwrap().doc else {
            panic!("video")
        };
        view.clone()
    });
    view.update(cx, |v, cx| {
        v.fixture_clock(0, cx);
        v.player.as_ref().unwrap().state().unwrap().frame = Some((160, 90, vec![0; 160 * 90 * 4]));
        v.tick(cx);
        cx.notify();
    });
    for width in [1600., 700.] {
        cx.simulate_resize(size(px(width), px(800.)));
        cx.run_until_parked();
        let surface = cx.debug_bounds("recording-surface").unwrap();
        let picture = cx.debug_bounds("video-picture").unwrap();
        let play = cx.debug_bounds("recording-space").unwrap();
        assert!(picture.size.height > px(350.), "{picture:?} {surface:?}");
        assert_eq!(picture.size.width, surface.size.width);
        assert!((play.center().x - surface.center().x).abs() <= px(1.));
        assert!(play.top() >= picture.bottom() && play.bottom() <= surface.bottom());
    }
    let scale = view.update_in(cx, |v, window, cx| {
        v.transport("size", window, cx);
        window.scale_factor()
    });
    cx.run_until_parked();
    let picture = cx.debug_bounds("video-picture").unwrap();
    // One decoded pixel per physical display pixel, including on HiDPI.
    assert_eq!(
        picture.size.map(|length| length * scale),
        size(px(160.), px(90.))
    );
    let overlay = cx.debug_bounds("video-play-overlay").unwrap();
    assert_eq!(overlay.center(), picture.center());
    let click = |name: &'static str, cx: &mut gpui::VisualTestContext| {
        let center = cx.debug_bounds(name).unwrap().center();
        cx.simulate_click(center, gpui::Modifiers::none());
        cx.run_until_parked();
    };
    click("video-play-overlay", cx);
    assert!(cx.debug_bounds("video-play-overlay").is_none());
    click("recording-quieter", cx);
    view.update(cx, |v, _| {
        let state = v.player.as_ref().unwrap().state().unwrap();
        assert!(state.playing());
        assert_eq!(state.volume, 70);
    });
    click("recording-louder", cx);
    click("video-picture", cx);
    assert!(cx.debug_bounds("video-play-overlay").is_some());
    view.update(cx, |v, cx| {
        let mut state = v.player.as_ref().unwrap().state().unwrap();
        assert!(!state.playing());
        assert_eq!(state.volume, 75);
        state.has_audio = false;
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("recording-volume").is_none());
}

#[gpui::test]
fn single_click_loads_a_restored_recording_paused(cx: &mut gpui::TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let path = "research/video.mp4";
    std::fs::write(root.join(path), "video").unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), false, window, cx);
    });
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| {
        ws.click_row_name(
            crate::binder::BinderRef::Research(path.into()),
            1,
            false,
            window,
            cx,
        );
        let Doc::Research(view) = &ws.pane.open.as_ref().unwrap().doc else {
            panic!("video")
        };
        assert!(
            !view
                .read(cx)
                .player
                .as_ref()
                .unwrap()
                .state()
                .unwrap()
                .playing()
        );
    });
}

#[gpui::test]
fn audio_centers_cover_and_controls_and_toggles_live_peaks(cx: &mut gpui::TestAppContext) {
    use gpui::{px, size};
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let path = "research/interview.mp3";
    std::fs::write(root.join(path), "audio").unwrap();
    let view = workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), false, window, cx);
        let Doc::Research(view) = &ws.pane.open.as_ref().unwrap().doc else {
            panic!("audio")
        };
        view.clone()
    });
    view.update(cx, |v, cx| {
        v.fixture_clock(0, cx);
        v.player.as_ref().unwrap().state().unwrap().frame =
            Some((512, 512, vec![255; 512 * 512 * 4]));
        v.tick(cx);
        cx.notify();
    });
    for width in [1600., 700.] {
        cx.simulate_resize(size(px(width), px(800.)));
        cx.run_until_parked();
        let surface = cx.debug_bounds("recording-surface").unwrap();
        let cover = cx.debug_bounds("album-cover").unwrap();
        let play = cx.debug_bounds("recording-space").unwrap();
        assert!((cover.center().x - surface.center().x).abs() <= px(1.));
        assert!((play.center().x - surface.center().x).abs() <= px(1.));
        assert!(
            cover.top() > surface.top() + px(60.),
            "{cover:?} {surface:?}"
        );
        assert!(cx.debug_bounds("video-picture").is_none());
    }
    let play = cx.debug_bounds("recording-space").unwrap();
    assert!(cx.debug_bounds("audio-waveform").is_none());
    for (key, visible) in [
        ("space", true),
        ("visualizer", false),
        ("visualizer", true),
        ("space", false),
    ] {
        view.update_in(cx, |v, w, cx| v.transport(key, w, cx));
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("audio-waveform").is_some(), visible);
        if visible {
            let cover = cx.debug_bounds("album-cover").unwrap();
            let waveform = cx.debug_bounds("audio-waveform").unwrap();
            assert!(cover.bottom() <= waveform.top(), "{cover:?} {waveform:?}");
            assert!(waveform.bottom() <= play.top(), "{waveform:?} {play:?}");
            assert_eq!(cx.debug_bounds("recording-space").unwrap(), play);
        }
    }
}
