//! Local file manager metadata at the project root. Keep custom settings and
//! same-named research files in archives. Finder stores its image in a resource
//! fork, leaving the data fork empty.

use std::fs;
use std::path::Path;

pub const KDE: &str = "[Desktop Entry]\nIcon=longhandfolder\n";
pub const WINDOWS: &str = "[.ShellClassInfo]\r\nIconFile=.longhand-folder.ico\r\nIconIndex=0\r\n";

pub(crate) fn generated(root: &Path, name: &str) -> bool {
    match name {
        ".directory" => matches_file(&root.join(name), KDE.as_bytes()),
        "desktop.ini" | ".longhand-folder.ico" => {
            matches_file(&root.join("desktop.ini"), &windows_ini())
        }
        "Icon\r" => matches_file(&root.join(name), b""),
        _ => false,
    }
}

pub fn windows_ini() -> Vec<u8> {
    // Explorer reads Unicode desktop.ini files as UTF-16LE with a BOM.
    "\u{feff}"
        .encode_utf16()
        .chain(WINDOWS.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn matches_file(path: &Path, bytes: &[u8]) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|m| m.is_file() && usize::try_from(m.len()) == Ok(bytes.len()))
        && fs::read(path).is_ok_and(|data| data == bytes)
}
