//! Longhand: a desktop application for writing novels.

mod app;
mod assets;
mod bible;
mod bottom_panel;
mod binder;
mod commands;
mod config;
mod desktop;
mod editor;
mod export;
mod fuzzy;
mod import;
mod inspector;
mod keymap;
mod keys;
mod manual;
mod picker;
mod progress;
mod sheet;
mod story;
mod theme;
mod type_editor;
mod ui_state;
mod workspace;

use std::path::PathBuf;

use gpui_kit::*;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    // `longhand mcp [--project PATH]`: the MCP server, headless.
    if first.as_deref() == Some(std::ffi::OsStr::new("mcp")) {
        std::process::exit(run_mcp(args));
    }
    // `longhand install-desktop`: the desktop entry and the archive's MIME type.
    if first.as_deref() == Some(std::ffi::OsStr::new("install-desktop")) {
        std::process::exit(desktop::run(args));
    }
    // `longhand [PROJECT]`: a project folder or its longhand.toml, or a
    // `.longhand` archive to unpack.
    let path = first.map(PathBuf::from);

    gpui_kit::application().with_assets(assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        app::init(cx);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1280.), px(820.)), cx)),
            titlebar: Some(TitlebarOptions { title: Some("Longhand".into()), ..Default::default() }),
            app_id: Some("longhand".into()),
            window_min_size: Some(size(px(640.), px(400.))),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| app::LonghandApp::new(path, window, cx))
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
