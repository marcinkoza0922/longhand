//! Screenshots without a window (`cargo xtask shot`): the app under GPUI's
//! test platform, with the real text system and the real renderer drawing
//! into an image. Nothing shows on the desktop, no compositor is needed, and
//! the pointer works as keys do (`env_keys`), hovering and dragging included.
//!
//! GPUI offers this only with its `test-support` feature, which the app isn't
//! built with, so it is an ignored test that `xtask` runs. Environment
//! variables say what to do: those the app itself reads (`XDG_STATE_HOME`,
//! `LONGHAND_KEYS`, …) and the `LONGHAND_SHOT*` ones below.
//!
//! What only a real window shows isn't here: the title bar, the compositor's
//! scaling, animations (`reduce_motion` is on). `cargo xtask shot --window`
//! opens one.

use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{AnyWindowHandle, AppContext as _, HeadlessAppContext, px, size};
use gpui_wgpu::CosmicTextSystem;

use crate::app::{LonghandApp, WatchFiles};

mod walkthrough;

/// The PNG to write.
const PNG: &str = "LONGHAND_SHOT";
/// The project to open; the welcome screen without one.
const PROJECT: &str = "LONGHAND_SHOT_PROJECT";
/// Seconds the app gets before the shot, on its own clock.
const WAIT: &str = "LONGHAND_SHOT_WAIT";
/// Allow motion for manually timed `--keys` captures.
const MOTION: &str = "LONGHAND_SHOT_MOTION";
/// Set: files are watched, and the app's clock is the real one.
const WATCH: &str = "LONGHAND_SHOT_WATCH";
/// Device pixels per pixel.
const SCALE: &str = "LONGHAND_SHOT_SCALE";
/// The window's size, in pixels.
const WIDTH: &str = "LONGHAND_SHOT_WIDTH";
const HEIGHT: &str = "LONGHAND_SHOT_HEIGHT";

/// The app's clock moves this much at a time, then whatever is due runs.
const TICK: Duration = Duration::from_millis(20);

fn number(name: &str, default: f32) -> f32 {
    env::var(name).map_or(default, |v| v.parse().expect("`cargo xtask shot` sets numbers"))
}

#[test]
#[ignore = "takes a screenshot for `cargo xtask shot`, which sets the environment it reads"]
fn shoot() {
    let png = PathBuf::from(env::var_os(PNG).expect("`cargo xtask shot` sets LONGHAND_SHOT"));
    let (mut cx, window) = launch();
    let wait = Duration::from_secs_f32(number(WAIT, 4.));
    advance(&mut cx, window, wait, env::var_os(WATCH).is_some()).expect("the window is open");
    for (flag, shortcut, directions) in [
        ("LONGHAND_SHOT_BINDER_MOTION", "ctrl-alt-b", ["close", "open"]),
        ("LONGHAND_SHOT_INSPECTOR_MOTION", "ctrl-alt-i", ["close", "open"]),
        ("LONGHAND_SHOT_BOTTOM_MOTION", "ctrl-alt-j", ["open", "close"]),
    ] {
        if env::var_os(flag).is_some() {
            panel_frames(&mut cx, window, &png, [shortcut; 2], directions, None).expect("capture panel transitions");
        }
    }
    if let Ok(id) = env::var("LONGHAND_SHOT_PANE_MOTION") {
        panel_frames(&mut cx, window, &png, ["ctrl-enter", "ctrl-w"], ["open", "close"], Some(id))
            .expect("capture pane transitions");
    }
    if let Ok(id) = env::var("LONGHAND_SHOT_BRANCH_MOTION") {
        let expanded = cx.update_window(window, |root, window, cx| {
            let root = root.downcast::<gpui_kit::base::Root>().expect("headless root");
            let app = root.read(cx).view().clone().downcast::<LonghandApp>().expect("Longhand root view");
            let binder = app.read(cx).shot_binder(cx);
            binder.update(cx, |tree, cx| {
                let ix = tree.index_of(&id.into()).expect("visible binder folder");
                tree.set_selected_index(Some(ix), cx);
                tree.focus(window, cx);
                tree.entry(ix).expect("selected folder").is_expanded()
            })
        }).expect("select folder");
        let directions = if expanded { ["close", "open"] } else { ["open", "close"] };
        let keys = if expanded { ["left", "right"] } else { ["right", "left"] };
        panel_frames(&mut cx, window, &png, keys, directions, None).expect("capture branch transitions");
    }
    if env::var_os("LONGHAND_SHOT_RELATED_MOTION").is_some() {
        let expanded = cx.update_window(window, |root, window, cx| {
            let root = root.downcast::<gpui_kit::base::Root>().expect("headless root");
            let app = root.read(cx).view().clone().downcast::<LonghandApp>().expect("Longhand root view");
            let inspector = app.read(cx).shot_inspector(cx);
            inspector.update(cx, |inspector, cx| {
                inspector.focus_group_for_shot("related-material", window, cx)
            })
        }).expect("focus Related Material");
        let directions = if expanded { ["close", "open"] } else { ["open", "close"] };
        panel_frames(&mut cx, window, &png, ["enter"; 2], directions, None).expect("capture Related Material");
    }
    if let Ok(target) = env::var("LONGHAND_SHOT_INSPECTOR_GROUP") {
        let expanded = cx.update_window(window, |root, window, cx| {
            let root = root.downcast::<gpui_kit::base::Root>().expect("headless root");
            let app = root.read(cx).view().clone().downcast::<LonghandApp>().expect("Longhand root view");
            let inspector = app.read(cx).shot_inspector(cx);
            inspector.update(cx, |inspector, cx| inspector.focus_group_for_shot(&target, window, cx))
        }).expect("focus inspector heading");
        let directions = if expanded { ["close", "open"] } else { ["open", "close"] };
        panel_frames(&mut cx, window, &png, ["enter"; 2], directions, None).expect("capture inspector group");
    }
    if env::var_os("LONGHAND_SHOT_SUGGESTING_MOTION").is_some() {
        panel_frames(&mut cx, window, &png, ["suggesting"; 2], ["suggesting", "editing"], None)
            .expect("capture editing mode");
    }
    if let Ok(item) = env::var("LONGHAND_SHOT_EXPECT") {
        cx.update_window(window, |root, window, cx| {
            use gpui::Focusable as _;
            let root = root.downcast::<gpui_kit::base::Root>().expect("headless root");
            let app = root.read(cx).view().clone().downcast::<LonghandApp>().expect("Longhand root view");
            let app = app.read(cx);
            let state = app.walkthrough_state(false, window, cx);
            if item == "welcome" {
                assert_eq!(state["welcome"], true, "expected Welcome");
                return;
            }
            assert_eq!(state["active"], item, "wrong destination");
            let binder = app.shot_binder(cx).read(cx);
            let selected = binder.selected_item().map(|row| row.id.as_ref());
            // Issues has its own button. Harbour's planning views open on Part One.
            let expected = match item.as_str() {
                "view:issues" => None,
                "manuscript:corkboard" | "manuscript:outline" => Some("section:part-one"),
                other => Some(other),
            };
            assert_eq!(selected, expected, "wrong binder selection");
            if env::var_os("LONGHAND_KEYS").is_some() {
                assert!(binder.focus_handle(cx).is_focused(window), "expected keyboard focus in binder");
            }
        }).expect("inspect destination");
    }
    capture(&mut cx, window, &png).expect("save the screenshot");
}

/// Capture the same workspace before and during each toggle on GPUI's test clock.
fn panel_frames(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    png: &std::path::Path,
    shortcuts: [&'static str; 2],
    directions: [&str; 2],
    companion: Option<String>,
) -> anyhow::Result<()> {
    cx.update_window(window, |_, window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    })?;
    capture(cx, window, &png.with_extension("before.png"))?;
    if let Some(id) = companion {
        cx.update_window(window, |root, window, cx| {
            let root = root.downcast::<gpui_kit::base::Root>().expect("headless root");
            let app = root.read(cx).view().clone().downcast::<LonghandApp>().expect("Longhand root view");
            app.read(cx).shot_binder(cx).update(cx, |tree, cx| {
                let ix = tree.index_of(&id.into()).expect("visible companion");
                tree.set_selected_index(Some(ix), cx);
                tree.focus(window, cx);
            });
        })?;
    }
    for (direction, shortcut) in directions.into_iter().zip(shortcuts) {
        cx.update_window(window, |_, window, cx| {
            if shortcut == "suggesting" {
                window.dispatch_action(Box::new(crate::workspace::suggesting::Suggesting), cx);
                return;
            }
            let key = gpui::Keystroke::parse(shortcut).expect("panel shortcut");
            crate::env_keys::Step::Key(key).run(&mut None, window, cx);
        })?;
        for ms in [0, 20, 40, 60, 80, 100, 120, 140, 160] {
            if ms > 0 {
                cx.advance_clock(TICK);
            }
            cx.run_until_parked();
            cx.update_window(window, |_, window, cx| window.simulate_next_frame(cx))?;
            capture(cx, window, &png.with_extension(format!("{direction}-{ms}.png")))?;
        }
    }
    Ok(())
}

fn launch() -> (HeadlessAppContext, AnyWindowHandle) {
    // Match the desktop launch path so a shot also exercises loading
    // concurrently with platform and renderer initialization.
    let requested = env::var_os(PROJECT).map(PathBuf::from).map(crate::app::Startup::for_path);
    let watch = env::var_os(WATCH).is_some();

    // The fallback font is the one the app's own platform uses on Linux.
    let text = Arc::new(CosmicTextSystem::new("IBM Plex Sans"));
    let renderer = gpui_kit::platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(crate::assets::Assets), renderer);
    // Threads outside GPUI (Git, the file watcher) may wake tasks.
    cx.allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init(cx);
        cx.set_reduce_motion(env::var_os(MOTION).is_none());
        if !watch {
            cx.remove_global::<WatchFiles>();
        }
    });
    let startup = requested.unwrap_or_else(|| cx.update(|cx| crate::app::Startup::begin(None, cx)));
    let window = cx
        .open_window(size(px(number(WIDTH, 1280.)), px(number(HEIGHT, 820.))), move |window, cx| {
            let app = cx.new(|cx| LonghandApp::start(startup, window, cx));
            cx.new(|cx| gpui_kit::base::Root::new(app, window, cx))
        })
        .expect("a window to draw in");
    let window = window.into();
    cx.simulate_window_scale_factor_change(window, number(SCALE, 1.));
    cx.update_window(window, |_, window, _| window.activate_window()).expect("the window is open");

    (cx, window)
}

fn advance(cx: &mut HeadlessAppContext, window: AnyWindowHandle, wait: Duration, watch: bool) -> anyhow::Result<()> {
    let mut passed = Duration::ZERO;
    while passed < wait {
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.simulate_next_frame(cx))?;
        if watch {
            std::thread::sleep(TICK);
        }
        cx.advance_clock(TICK);
        passed += TICK;
    }
    cx.run_until_parked();
    Ok(())
}

fn capture(cx: &mut HeadlessAppContext, window: AnyWindowHandle, png: &std::path::Path) -> anyhow::Result<()> {
    cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))?;
    cx.capture_screenshot(window)?.save(png)?;
    Ok(())
}
