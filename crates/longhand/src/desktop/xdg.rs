//! XDG launcher, MIME associations and themed icons.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::data_home;

// Breeze may fall back to "folder" before looking for "folder-longhand"
// in hicolor. Keep the icon name a single word.
const FOLDER_ICON: &str = "icons/hicolor/scalable/places/longhandfolder.svg";
/// A project archive.
const ARCHIVE_TYPE: &str = longhand_core::export::archive::MIME_TYPE;
/// A project's `longhand.toml`.
const PROJECT_TYPE: &str = "application/x-longhand-project";

pub(super) fn register(exe: &Path) -> std::io::Result<()> {
    let data = data_home()
        .ok_or_else(|| std::io::Error::other("neither XDG_DATA_HOME nor HOME is set"))?;
    let written = install(&data, exe)?;
    for path in &written {
        println!("Wrote {}", path.display());
    }
    refresh("update-mime-database", &data.join("mime"));
    refresh("update-desktop-database", &data.join("applications"));
    let theme = data.join("icons/hicolor");
    if theme.join("icon-theme.cache").is_file() {
        refresh("gtk-update-icon-cache", &theme);
    }
    println!(
        "Longhand now opens .longhand.zip archives and longhand.toml files from your file manager."
    );
    println!("Open a project in Longhand to apply its folder icon.");
    Ok(())
}

/// Write the desktop entry, the MIME package and the icons under
/// `data`, for the program at `exe`. Returns the files written.
fn install(data: &Path, exe: &Path) -> std::io::Result<Vec<PathBuf>> {
    let entry = data.join("applications/longhand.desktop");
    let mime = data.join("mime/packages/longhand.xml");
    let icon = data.join("icons/hicolor/scalable/apps/longhand.svg");
    let folder = data.join(FOLDER_ICON);
    let project = data.join("icons/hicolor/scalable/mimetypes/application-x-longhand-project.svg");
    let archive = data.join("icons/hicolor/scalable/mimetypes/application-x-longhand.svg");
    let icon_bytes = include_bytes!("../../assets/longhand-desktop.svg");
    for (path, bytes) in [
        (&entry, desktop_entry(exe).into_bytes()),
        (&mime, mime_package().into_bytes()),
        (&icon, icon_bytes.to_vec()),
        (
            &folder,
            include_bytes!("../../assets/folder-longhand.svg").to_vec(),
        ),
        (&project, icon_bytes.to_vec()),
        (&archive, icon_bytes.to_vec()),
    ] {
        std::fs::create_dir_all(path.parent().expect("has a parent"))?;
        std::fs::write(path, bytes)?;
    }
    Ok(vec![entry, mime, icon, folder, project, archive])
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
    <icon name="application-x-longhand"/>
    <sub-class-of type="application/zip"/>
    <glob pattern="*.longhand.zip"/>
  </mime-type>
  <mime-type type="{PROJECT_TYPE}">
    <comment>Longhand project</comment>
    <icon name="application-x-longhand-project"/>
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
    let mut command = Command::new(tool);
    if tool == "gtk-update-icon-cache" {
        command.args(["--ignore-theme-index", "--force"]);
    }
    match command.arg(dir).status() {
        Ok(status) if status.success() => println!("Ran {tool} {}", dir.display()),
        Ok(status) => eprintln!("longhand install-desktop: {tool} failed ({status})"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            println!("{tool} isn't installed; your desktop picks the changes up when it next looks")
        }
        Err(e) => eprintln!("longhand install-desktop: {tool}: {e}"),
    }
}

pub(super) fn mark(root: &Path) -> std::io::Result<()> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let Some(data) = data_home() else {
        return Ok(());
    };
    mark_for(root, &data, &desktop)
}

fn mark_for(root: &Path, data: &Path, desktop: &str) -> std::io::Result<()> {
    // The installed icon is the opt-in. In particular, running a checkout
    // before install-desktop mustn't leave broken icon references behind.
    if !data.join(FOLDER_ICON).is_file() {
        return Ok(());
    }
    if desktop
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("KDE"))
    {
        return kde(root);
    }
    gio(&root.canonicalize()?)
}

fn kde(root: &Path) -> std::io::Result<()> {
    use std::io::Write as _;
    let path = root.join(".directory");
    // Dolphin also stores view settings here. Never replace an existing
    // file, even a dangling symlink, or race another opener.
    match std::fs::File::create_new(path) {
        Ok(mut file) => file.write_all(longhand_core::folder_icon::KDE.as_bytes()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

fn gio(root: &Path) -> std::io::Result<()> {
    // Nautilus and other GIO file managers store these settings outside
    // the project. GVfs metadata is optional even where gio is installed.
    let info = Command::new("gio")
        .args([
            "info",
            "-a",
            "metadata::custom-icon,metadata::custom-icon-name",
        ])
        .arg(root)
        .output();
    let Ok(info) = info else { return Ok(()) };
    if info.status.success()
        && !String::from_utf8_lossy(&info.stdout).contains("metadata::custom-icon")
    {
        let result = Command::new("gio")
            .arg("set")
            .arg(root)
            .args(["metadata::custom-icon-name", "longhandfolder"])
            .output()?;
        if !result.status.success() {
            eprintln!(
                "longhand: {}",
                String::from_utf8_lossy(&result.stderr).trim()
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kde_resolves_the_installed_folder_icon_when_available() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        install(&data, Path::new("/bin/longhand")).unwrap();
        let name = longhand_core::folder_icon::KDE
            .lines()
            .find_map(|line| line.strip_prefix("Icon="))
            .unwrap();
        let expected = data.join(FOLDER_ICON);
        assert_eq!(expected.file_stem().unwrap(), name);
        let result = Command::new("kiconfinder6")
            .env("QT_QPA_PLATFORM", "offscreen")
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("XDG_CACHE_HOME", dir.path().join("cache"))
            .env("XDG_DATA_HOME", &data)
            .arg(name)
            .output();
        if matches!(&result, Err(e) if e.kind() == std::io::ErrorKind::NotFound) {
            return;
        }
        let output = result.unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), expected.to_str().unwrap());
    }

    #[test]
    fn kde_marks_only_after_install_and_preserves_existing_settings() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("A renamed project");
        std::fs::create_dir(&root).unwrap();
        let metadata = root.join(".directory");
        let data = dir.path().join("data");
        mark_for(&root, &data, "KDE").unwrap();
        assert!(!metadata.exists());
        install(&data, Path::new("/bin/longhand")).unwrap();
        mark_for(&root, &data, "other:KDE").unwrap();
        assert_eq!(
            std::fs::read_to_string(&metadata).unwrap(),
            "[Desktop Entry]\nIcon=longhandfolder\n"
        );
        let custom = "[Desktop Entry]\nIcon=favorite\n[Dolphin]\nViewMode=2\n";
        std::fs::write(&metadata, custom).unwrap();
        mark_for(&root, &data, "KDE").unwrap();
        assert_eq!(std::fs::read_to_string(&metadata).unwrap(), custom);
    }

    #[cfg(unix)]
    #[test]
    fn kde_never_writes_through_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("elsewhere");
        std::os::unix::fs::symlink(&target, dir.path().join(".directory")).unwrap();
        kde(dir.path()).unwrap();
        assert!(!target.exists());
    }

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
                dir.path().join(FOLDER_ICON),
                dir.path()
                    .join("icons/hicolor/scalable/mimetypes/application-x-longhand-project.svg"),
                dir.path()
                    .join("icons/hicolor/scalable/mimetypes/application-x-longhand.svg"),
            ]
        );
        let entry = std::fs::read_to_string(&written[0]).unwrap();
        assert!(entry.starts_with("[Desktop Entry]\n"), "{entry}");
        assert!(
            entry.contains("\nExec=/opt/longhand/bin/longhand %f\n"),
            "{entry}"
        );
        assert!(entry.contains("\nIcon=longhand\n"), "{entry}");
        assert!(
            entry.contains("\nMimeType=application/x-longhand;application/x-longhand-project;\n"),
            "{entry}"
        );
        assert!(entry.contains("\nCategories=Office;"), "{entry}");
        let mime = std::fs::read_to_string(&written[1]).unwrap();
        assert!(
            mime.contains(r#"<mime-type type="application/x-longhand">"#),
            "{mime}"
        );
        assert!(
            mime.contains(r#"<glob pattern="*.longhand.zip"/>"#),
            "{mime}"
        );
        assert!(
            mime.contains("<comment>Longhand project archive</comment>"),
            "{mime}"
        );
        let icon = std::fs::read_to_string(&written[2]).unwrap();
        assert!(icon.contains("<svg "), "{icon}");
        assert!(icon.contains("<path "), "{icon}");
        assert_ne!(std::fs::read_to_string(&written[3]).unwrap(), icon);
        for name in ["application-x-longhand", "application-x-longhand-project"] {
            assert!(mime.contains(&format!(r#"<icon name="{name}"/>"#)));
            let path = dir
                .path()
                .join(format!("icons/hicolor/scalable/mimetypes/{name}.svg"));
            assert_eq!(std::fs::read_to_string(path).unwrap(), icon);
        }
        let bitmap = crate::desktop::window_icon();
        assert_eq!(bitmap.dimensions(), (128, 128));
        assert_eq!(bitmap.get_pixel(0, 0)[3], 0);
        assert_eq!(bitmap.get_pixel(64, 64)[3], 255);

        // Again: the same files, overwritten.
        assert_eq!(
            install(dir.path(), Path::new("/usr/bin/longhand")).unwrap(),
            written
        );
        assert!(
            std::fs::read_to_string(&written[0])
                .unwrap()
                .contains("Exec=/usr/bin/longhand %f")
        );
    }

    #[test]
    fn exec_paths_are_quoted_when_needed() {
        assert_eq!(exec_quote("/usr/bin/longhand"), "/usr/bin/longhand");
        assert_eq!(
            exec_quote("/home/me/My Apps/longhand"),
            "\"/home/me/My Apps/longhand\""
        );
        assert_eq!(exec_quote("/opt/100%/longhand"), "/opt/100%%/longhand");
        assert_eq!(exec_quote("/x/$y z"), "\"/x/\\\\$y z\"");
    }
}
