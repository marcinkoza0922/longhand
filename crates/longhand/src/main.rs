//! Longhand: a desktop application for writing novels.

mod app;
mod assets;
mod bible;
mod binder;
mod commands;
mod config;
mod editor;
mod fuzzy;
mod inspector;
mod keymap;
mod picker;
mod sheet;
mod type_editor;
mod ui_state;
mod workspace;

use std::path::PathBuf;

use gpui_kit::*;

fn main() {
    // `longhand [PROJECT]`: a project folder or its longhand.toml.
    let path = std::env::args_os().nth(1).map(PathBuf::from);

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
