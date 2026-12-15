//! The projects opened last, most recent first, for File › Open Recent and
//! the welcome screen (`docs/design/ui/menus.md#smaller-additions`).
//!
//! Kept in `~/.local/state/longhand/recent.toml` (`$XDG_STATE_HOME`), at most
//! [`MAX`] of them. Folders that are gone are dropped when the list is read
//! and left out when it is shown.

use std::path::{Path, PathBuf};

use gpui_kit::{Action, App, Global, actions};
use serde::{Deserialize, Serialize};

/// How many projects are kept.
pub const MAX: usize = 10;

actions!(
    longhand,
    [
        /// Choose one of the projects opened last, and open it.
        OpenRecent,
    ]
);

/// Open the project in `path` (an item of Open Recent, or of the welcome
/// screen's list). Only from a menu or a click, so it isn't in the palette.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = longhand, no_json)]
pub struct OpenRecentProject {
    pub path: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
struct RecentFile {
    #[serde(default)]
    projects: Vec<PathBuf>,
}

/// The recent projects, and where they are kept (nowhere in tests).
#[derive(Default)]
pub struct RecentProjects {
    file: Option<PathBuf>,
    projects: Vec<PathBuf>,
}

impl Global for RecentProjects {}

impl RecentProjects {
    /// Read the list from `file`, dropping folders that are gone.
    pub fn load(file: Option<PathBuf>) -> Self {
        let projects = file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|text| toml::from_str::<RecentFile>(&text).ok())
            .map(|f| f.projects)
            .unwrap_or_default();
        let mut this = Self { file, projects: Vec::new() };
        for path in projects.into_iter().rev() {
            this.push_front(path);
        }
        this.projects.retain(|p| p.is_dir());
        this
    }

    /// The projects whose folders are still there, most recent first.
    pub fn projects(&self) -> impl Iterator<Item = &Path> {
        self.projects.iter().map(PathBuf::as_path).filter(|p| p.is_dir())
    }

    /// Put `path` first, and write the list down.
    pub fn add(&mut self, path: &Path) {
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        self.push_front(path);
        self.save();
    }

    fn push_front(&mut self, path: PathBuf) {
        self.projects.retain(|p| *p != path);
        self.projects.insert(0, path);
        self.projects.truncate(MAX);
    }

    /// Best effort: failing to remember a project must never bother the writer.
    fn save(&self) {
        let Some(file) = &self.file else { return };
        let Ok(text) = toml::to_string(&RecentFile { projects: self.projects.clone() }) else { return };
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        let tmp = file.with_extension("toml.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            std::fs::rename(&tmp, file).ok();
        }
    }
}

/// Where the list is kept: `recent.toml` in Longhand's state folder.
pub fn default_file() -> Option<PathBuf> {
    crate::ui_state::state_dir().map(|d| d.join("recent.toml"))
}

/// Remember that the project in `root` was opened.
pub fn add(root: &Path, cx: &mut App) {
    if !cx.has_global::<RecentProjects>() {
        cx.set_global(RecentProjects::default());
    }
    cx.global_mut::<RecentProjects>().add(root);
}

/// The recent projects, most recent first.
pub fn list(cx: &App) -> Vec<PathBuf> {
    cx.try_global::<RecentProjects>().map(|r| r.projects().map(Path::to_path_buf).collect()).unwrap_or_default()
}

/// A project's name for a list: its folder's.
pub fn name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// A path as the writer reads it, with `~` for the home folder.
pub fn display_path(path: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home.as_deref().and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX, RecentProjects};

    #[test]
    fn most_recent_first_without_repeats_or_missing_folders() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("state/recent.toml");
        let folder = |name: &str| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(&path).unwrap();
            path.canonicalize().unwrap()
        };
        let (a, b) = (folder("a"), folder("b"));
        let mut recent = RecentProjects::load(Some(file.clone()));
        recent.add(&a);
        recent.add(&b);
        recent.add(&a);
        assert_eq!(recent.projects().collect::<Vec<_>>(), [a.as_path(), b.as_path()]);

        // Kept between runs; a folder that is gone is dropped.
        std::fs::remove_dir(&b).unwrap();
        let reloaded = RecentProjects::load(Some(file));
        assert_eq!(reloaded.projects().collect::<Vec<_>>(), [a.as_path()]);
        assert_eq!(reloaded.projects.len(), 1, "dropped from the list, not only hidden");
    }

    #[test]
    fn at_most_ten() {
        let dir = tempfile::tempdir().unwrap();
        let mut recent = RecentProjects::load(None);
        for i in 0..MAX + 3 {
            let path = dir.path().join(format!("p{i}"));
            std::fs::create_dir(&path).unwrap();
            recent.add(&path);
        }
        let names: Vec<String> = recent.projects().map(super::name).collect();
        assert_eq!(names.len(), MAX);
        assert_eq!(names.first().map(String::as_str), Some("p12"));
        assert_eq!(names.last().map(String::as_str), Some("p3"));
    }
}
