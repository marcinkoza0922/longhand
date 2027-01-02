//! Longhand: a desktop application for writing novels.

// Tests may slice strings, cast with `as` and match with `_`: a panic or a
// wrong value there is a failed test. Non-test code is still checked, in the
// build without `cfg(test)`. (clippy.toml exempts tests from the rest.)
#![cfg_attr(
    test,
    allow(
        clippy::string_slice,
        clippy::as_conversions,
        clippy::wildcard_enum_match_arm,
        reason = "a panic or a wrong value in a test is a failed test"
    )
)]

mod about;
mod app;
mod arrival;
mod assets;
mod choice_button;
mod choice_select;
pub mod color_picker;
mod codex;
mod collation;
mod bottom_panel;
mod binder;
mod commands;
mod config;
mod create;
mod date_panel;
mod desktop;
mod env_keys;
mod disclosure;
mod editor;
mod empty_state;
mod export;
mod font_picker;
mod fuzzy;
#[cfg(all(test, target_os = "linux"))]
mod headless;
mod history_view;
#[cfg(all(test, target_os = "linux"))]
mod perf_bench;
mod import;
mod inspector;
mod keymap;
mod keys;
mod large_files;
mod launcher;
mod manual;
mod manuscript;
mod navigation;
mod menus;
mod metadata_feedback;
mod page;
mod picker;
mod playback;
mod pdf_worker;
mod progress;
mod recent_projects;
mod research_dialog;
mod reorder_motion;
mod scene_title;
mod search_panel;
mod settings;
mod sheet;
mod story;
mod theme;
mod type_editor;
mod ui_state;
mod view_switcher;
mod window_state;
#[cfg(test)]
mod wording;
mod workspace;
mod zoom;

use std::path::PathBuf;

use gpui_kit::*;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    #[cfg(target_os = "linux")]
    if first.as_deref() == Some(std::ffi::OsStr::new("--recording-source")) {
        playback::source_worker();
        return;
    }
    if first.as_deref() == Some(std::ffi::OsStr::new("--pdf-worker")) {
        pdf_worker::run();
        return;
    }
    if first.as_deref() == Some(std::ffi::OsStr::new("--pdfium-licenses")) {
        pdf_worker::licenses();
        return;
    }
    // `longhand mcp [--project PATH]`: the MCP server, headless.
    if first.as_deref() == Some(std::ffi::OsStr::new("mcp")) {
        std::process::exit(run_mcp(args));
    }
    // `longhand install-desktop`: the desktop entry and the archive's MIME type.
    if first.as_deref() == Some(std::ffi::OsStr::new("install-desktop")) {
        std::process::exit(desktop::run(args));
    }
    // `longhand [PROJECT]`: a project folder or its longhand.toml, or a
    // `.longhand.zip` archive to unpack.
    // An explicit path needs no settings. Read it concurrently with
    // platform startup, font discovery, and keymap and theme setup.
    let requested = first.map(PathBuf::from).map(app::Startup::for_path);

    application().with_assets(assets::Assets).run(move |cx| {
        init(cx);
        app::init(cx);

        let startup = requested.unwrap_or_else(|| app::Startup::begin(None, cx));
        let options = WindowOptions {
            window_bounds: Some(window_state::initial_bounds(cx)),
            titlebar: Some(TitlebarOptions { title: Some("Longhand".into()), ..Default::default() }),
            app_id: Some("longhand".into()),
            icon: Some(desktop::window_icon().into()),
            window_min_size: Some(size(px(640.), px(400.))),
            ..Default::default()
        };
        open_window(options, cx, move |window, cx| {
            cx.new(|cx| app::LonghandApp::start(startup, window, cx))
        })
        .detach();
    });
}

/// `longhand mcp [--project PATH]`; returns the exit code.
fn run_mcp(mut args: impl Iterator<Item = std::ffi::OsString>) -> i32 {
    let mut project = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--project") => match args.next() {
                Some(path) => project = Some(PathBuf::from(path)),
                None => {
                    eprintln!("longhand mcp: --project needs a path");
                    return 2;
                }
            },
            _ => {
                eprintln!("longhand mcp: unexpected argument {arg:?}; usage: longhand mcp [--project PATH]");
                return 2;
            }
        }
    }
    match longhand_mcp::main(project) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("longhand mcp: {e:#}");
            1
        }
    }
}
