//! Tests for `media/` storage, probing, transcoding and `Book::assets`.

use std::fs;

use image::{ImageBuffer, Rgba};
use tempfile::tempdir;

use super::*;
use crate::manuscript::{Book, BookOptions};
use crate::{Project};

fn make_png(width: u32, height: u32, alpha: u8) -> Vec<u8> {
    let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_fn(width, height, |_, _| Rgba([40, 120, 200, alpha]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn tiny_svg(width: u32, height: u32) -> Vec<u8> {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><rect width="{width}" height="{height}" fill="navy"/></svg>"#
    )
    .into_bytes()
}

#[test]
fn valid_path_checks_media_prefix_and_segments() {
    assert!(valid_path("media/map.png"));
    assert!(valid_path("media/maps/harbour.svg"));
    assert!(!valid_path("research/map.png"));
    assert!(!valid_path("../media/map.png"));
    assert!(!valid_path("media/../secret.png"));
    assert!(!valid_path("/media/map.png"));
    assert!(!valid_path("media/.git/config"));
}

#[test]
fn add_file_copies_dedups_and_promotes_from_research() {
    let project_dir = tempdir().unwrap();
    let external_dir = tempdir().unwrap();
    let src = external_dir.path().join("harbour.png");
    let png = make_png(12, 8, 255);
    fs::write(&src, &png).unwrap();

    // First external import copies into media/ intact.
    let first = add_file(project_dir.path(), &src).unwrap();
    assert_eq!(first, "media/harbour.png");
    assert_eq!(fs::read(project_dir.path().join(&first)).unwrap(), png);
    assert!(src.exists(), "source must be copied, never moved");

    // Second import collides safely with -2 suffix.
    let second = add_file(project_dir.path(), &src).unwrap();
    assert_eq!(second, "media/harbour-2.png");

    // Already inside media/: returns existing path without duplicating.
    let existing = project_dir.path().join(&first);
    let same = add_file(project_dir.path(), &existing).unwrap();
    assert_eq!(same, first);

    // Promote from research/: copies into media/ leaving research untouched.
    let research_file = project_dir.path().join("research/sketch.svg");
    fs::create_dir_all(research_file.parent().unwrap()).unwrap();
    fs::write(&research_file, tiny_svg(100, 50)).unwrap();
    let promoted = add_file(project_dir.path(), &research_file).unwrap();
    assert_eq!(promoted, "media/sketch.svg");
    assert!(research_file.exists());
    assert!(project_dir.path().join(&promoted).exists());
}

#[test]
fn probe_raster_and_svg_metrics() {
    let dir = tempdir().unwrap();
    let png_path = dir.path().join("plate.png");
    fs::write(&png_path, make_png(30, 20, 255)).unwrap();
    let metrics = probe(&png_path).unwrap();
    assert_eq!(metrics.kind, MediaKind::Png);
    assert_eq!((metrics.width, metrics.height), (30, 20));

    let svg_path = dir.path().join("seal.svg");
    fs::write(&svg_path, tiny_svg(64, 32)).unwrap();
    let svg_metrics = probe(&svg_path).unwrap();
    assert_eq!(svg_metrics.kind, MediaKind::Svg);
    assert_eq!((svg_metrics.width, svg_metrics.height), (64, 32));
}

#[test]
fn transcode_for_targets() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("img.png");
    let png = make_png(16, 16, 255);
    assert_eq!(for_target(&path, &png, MediaKind::Png, Target::Typst, None).unwrap().kind, MediaKind::Png);
    assert_eq!(for_target(&path, &png, MediaKind::Png, Target::Epub, None).unwrap().kind, MediaKind::Png);
    assert_eq!(for_target(&path, &png, MediaKind::Png, Target::DocxOdt, None).unwrap().kind, MediaKind::Png);

    // SVG stays vector for Typst and EPUB, rasterizes to PNG for DOCX/ODT.
    let svg_path = dir.path().join("seal.svg");
    let svg = tiny_svg(50, 50);
    assert_eq!(for_target(&svg_path, &svg, MediaKind::Svg, Target::Typst, None).unwrap().kind, MediaKind::Svg);
    assert_eq!(for_target(&svg_path, &svg, MediaKind::Svg, Target::Epub, None).unwrap().kind, MediaKind::Svg);
    let raster = for_target(&svg_path, &svg, MediaKind::Svg, Target::DocxOdt, Some(1.0)).unwrap();
    assert_eq!(raster.kind, MediaKind::Png);
    let probed = probe_bytes(&svg_path, &raster.bytes, Some(MediaKind::Png)).unwrap();
    assert_eq!((probed.width, probed.height), (300, 300));
}

#[test]
fn book_collects_assets_and_missing_assets_and_upgrades_format() {
    let dir = tempdir().unwrap();
    let project = Project::create(dir.path(), "Atlas").unwrap();
    let mut project = crate::project::older_format(project);
    let original_format = project.manifest.format;
    assert!(original_format < crate::manifest::IMAGE_FORMAT);

    fs::create_dir_all(dir.path().join("media")).unwrap();
    let png = make_png(10, 10, 255);
    fs::write(dir.path().join("media/harbour.png"), &png).unwrap();

    let chapter = project.new_folder("One", None, None, None).unwrap();
    let scene = project.new_document("Opening", Some(&chapter), None, None, "", |_| {}).unwrap();
    let prose = "![Harbour](media/harbour.png){width=50%}\n\n![Missing](media/gone.png)";
    project.save_document_prose(&scene, prose).unwrap();
    assert_eq!(project.manifest.format, crate::manifest::IMAGE_FORMAT);

    let book = Book::from_project(&project, None, &BookOptions::default()).unwrap();
    assert!(book.assets.contains_key("media/harbour.png"));
    assert_eq!(book.missing_assets, vec!["media/gone.png".to_owned()]);
}
