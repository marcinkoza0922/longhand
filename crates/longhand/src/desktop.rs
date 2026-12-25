//! `longhand install-desktop` (`docs/design/import-export/export.md`,
//! "Project archive"): a desktop entry for Longhand, and shared-mime-info
//! types for the `.longhand.zip` archive and a project's `longhand.toml`, so
//! both open in Longhand with a double-click. Linux desktops only; under
//! `$XDG_DATA_HOME` (`~/.local/share`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A project archive.
const ARCHIVE_TYPE: &str = longhand_core::export::archive::MIME_TYPE;
/// A project's `longhand.toml`.
const PROJECT_TYPE: &str = "application/x-longhand-project";

/// `longhand install-desktop`; returns the exit code.
pub fn run(mut args: impl Iterator<Item = OsString>) -> i32 {
    if let Some(arg) = args.next() {
        eprintln!("longhand install-desktop: unexpected argument {arg:?}; usage: longhand install-desktop");
        return 2;
    }
    let Some(data) = data_home() else {
        eprintln!("longhand install-desktop: neither XDG_DATA_HOME nor HOME is set");
        return 1;
    };
    let exe = match std::env::current_exe() {
        Ok(exe) => exe.canonicalize().unwrap_or(exe),
        Err(e) => {
            eprintln!("longhand install-desktop: where is this program? {e}");
            return 1;
        }
    };
    let written = match install(&data, &exe) {
        Ok(written) => written,
        Err(e) => {
            eprintln!("longhand install-desktop: {e}");
            return 1;
        }
    };
    for path in &written {
        println!("Wrote {}", path.display());
    }
    refresh("update-mime-database", &data.join("mime"));
    refresh("update-desktop-database", &data.join("applications"));
    println!("Longhand now opens .longhand.zip archives and longhand.toml files from your file manager.");
    0
}

/// `$XDG_DATA_HOME`, else `~/.local/share`.
pub fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
}

/// Write the desktop entry, the MIME package and the application icon under
/// `data`, for the program at `exe`. Returns the files written.
pub fn install(data: &Path, exe: &Path) -> std::io::Result<Vec<PathBuf>> {
    let entry = data.join("applications/longhand.desktop");
    let mime = data.join("mime/packages/longhand.xml");
    let icon = data.join("icons/hicolor/scalable/apps/longhand.svg");
    let icon_bytes = include_bytes!("../assets/longhand-desktop.svg");
    for (path, bytes) in [
        (&entry, desktop_entry(exe).into_bytes()),
        (&mime, mime_package().into_bytes()),
        (&icon, icon_bytes.to_vec()),
    ] {
        std::fs::create_dir_all(path.parent().expect("has a parent"))?;
        std::fs::write(path, bytes)?;
    }
    Ok(vec![entry, mime, icon])
}

fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Longhand\n\
         GenericName=Novel Writing\n\
         Comment=Write a novel: scenes, chapters and a Codex\n\
         Exec={} %f\n\
         Icon=longhand\n\
         Terminal=false\n\
         Categories=Office;WordProcessor;\n\
         Keywords=novel;writing;manuscript;fiction;\n\
         MimeType={ARCHIVE_TYPE};{PROJECT_TYPE};\n\
         StartupWMClass=longhand\n",
        exec_quote(&exe.to_string_lossy())
    )
}

fn mime_package() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="{ARCHIVE_TYPE}">
    <comment>Longhand project archive</comment>
    <sub-class-of type="application/zip"/>
    <glob pattern="*.longhand.zip"/>
  </mime-type>
  <mime-type type="{PROJECT_TYPE}">
    <comment>Longhand project</comment>
    <sub-class-of type="application/toml"/>
    <glob pattern="longhand.toml" weight="60"/>
  </mime-type>
</mime-info>
"#
    )
}

/// An `Exec=` argument: quoted if it needs to be, as the Desktop Entry
/// specification says, with `%` doubled.
fn exec_quote(arg: &str) -> String {
    let arg = arg.replace('%', "%%");
    let reserved = |c: char| c.is_whitespace() || "\"'\\><~|&;$*?#()`".contains(c);
    if !arg.chars().any(reserved) {
        return arg;
    }
    let mut quoted = String::from("\"");
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    // In a desktop file's string value, a backslash is itself escaped.
    quoted.replace('\\', "\\\\")
}

/// Run a desktop database tool on `dir`, if it's installed.
fn refresh(tool: &str, dir: &Path) {
    match Command::new(tool).arg(dir).status() {
        Ok(status) if status.success() => println!("Ran {tool} {}", dir.display()),
        Ok(status) => eprintln!("longhand install-desktop: {tool} failed ({status})"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            println!("{tool} isn't installed; your desktop picks the changes up when it next looks")
        }
        Err(e) => eprintln!("longhand install-desktop: {tool}: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_entry_and_the_types() {
        let dir = tempfile::tempdir().unwrap();
        let written = install(dir.path(), Path::new("/opt/longhand/bin/longhand")).unwrap();
        assert_eq!(
            written,
            [
                dir.path().join("applications/longhand.desktop"),
                dir.path().join("mime/packages/longhand.xml"),
                dir.path().join("icons/hicolor/scalable/apps/longhand.svg"),
            ]
        );
        let entry = std::fs::read_to_string(&written[0]).unwrap();
        assert!(entry.starts_with("[Desktop Entry]\n"), "{entry}");
        assert!(entry.contains("\nExec=/opt/longhand/bin/longhand %f\n"), "{entry}");
        assert!(entry.contains("\nIcon=longhand\n"), "{entry}");
        assert!(entry.contains("\nMimeType=application/x-longhand;application/x-longhand-project;\n"), "{entry}");
        assert!(entry.contains("\nCategories=Office;"), "{entry}");
        let mime = std::fs::read_to_string(&written[1]).unwrap();
        assert!(mime.contains(r#"<mime-type type="application/x-longhand">"#), "{mime}");
        assert!(mime.contains(r#"<glob pattern="*.longhand.zip"/>"#), "{mime}");
        assert!(mime.contains("<comment>Longhand project archive</comment>"), "{mime}");
        let icon = std::fs::read_to_string(&written[2]).unwrap();
        assert!(icon.contains("<svg "), "{icon}");
        assert!(icon.contains("<path "), "{icon}");

        // Again: the same files, overwritten.
        assert_eq!(install(dir.path(), Path::new("/usr/bin/longhand")).unwrap(), written);
        assert!(std::fs::read_to_string(&written[0]).unwrap().contains("Exec=/usr/bin/longhand %f"));
    }

    #[test]
    fn exec_paths_are_quoted_when_needed() {
        assert_eq!(exec_quote("/usr/bin/longhand"), "/usr/bin/longhand");
        assert_eq!(exec_quote("/home/me/My Apps/longhand"), "\"/home/me/My Apps/longhand\"");
        assert_eq!(exec_quote("/opt/100%/longhand"), "/opt/100%%/longhand");
        assert_eq!(exec_quote("/x/$y z"), "\"/x/\\\\$y z\"");
    }
}
