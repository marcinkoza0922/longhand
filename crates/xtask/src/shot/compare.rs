//! Exact headless comparisons. Keep each launch and its diagnostics in a fresh directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use image::{Rgba, RgbaImage};
use serde_json::json;

use super::ShotArgs;
use crate::{Result, workspace_root};

const DATE: &str = "2026-12-30T12:00:00Z";
const SCENE: &str = "scene:untitled-scene";
const RENDERER: &str = "Linux GPUI headless (Mesa Lavapipe)";
const CASES: &[(&str, &str)] = &[
    ("welcome", "welcome"),
    ("scene", SCENE),
    ("corkboard", "manuscript:corkboard"),
    ("outline", "manuscript:outline"),
    ("issues", "view:issues"),
    ("narrow", SCENE),
    ("dark", SCENE),
];

pub(super) fn fixture(dir: &Path) -> Result<PathBuf> {
    let project = longhand_core::sample::create_with_problems_at(dir, DATE.parse()?, &jiff::tz::TimeZone::UTC)?;
    Ok(project.root().canonicalize()?)
}

pub(super) fn lavapipe() -> Result<PathBuf> {
    let path = if let Some(path) = std::env::var_os("LONGHAND_LAVAPIPE_ICD") {
        PathBuf::from(path)
    } else {
        let arch = match std::env::consts::ARCH {
            "x86" => "i686",
            "arm" => "armv7l",
            other => other,
        };
        let names = [format!("lvp_icd.{arch}.json"), "lvp_icd.json".to_owned()];
        let dirs = ["/usr/share", "/usr/local/share", "/etc"];
        names.iter()
            .flat_map(|name| dirs.iter().map(move |dir| Path::new(dir).join("vulkan/icd.d").join(name)))
            .find(|path| path.is_file())
            .ok_or("Mesa Lavapipe missing. Install Mesa Vulkan drivers or set LONGHAND_LAVAPIPE_ICD to the Lavapipe manifest path")?
    };
    let contents = fs::read_to_string(&path)
        .map_err(|error| format!("Cannot read Lavapipe manifest {}: {error}", path.display()))?;
    let manifest: serde_json::Value = serde_json::from_str(&contents)?;
    let library = manifest.pointer("/ICD/library_path").and_then(serde_json::Value::as_str);
    if !library.is_some_and(|lib| lib.contains("libvulkan_lvp.so")) {
        return Err(format!("{} does not name the Mesa Lavapipe driver", path.display()).into());
    }
    Ok(path.canonicalize()?)
}

pub(crate) fn run(args: &[String]) -> Result<()> {
    if !cfg!(target_os = "linux") {
        return Err("shot compare requires the Linux headless renderer".into());
    }
    let mut names = args.iter().skip(1).peekable();
    let update = names.peek().is_some_and(|arg| arg.as_str() == "--update");
    if update && (names.next().is_none() || names.peek().is_none() || std::env::var_os("CI").is_some()) {
        return Err("reference updates require named cases and a local run".into());
    }
    let names: Vec<_> = names.collect();
    for name in &names {
        if !CASES.iter().any(|(case, _)| case == name) {
            return Err(format!("unknown case {name}, choose from {CASES:?}").into());
        }
    }
    let out = tempfile::tempdir()?.keep();
    eprintln!("Comparison artifacts in {}", out.display());
    let binary = super::headless::binary()?;
    let mut failed = 0;
    for &(name, item) in CASES {
        if !names.is_empty() && !names.iter().any(|arg| arg.as_str() == name) {
            continue;
        }
        let dir = out.join(name);
        fs::create_dir(&dir)?;
        let command = format!("cargo xtask shot compare {name}");
        fs::write(dir.join("reproduce.txt"), &command)?;
        if let Err(error) = compare(name, item, &dir, update, &binary) {
            eprintln!("{command} failed. {error}");
            failed += 1;
        }
    }
    if failed > 0 {
        return Err(format!("{failed} comparisons failed").into());
    }
    Ok(())
}

fn compare(name: &str, item: &str, dir: &Path, update: bool, binary: &Path) -> Result<()> {
    let reference = workspace_root().join("crates/xtask/visual").join(name);
    let png = reference.with_extension("png");
    let settings = reference.with_extension("json");
    let mut args = ShotArgs::parse(&[item.to_owned()])?;
    args.compare = true;
    args.binary = Some(binary.to_owned());
    args.size = if name == "narrow" { (900, 800) } else { (1280, 800) };
    if name == "narrow" {
        args.keys = Some("ctrl-1".into());
    }
    let theme = if name == "dark" { "Longhand Dark" } else { "Longhand Light" };
    args.themes.push(theme.into());
    let sample = Command::new("git").args(["rev-parse", "HEAD:crates/longhand-core/sample"])
        .current_dir(workspace_root()).output()?;
    if !sample.status.success() {
        return Err("cannot identify the Harbour sample revision".into());
    }
    let revision = String::from_utf8(sample.stdout)?;
    let fonts = Command::new("fc-list").args(["--format", "%{file} %{family} %{style}\\n"]).output()?;
    if !fonts.status.success() || fonts.stdout.is_empty() {
        return Err("cannot fingerprint fonts with fc-list".into());
    }
    let mut files: Vec<_> = fonts.stdout.split(|byte| *byte == b'\n').collect();
    files.sort_unstable();
    let metadata = serde_json::to_string_pretty(&json!({
        "fixture": "Harbour", "revision": revision.trim(), "date": DATE, "item": item, "keys": args.keys, "theme": theme,
        "size": args.size, "scale": args.scale, "tick_ms": 20, "wait_ms": args.wait.as_millis(),
        "locale": "C.UTF-8", "timezone": "UTC", "renderer": RENDERER,
        "fonts": blake3::hash(&files.concat()).to_hex().to_string(),
    }))?;
    fs::write(dir.join("actual.json"), &metadata)?;
    if !update {
        if !png.is_file() || !settings.is_file() {
            return Err(format!("missing reference or metadata for {}", png.display()).into());
        }
        fs::copy(&png, dir.join("expected.png"))?;
        fs::copy(&settings, dir.join("expected.json"))?;
        if fs::read_to_string(&settings)? != metadata {
            return Err("incompatible capture settings or environment, compare the JSON files".into());
        }
    }

    let mut first = None;
    for pass in 1..=if update { 10 } else { 1 } {
        let launch = dir.join(pass.to_string());
        args.out = Some(launch.clone());
        super::run(args.clone())?;
        let image = fs::read_dir(&launch)?.filter_map(|entry| entry.ok().map(|e| e.path()))
            .find(|path| path.extension().is_some_and(|ext| ext == "png")).ok_or("missing screenshot")?;
        let actual = image::open(&image)?.into_rgba8();
        if let Some(expected) = &first {
            check(expected, &actual, dir)?;
        } else {
            fs::copy(&image, dir.join("actual.png"))?;
            first = Some(actual);
        }
    }
    if update {
        fs::create_dir_all(reference.parent().ok_or("reference directory")?)?;
        fs::copy(dir.join("actual.png"), &png)?;
        fs::write(settings, metadata)?;
        println!("Review {}", png.display());
    } else {
        let expected = image::open(png)?.into_rgba8();
        check(&expected, &first.ok_or("missing capture")?, dir)?;
        println!("{name} matched");
    }
    Ok(())
}

fn check(expected: &RgbaImage, actual: &RgbaImage, dir: &Path) -> Result<()> {
    if expected.dimensions() != actual.dimensions() {
        return Err(format!("expected {:?}, got {:?}", expected.dimensions(), actual.dimensions()).into());
    }
    let mut diff = actual.clone();
    let mut count = 0;
    let (mut left, mut top, mut right, mut bottom) = (actual.width(), actual.height(), 0, 0);
    for (x, y, pixel) in diff.enumerate_pixels_mut() {
        if pixel != expected.get_pixel(x, y) {
            *pixel = Rgba([255, 0, 120, 255]);
            count += 1;
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
    }
    if count > 0 {
        expected.save(dir.join("expected.png"))?;
        actual.save(dir.join("actual.png"))?;
        diff.save(dir.join("difference.png"))?;
        return Err(format!("{count} changed pixels in ({left}, {top}) through ({right}, {bottom})").into());
    }
    Ok(())
}

#[test]
fn a_single_missing_focus_pixel_fails_with_a_bounding_box() {
    let dir = tempfile::tempdir().unwrap();
    let mut expected = RgbaImage::new(5, 4);
    let actual = expected.clone();
    expected.put_pixel(2, 3, Rgba([1, 0, 0, 0]));
    let failure = check(&expected, &actual, dir.path()).unwrap_err().to_string();
    assert!(failure.contains("1 changed pixels in (2, 3) through (2, 3)"));
    for file in ["expected.png", "actual.png", "difference.png"] {
        assert!(dir.path().join(file).is_file());
    }
    check(&actual, &actual, dir.path()).unwrap();
}
