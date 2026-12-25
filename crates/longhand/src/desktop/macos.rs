//! A per-user application bundle for Finder and the Dock. Finder saves a
//! custom folder icon in the resource fork of a hidden file called Icon CR.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use objc2::AnyThread as _;
use objc2_app_kit::{NSImage, NSWorkspace, NSWorkspaceIconCreationOptions};
use objc2_foundation::{NSData, NSString};

const PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>longhand</string>
<key>CFBundleName</key><string>Longhand</string>
<key>CFBundleIdentifier</key><string>org.longhand.Longhand</string>
<key>CFBundleIconFile</key><string>Longhand.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
"#;

fn contents() -> io::Result<PathBuf> {
    std::env::var_os("HOME")
        .map(|dir| PathBuf::from(dir).join("Applications/Longhand.app/Contents"))
        .ok_or_else(|| io::Error::other("HOME is not set"))
}

pub(super) fn register(exe: &Path) -> io::Result<()> {
    let dir = contents()?;
    let bundle = dir.parent().expect("Contents is inside the bundle");
    let plist = dir.join("Info.plist");
    if bundle.try_exists()? && fs::read_to_string(&plist)? != PLIST {
        return Err(io::Error::other(
            "A different Longhand.app is already installed",
        ));
    }
    let bin = dir.join("MacOS");
    let resources = dir.join("Resources");
    fs::create_dir_all(&bin)?;
    fs::create_dir_all(&resources)?;
    // One 512px PNG inside an icns container. Lengths include the headers.
    let png = include_bytes!(concat!(env!("OUT_DIR"), "/longhand-512.png"));
    let len = u32::try_from(png.len()).expect("512px PNG");
    let mut icns = b"icns".to_vec();
    icns.extend((len + 16).to_be_bytes());
    icns.extend(b"ic09");
    icns.extend((len + 8).to_be_bytes());
    icns.extend(png);
    fs::write(resources.join("Longhand.icns"), icns)?;
    fs::write(plist, PLIST)?;
    let tmp = tempfile::NamedTempFile::new_in(&bin)?;
    fs::copy(exe, tmp.path())?;
    tmp.persist(bin.join("longhand"))?;
    println!(
        "Installed {}. Open a project to apply its folder icon.",
        bundle.display()
    );
    Ok(())
}

pub(super) fn mark(root: &Path) -> io::Result<()> {
    if !contents()?.join("Resources/Longhand.icns").is_file()
        || root.join("Icon\r").symlink_metadata().is_ok()
    {
        return Ok(());
    }
    let path = root.canonicalize()?;
    let Some(path) = path.to_str() else {
        return Ok(());
    };
    let data = NSData::with_bytes(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/folder-longhand.png"
    )));
    let image = NSImage::initWithData(NSImage::alloc(), &data)
        .ok_or_else(|| io::Error::other("Invalid folder icon"))?;
    let options = NSWorkspaceIconCreationOptions::empty();
    if !NSWorkspace::sharedWorkspace().setIcon_forFile_options(
        Some(&image),
        &NSString::from_str(path),
        options,
    ) {
        return Err(io::Error::other("Finder couldn't set the folder icon"));
    }
    Ok(())
}
