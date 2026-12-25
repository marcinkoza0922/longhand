//! Explorer reads the application icon from the executable's resources and
//! folder icons from a hidden desktop.ini in a read-only folder.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;

const ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/folder-longhand.ico"));

fn installed_icon() -> io::Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|dir| PathBuf::from(dir).join("Longhand/folder-longhand.ico"))
        .ok_or_else(|| io::Error::other("LOCALAPPDATA is not set"))
}

pub(super) fn register(_exe: &Path) -> io::Result<()> {
    let path = installed_icon()?;
    fs::create_dir_all(path.parent().expect("under Longhand"))?;
    fs::write(&path, ICON)?;
    println!(
        "Installed {}. Open a project to apply its folder icon.",
        path.display()
    );
    Ok(())
}

pub(super) fn mark(root: &Path) -> io::Result<()> {
    let ini = root.join("desktop.ini");
    let icon = root.join(".longhand-folder.ico");
    if !installed_icon()?.is_file() || ini.try_exists()? || icon.try_exists()? {
        return Ok(());
    }
    // Use a relative path so Explorer still finds the image after a move.
    fs::File::create_new(&icon)?.write_all(ICON)?;
    attrib(&icon, &["+h"])?;
    fs::File::create_new(&ini)?.write_all(&longhand_core::folder_icon::windows_ini())?;
    attrib(&ini, &["+h", "+s"])?;
    attrib(root, &["+r"])
}

fn attrib(path: &Path, flags: &[&str]) -> io::Result<()> {
    let system =
        std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("SystemRoot is not set"))?;
    let status = Command::new(PathBuf::from(system).join("System32/attrib.exe"))
        .args(flags)
        .arg(path)
        .status()?;
    if !status.success() {
        return Err(io::Error::other(format!("attrib failed ({status})")));
    }
    Ok(())
}
