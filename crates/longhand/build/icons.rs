//! Render the desktop SVGs at build time for platforms that need bitmap icons.

use std::path::Path;

use image::codecs::ico::{IcoEncoder, IcoFrame};
use resvg::{tiny_skia, usvg};

pub(super) fn generate(out: &Path) {
    let target = std::env::var("CARGO_CFG_TARGET_OS").expect("set by cargo");
    let app = load("longhand-desktop");
    // An uncompressed 128px icon fits comfortably in an X11 property request.
    std::fs::write(out.join("longhand.png"), png(&app, 128)).expect("window icon");
    if target == "windows" {
        let icon = out.join("longhand.ico");
        ico(&app, &icon);
        ico(&load("folder-longhand"), &out.join("folder-longhand.ico"));
        let resource = out.join("longhand.rc");
        let path = icon.to_string_lossy().replace('\\', "/");
        std::fs::write(&resource, format!("1 ICON \"{path}\"\n")).expect("icon resource");
        embed_resource::compile(resource, embed_resource::NONE)
            .manifest_required()
            .expect("Windows icon");
    } else if target == "macos" {
        std::fs::write(
            out.join("folder-longhand.png"),
            png(&load("folder-longhand"), 512),
        )
        .expect("folder icon");
        std::fs::write(out.join("longhand-512.png"), png(&app, 512)).expect("application icon");
    }
}

fn load(name: &str) -> usvg::Tree {
    let path = format!("assets/{name}.svg");
    println!("cargo:rerun-if-changed={path}");
    let bytes = std::fs::read(path).expect("bundled SVG");
    usvg::Tree::from_data(&bytes, &usvg::Options::default()).expect("valid icon")
}

fn png(tree: &usvg::Tree, size: u16) -> Vec<u8> {
    let scale = f32::from(size) / tree.size().width();
    let mut pixmap = tiny_skia::Pixmap::new(size.into(), size.into()).expect("nonempty icon");
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().expect("PNG icon")
}

fn ico(tree: &usvg::Tree, path: &Path) {
    let frames = [16, 24, 32, 48, 64, 128, 256].map(|size| {
        IcoFrame::with_encoded(
            png(tree, size),
            size.into(),
            size.into(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("valid icon size")
    });
    let file = std::fs::File::create(path).expect("create icon");
    IcoEncoder::new(file)
        .encode_images(&frames)
        .expect("ICO icon");
}
