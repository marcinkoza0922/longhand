//! Tests for adding research files: probing, converting, naming and settings.

use std::fs;
use std::path::{Path, PathBuf};

use image::codecs::gif::GifEncoder;
use image::{Delay, DynamicImage, Frame, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

use super::*;
use crate::manifest::Manifest;

/// A gradient, so a resize or a lossy encoding has something to work on.
fn opaque(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 128]))
}

/// Red, with the left half fully transparent.
fn transparent(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, _| Rgba([255, 0, 0, if x < width / 2 { 0 } else { 255 }]))
}

fn save(dir: &Path, name: &str, image: impl Into<DynamicImage>) -> PathBuf {
    let path = dir.join(name);
    image.into().save(&path).unwrap();
    path
}

fn animated_gif(dir: &Path, frames: u32) -> PathBuf {
    let path = dir.join(format!("anim-{frames}.gif"));
    let file = fs::File::create(&path).unwrap();
    let mut encoder = GifEncoder::new(file);
    let frames = (0..frames).map(|i| {
        let image = RgbaImage::from_pixel(16, 8, Rgba([u8::try_from(i * 60).unwrap(), 0, 0, 255]));
        Frame::from_parts(image, 0, 0, Delay::from_numer_denom_ms(100, 1))
    });
    encoder.encode_frames(frames).unwrap();
    drop(encoder);
    path
}

fn decoded(converted: &Converted) -> DynamicImage {
    image::load_from_memory(&converted.bytes).unwrap()
}

const fn choice(format: Format, max_edge: Option<u32>) -> Choice {
    Choice { format, max_edge }
}

#[test]
fn is_image_by_extension() {
    for name in ["a.png", "a.JPG", "a.jpeg", "a.WebP", "a.gif", "a.bmp", "a.tif", "a.TIFF"] {
        assert!(is_image(Path::new(name)), "{name}");
    }
    for name in ["a.svg", "a.pdf", "a.md", "png", "a"] {
        assert!(!is_image(Path::new(name)), "{name}");
    }
}

#[test]
fn probe_reports_size_alpha_and_animation() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(dir.path(), "opaque.png", opaque(40, 20));
    let info = probe(&path).unwrap();
    assert_eq!((info.width, info.height), (40, 20));
    assert_eq!(info.bytes, fs::metadata(&path).unwrap().len());
    assert!(!info.has_alpha && !info.animated);

    let info = probe(&save(dir.path(), "clear.png", transparent(10, 10))).unwrap();
    assert!(info.has_alpha);

    // An alpha channel that is opaque everywhere isn't transparency.
    let all_opaque = RgbaImage::from_pixel(10, 10, Rgba([1, 2, 3, 255]));
    let info = probe(&save(dir.path(), "channel.png", all_opaque)).unwrap();
    assert!(!info.has_alpha);

    let info = probe(&animated_gif(dir.path(), 3)).unwrap();
    assert!(info.animated);
    assert_eq!((info.width, info.height), (16, 8));
    assert!(!probe(&animated_gif(dir.path(), 1)).unwrap().animated);
}

#[test]
fn probe_refuses_what_is_not_an_image() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.png");
    fs::write(&path, "not an image").unwrap();
    assert!(matches!(probe(&path), Err(Error::Image { .. })));
    assert!(convert(&path, &choice(Format::Webp, None), 85).is_err());
}

#[test]
fn downscale_keeps_aspect_ratio_and_never_scales_up() {
    let dir = tempfile::tempdir().unwrap();
    let wide = save(dir.path(), "wide.png", opaque(400, 200));
    let tall = save(dir.path(), "tall.png", opaque(150, 300));
    let odd = save(dir.path(), "odd.png", opaque(333, 100));

    let c = convert(&wide, &choice(Format::Webp, Some(100)), 85).unwrap();
    assert_eq!((c.width, c.height, c.extension.as_str()), (100, 50, "webp"));
    assert_eq!((decoded(&c).width(), decoded(&c).height()), (100, 50));
    let c = convert(&tall, &choice(Format::Jpeg, Some(100)), 85).unwrap();
    assert_eq!((c.width, c.height, c.extension.as_str()), (50, 100, "jpg"));
    let c = convert(&odd, &choice(Format::Keep, Some(100)), 85).unwrap();
    assert_eq!((c.width, c.height, c.extension.as_str()), (100, 30, "png"));
    assert_eq!(image::guess_format(&c.bytes).unwrap(), ImageFormat::Png);

    // Larger than the image: no scaling up, whatever the format.
    let c = convert(&wide, &choice(Format::Webp, Some(1000)), 85).unwrap();
    assert_eq!((c.width, c.height), (400, 200));
    let c = convert(&wide, &choice(Format::Keep, Some(400)), 85).unwrap();
    assert_eq!(c.bytes, fs::read(&wide).unwrap());
}

#[test]
fn keep_without_downscale_returns_the_original_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(dir.path(), "photo.JPEG", opaque(64, 32));
    let original = fs::read(&path).unwrap();
    for format in [Format::Keep, Format::Jpeg] {
        let c = convert(&path, &choice(format, None), 50).unwrap();
        assert_eq!(c.bytes, original);
        assert_eq!((c.width, c.height, c.extension.as_str()), (64, 32, "JPEG"));
    }
    // Keep with a downscale re-encodes in the original format, same extension.
    let c = convert(&path, &choice(Format::Keep, Some(32)), 85).unwrap();
    assert_eq!(image::guess_format(&c.bytes).unwrap(), ImageFormat::Jpeg);
    assert_eq!((c.width, c.height, c.extension.as_str()), (32, 16, "JPEG"));
}

#[test]
fn webp_keeps_transparency() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(dir.path(), "clear.png", transparent(32, 16));
    let c = convert(&path, &choice(Format::Webp, None), 85).unwrap();
    assert_eq!(image::guess_format(&c.bytes).unwrap(), ImageFormat::WebP);
    let image = decoded(&c).to_rgba8();
    assert_eq!(image.get_pixel(2, 8).0[3], 0);
    assert_eq!(image.get_pixel(30, 8).0[3], 255);

    // An opaque image is encoded without alpha.
    let path = save(dir.path(), "opaque.png", opaque(32, 16));
    let c = convert(&path, &choice(Format::Webp, None), 85).unwrap();
    assert!(!decoded(&c).color().has_alpha());
}

#[test]
fn jpeg_fills_transparency_with_white() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(dir.path(), "clear.png", transparent(32, 16));
    let c = convert(&path, &choice(Format::Jpeg, None), 95).unwrap();
    assert_eq!(image::guess_format(&c.bytes).unwrap(), ImageFormat::Jpeg);
    let image = decoded(&c).to_rgb8();
    let [r, g, b] = image.get_pixel(2, 8).0;
    assert!(r > 245 && g > 245 && b > 245, "{r} {g} {b}");
    let [r, g, b] = image.get_pixel(29, 8).0;
    assert!(r > 230 && g < 30 && b < 30, "{r} {g} {b}");
}

#[test]
fn quality_changes_the_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(dir.path(), "photo.png", opaque(256, 256));
    let low = convert(&path, &choice(Format::Webp, None), 10).unwrap();
    let high = convert(&path, &choice(Format::Webp, None), 100).unwrap();
    assert!(low.bytes.len() < high.bytes.len());
}

#[test]
fn animated_images_are_never_converted() {
    let dir = tempfile::tempdir().unwrap();
    let path = animated_gif(dir.path(), 2);
    let c = convert(&path, &choice(Format::Webp, Some(4)), 85).unwrap();
    assert_eq!(c.bytes, fs::read(&path).unwrap());
    assert_eq!((c.width, c.height, c.extension.as_str()), (16, 8, "gif"));
    // A single-frame GIF is converted like any image.
    let c = convert(&animated_gif(dir.path(), 1), &choice(Format::Webp, None), 85).unwrap();
    assert_eq!(c.extension, "webp");
}

#[test]
fn adding_copies_with_unique_names() {
    let dir = tempfile::tempdir().unwrap();
    let (root, outside) = (dir.path().join("novel"), dir.path().join("downloads"));
    fs::create_dir_all(&outside).unwrap();
    let source = save(&outside, "map.png", opaque(64, 32));
    let original = fs::read(&source).unwrap();

    assert_eq!(add_to_research(&root, &source, None).unwrap(), "research/map.png");
    assert_eq!(add_to_research(&root, &source, None).unwrap(), "research/map-2.png");
    let webp = convert(&source, &choice(Format::Webp, Some(32)), 85).unwrap();
    assert_eq!(add_to_research(&root, &source, Some(&webp)).unwrap(), "research/map.webp");
    assert_eq!(add_to_research(&root, &source, Some(&webp)).unwrap(), "research/map-2.webp");
    assert_eq!(add_to_research(&root, &source, None).unwrap(), "research/map-3.png");

    assert_eq!(fs::read(&source).unwrap(), original, "the original is left as it is");
    assert_eq!(fs::read(root.join("research/map-2.png")).unwrap(), original);
    assert_eq!(fs::read(root.join("research/map.webp")).unwrap(), webp.bytes);

    // Files that aren't images, and names without an extension, are copied too.
    let notes = outside.join("README");
    fs::write(&notes, "notes").unwrap();
    assert_eq!(add_to_research(&root, &notes, None).unwrap(), "research/README");
    assert_eq!(add_to_research(&root, &notes, None).unwrap(), "research/README-2");
    let leftovers: Vec<_> = fs::read_dir(root.join("research"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn adds_at_once_never_share_a_name() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let sources: Vec<PathBuf> = (0..8)
        .map(|n| {
            let folder = dir.path().join(format!("from-{n}"));
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("notes.txt"), format!("copy {n}")).unwrap();
            folder.join("notes.txt")
        })
        .collect();
    let added: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = sources.iter().map(|s| scope.spawn(|| add_to_research(&root, s, None).unwrap())).collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut contents: Vec<String> = added.iter().map(|rel| fs::read_to_string(root.join(rel)).unwrap()).collect();
    contents.sort();
    let expected: Vec<String> = (0..8).map(|n| format!("copy {n}")).collect();
    assert_eq!(contents, expected, "each add kept a file of its own: {added:?}");
}

#[cfg(unix)]
#[test]
fn a_copy_of_a_read_only_file_is_writable() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("scan.pdf");
    fs::write(&source, "pdf").unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o444)).unwrap();
    let rel = add_to_research(&dir.path().join("novel"), &source, None).unwrap();
    let copy = dir.path().join("novel").join(rel);
    assert!(!fs::metadata(copy).unwrap().permissions().readonly());
}

#[test]
fn replace_in_place_with_the_same_extension() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("research")).unwrap();
    let path = save(&root.join("research"), "big.png", opaque(200, 100));
    let smaller = convert(&path, &choice(Format::Keep, Some(50)), 85).unwrap();
    assert_eq!(replace_in_place(root, "research/big.png", &smaller).unwrap(), "research/big.png");
    assert_eq!(probe(&path).unwrap().width, 50);
}

#[test]
fn replace_in_place_with_a_new_extension() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let research = root.join("research");
    fs::create_dir_all(&research).unwrap();
    let path = save(&research, "big.png", opaque(200, 100));
    fs::write(research.join("big.webp"), "taken").unwrap();
    let webp = convert(&path, &choice(Format::Webp, Some(50)), 85).unwrap();
    assert_eq!(replace_in_place(root, "research/big.png", &webp).unwrap(), "research/big-2.webp");
    assert!(!path.exists());
    assert_eq!(fs::read(research.join("big-2.webp")).unwrap(), webp.bytes);
    assert_eq!(fs::read(research.join("big.webp")).unwrap(), b"taken");

    // At the project's root, too.
    let top = save(root, "cover.png", opaque(20, 20));
    let jpeg = convert(&top, &choice(Format::Jpeg, None), 85).unwrap();
    assert_eq!(replace_in_place(root, "cover.png", &jpeg).unwrap(), "cover.jpg");
}

#[test]
fn replace_in_place_stays_inside_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let c = Converted { bytes: vec![1], width: 1, height: 1, extension: "png".into() };
    for rel in ["../x.png", "/tmp/x.png", ""] {
        assert!(matches!(replace_in_place(dir.path(), rel, &c), Err(Error::Invalid(_))), "{rel}");
    }
}

#[test]
fn settings_parse_from_toml() {
    #[derive(serde::Deserialize)]
    struct Config {
        images: ImageSettings,
    }
    let parse = |text: &str| toml::from_str::<Config>(text).map(|c| c.images);

    assert_eq!(parse("[images]").unwrap(), ImageSettings::default());
    assert_eq!(
        ImageSettings::default(),
        ImageSettings { convert: Convert::Ask, downscale: Downscale::Ask, quality: 85 }
    );
    let s = parse("[images]\nconvert = \"webp\"\ndownscale = 1920\nquality = 70").unwrap();
    assert_eq!(s, ImageSettings { convert: Convert::Webp, downscale: Downscale::Max(1920), quality: 70 });
    assert!(!s.asks());
    assert_eq!((s.convert.answer(), s.downscale.answer()), (Some(Format::Webp), Some(Some(1920))));
    let s = parse("[images]\nconvert = \"keep\"\ndownscale = \"keep\"").unwrap();
    assert_eq!((s.convert, s.downscale), (Convert::Keep, Downscale::Keep));
    assert_eq!(s.downscale.answer(), Some(None));
    let s = parse("[images]\nconvert = \"jpeg\"\ndownscale = \"ask\"").unwrap();
    assert_eq!((s.convert, s.downscale), (Convert::Jpeg, Downscale::Ask));
    assert!(s.asks());

    for bad in ["downscale = \"big\"", "downscale = 0", "downscale = -5", "convert = \"png\""] {
        assert!(parse(&format!("[images]\n{bad}")).is_err(), "{bad}");
    }

    // Written back the same way.
    let s = ImageSettings { convert: Convert::Keep, downscale: Downscale::Max(1280), quality: 85 };
    let text = toml::to_string(&s).unwrap();
    assert!(text.contains("convert = \"keep\"") && text.contains("downscale = 1280"), "{text}");
    let s = ImageSettings { downscale: Downscale::Keep, ..s };
    assert!(toml::to_string(&s).unwrap().contains("downscale = \"keep\""));
}

#[test]
fn project_overrides_apply_over_the_app_settings() {
    let app = ImageSettings { convert: Convert::Webp, downscale: Downscale::Ask, quality: 85 };
    assert_eq!(app.with_overrides(&ImageOverrides::default()), app);
    let project = ImageOverrides { downscale: Some(Downscale::Max(1280)), quality: Some(60), ..Default::default() };
    assert_eq!(
        app.with_overrides(&project),
        ImageSettings { convert: Convert::Webp, downscale: Downscale::Max(1280), quality: 60 }
    );
}

#[test]
fn manifest_keeps_image_overrides() {
    let manifest = Manifest::new("Novel");
    let text = toml::to_string(&manifest).unwrap();
    assert!(!text.contains("[images]"), "{text}");

    let text = format!("{text}\n[images]\nconvert = \"jpeg\"\ndownscale = 1920\nfuture = true\n");
    let manifest: Manifest = toml::from_str(&text).unwrap();
    assert_eq!(manifest.images.convert, Some(Convert::Jpeg));
    assert_eq!(manifest.images.downscale, Some(Downscale::Max(1920)));
    assert_eq!(manifest.images.quality, None);
    let again = toml::to_string(&manifest).unwrap();
    assert!(again.contains("[images]") && again.contains("future = true"), "{again}");
    assert!(manifest.extra.is_empty());
}

#[test]
fn nested_add_keeps_names_in_their_folder_and_follows_external_moves() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let mut project = crate::Project::create(&root, "Novel").unwrap();
    let folder = "research/Places/Ports";
    fs::create_dir_all(root.join(folder)).unwrap();
    let original = save(dir.path(), "map.png", opaque(80, 120));
    let converted = convert(&original, &choice(Format::Webp, Some(60)), 80).unwrap();
    let add = || add_in(&root, folder, &original, Some(&converted)).unwrap();
    assert_eq!(add(), "research/Places/Ports/map.webp");
    assert_eq!(add(), "research/Places/Ports/map-2.webp");
    assert!(project.refresh().research);
    assert!(!project.refresh().research);
    fs::rename(root.join(folder), root.join("research/Bays")).unwrap();
    assert!(project.refresh().research);
    let file = "research/Bays/map-2.webp";
    assert!(project.research().contains_key(file));
    let reopened = crate::Project::open(&root).unwrap();
    assert_eq!(reopened.research(), project.research());
    let (w, h, png) = preview(&file_path(&root, file).unwrap()).unwrap();
    assert_eq!((w, h), (40, 60));
    assert_eq!(image::guess_format(&png).unwrap(), ImageFormat::Png);
    assert_eq!(fs::read(root.join(file)).unwrap(), converted.bytes);
    assert!(add_in(&root, folder, &original, None).is_err());
}

#[cfg(unix)]
#[test]
fn research_never_descends_into_a_link_even_after_the_binder_was_built() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let mut project = crate::Project::create(&root, "Novel").unwrap();
    let original = save(dir.path(), "map.png", opaque(80, 120));
    let folder = root.join("research/Ports");
    fs::create_dir_all(&folder).unwrap();
    let file = add_in(&root, "research/Ports", &original, None).unwrap();
    assert!(project.refresh().research);
    fs::rename(&folder, dir.path().join("moved")).unwrap();
    symlink(dir.path(), &folder).unwrap();
    symlink(&original, root.join("research/linked.png")).unwrap();
    assert!(file_path(&root, &file).is_err());
    assert!(file_path(&root, "research/linked.png").is_err());
    assert!(add_in(&root, "research/Ports", &original, None).is_err());
    assert!(project.refresh().research);
    assert!(project.research().is_empty());
    for path in ["research/../map.png", "research//map.png", "research/./map.png", "research/.git/config", "/map.png"] {
        assert!(!valid_path(path));
    }
    fs::rename(root.join("research"), dir.path().join("old")).unwrap();
    symlink(dir.path(), root.join("research")).unwrap();
    assert!(add_to_research(&root, &original, None).is_err());
    assert!(!dir.path().join("map-2.png").exists());
}

#[test]
fn removing_research_deletes_internal_files_and_folders() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let _project = crate::Project::create(&root, "Novel").unwrap();
    let source = save(dir.path(), "map.png", opaque(32, 32));
    let rel = add_to_research(&root, &source, None).unwrap();
    assert!(!is_symlink(&root, &rel));
    assert!(!remove(&root, &rel).unwrap());
    assert!(!root.join(&rel).exists());
    assert!(source.exists(), "original outside the project is untouched");

    let folder = root.join("research/Ports");
    fs::create_dir_all(&folder).unwrap();
    let nested = add_in(&root, "research/Ports", &source, None).unwrap();
    assert!(!remove(&root, "research/Ports").unwrap());
    assert!(!root.join(&nested).exists());
    assert!(!folder.exists());
    assert!(remove(&root, "research/../map.png").is_err());
}

#[cfg(unix)]
#[test]
fn removing_a_research_symlink_keeps_the_external_target() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let _project = crate::Project::create(&root, "Novel").unwrap();
    let outside = save(dir.path(), "external.png", opaque(32, 32));
    fs::create_dir_all(root.join("research")).unwrap();
    let link = root.join("research/linked.png");
    symlink(&outside, &link).unwrap();

    assert!(is_symlink(&root, "research/linked.png"));
    assert!(remove(&root, "research/linked.png").unwrap());
    assert!(!link.exists(), "link is removed from project");
    assert!(outside.exists(), "external target is not deleted");
}

#[test]
fn copied_text_is_an_attachable_reference_in_both_sections() {
    use crate::items::ItemPath;
    let dir = tempfile::tempdir().unwrap();
    let mut project = crate::Project::create(dir.path().join("book"), "Book").unwrap();
    let page = project.create_note(None, "Interview", None).unwrap();
    project.enable_item_links().unwrap();
    let source = dir.path().join("private.TXT");
    fs::write(&source, "private transcript").unwrap();
    let mut paths = Vec::new();
    for folder in ["notes", "research"] {
        let path = copy_reference(project.root(), folder, &source, None).unwrap();
        paths.push(ItemPath::parse(&path).unwrap());
    }
    project.refresh();
    project.attach_files(&page, &paths).unwrap();
    let reopened = crate::Project::open(project.root()).unwrap();
    assert_eq!(reopened.attachments(&page).unwrap().len(), 2);
    for path in paths {
        assert!(reopened.note(&path.note_path().unwrap()).is_none());
        assert_eq!(fs::read_to_string(reopened.root().join(path.project_path())).unwrap(), "private transcript");
    }
}
