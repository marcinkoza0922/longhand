//! `longhand install-desktop` (`docs/design/import-export/export.md`,
//! "Project archive"): a desktop entry for Longhand, and shared-mime-info
//! types for the `.longhand.zip` archive and a project's `longhand.toml`, so
//! both open in Longhand with a double-click on Linux. Native icons on
//! Windows and macOS.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as platform;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod xdg;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use xdg as platform;

/// GPUI sets _NET_WM_ICON on X11. Wayland uses the matching desktop entry.
pub fn window_icon() -> image::RgbaImage {
    image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/longhand.png")))
        .expect("PNG rendered by build.rs")
        .into_rgba8()
}

/// `longhand install-desktop`; returns the exit code.
pub fn run(mut args: impl Iterator<Item = OsString>) -> i32 {
    if let Some(arg) = args.next() {
        eprintln!(
            "longhand install-desktop: unexpected argument {arg:?}; usage: longhand install-desktop"
        );
        return 2;
    }
    let exe = match std::env::current_exe() {
        Ok(exe) => exe.canonicalize().unwrap_or(exe),
        Err(e) => {
            eprintln!("longhand install-desktop: where is this program? {e}");
            return 1;
        }
    };
    match platform::register(&exe) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("longhand install-desktop: {e}");
            1
        }
    }
}

/// `$XDG_DATA_HOME`, else `~/.local/share`.
pub fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
}

/// Run only for a successfully opened GUI project. A read-only project
/// or missing file manager integration must never prevent writing.
pub fn mark_project(root: &Path) {
    if root.join(longhand_core::manifest::MANIFEST_FILE).is_file()
        && let Err(e) = platform::mark(root)
    {
        eprintln!("longhand: folder icon for {}: {e}", root.display());
    }
}
