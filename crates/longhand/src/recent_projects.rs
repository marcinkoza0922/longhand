//! The projects opened last, most recent first, for File › Open Recent and
//! the welcome screen (`docs/design/ui/menus.md#smaller-additions`).
//!
//! Kept in `~/.local/state/longhand/recent.toml` (`$XDG_STATE_HOME`), at most
//! [`MAX`] of them, each with what the welcome screen says about it: its
//! title, its words and when it was open last. Folders that are gone are
//! dropped when the list is read and left out when it is shown.

use std::path::{Path, PathBuf};

use gpui_kit::{Action, App, Global, actions};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use longhand_core::Project;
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

/// A project opened lately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    pub path: PathBuf,
    /// The novel's title, as it was last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The manuscript's words, as they were last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<usize>,
    /// When it was open last, as RFC 3339 ([`Self::opened`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opened: Option<String>,
}

impl Recent {
    fn new(path: PathBuf) -> Self {
        Self { path, title: None, words: None, opened: None }
    }

    fn from_project(project: &Project, now: Timestamp) -> Self {
        Self {
            path: project.root().canonicalize().unwrap_or_else(|_| project.root().to_path_buf()),
            title: Some(project.title().to_owned()),
            words: Some(project.manuscript_word_count()),
            opened: Some(now.to_string()),
        }
    }

    /// When it was open last, if that is known.
    pub fn opened(&self) -> Option<Timestamp> {
        self.opened.as_ref()?.parse().ok()
    }

    /// The novel's title, or its folder's name.
    pub fn name(&self) -> String {
        self.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| name(&self.path))
    }
}

#[derive(Default, Serialize, Deserialize)]
struct RecentFile {
    /// Only paths: the list as it was written before it said more.
    #[serde(default, skip_serializing)]
    projects: Vec<PathBuf>,
    #[serde(default)]
    project: Vec<Recent>,
}

/// The recent projects, and where they are kept (nowhere in tests).
#[derive(Default)]
pub struct RecentProjects {
    file: Option<PathBuf>,
    projects: Vec<Recent>,
}

impl Global for RecentProjects {}

impl RecentProjects {
    /// Read the list from `file`, dropping folders that are gone.
    pub fn load(file: Option<PathBuf>) -> Self {
        let saved = file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|text| toml::from_str::<RecentFile>(&text).ok())
            .unwrap_or_default();
        let mut this = Self { file, projects: Vec::new() };
        for recent in saved.project.into_iter().chain(saved.projects.into_iter().map(Recent::new)).rev() {
            this.push_front(recent);
        }
        this.projects.retain(|p| p.path.is_dir());
        this
    }

    /// The projects whose folders are still there, most recent first.
    pub fn projects(&self) -> impl Iterator<Item = &Recent> {
        self.projects.iter().filter(|p| p.path.is_dir())
    }

    /// Put `path` first, and write the list down.
    #[cfg(test)]
    pub fn add(&mut self, path: &Path) {
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let known = self.projects.iter().find(|p| p.path == path).cloned();
        self.push_front(known.unwrap_or_else(|| Recent::new(path)));
        self.save();
    }

    /// Note what a project on the list is like now, open at `now`.
    fn note(&mut self, project: &Project, now: Timestamp) {
        let updated = Recent::from_project(project, now);
        let Some(recent) = self.projects.iter_mut().find(|p| p.path == updated.path) else { return };
        *recent = updated;
        self.save();
    }

    fn push_front(&mut self, recent: Recent) {
        self.projects.retain(|p| p.path != recent.path);
        self.projects.insert(0, recent);
        self.projects.truncate(MAX);
    }

    /// Best effort: failing to remember a project must never bother the writer.
    fn save(&self) {
        let Some(file) = &self.file else { return };
        let Ok(text) = toml::to_string(&RecentFile { projects: Vec::new(), project: self.projects.clone() }) else { return };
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

/// Remember the project and its details in a single write.
pub fn opened(project: &Project, cx: &mut App) {
    if !cx.has_global::<RecentProjects>() {
        cx.set_global(RecentProjects::default());
    }
    let recent = cx.global_mut::<RecentProjects>();
    recent.push_front(Recent::from_project(project, Timestamp::now()));
    recent.save();
}

/// Seed a recent folder without opening a project.
#[cfg(test)]
pub fn add(root: &Path, cx: &mut App) {
    if !cx.has_global::<RecentProjects>() {
        cx.set_global(RecentProjects::default());
    }
    cx.global_mut::<RecentProjects>().add(root);
}

/// Update the details on close if the project is still in the list.
pub fn note(project: &Project, cx: &mut App) {
    if cx.has_global::<RecentProjects>() {
        cx.global_mut::<RecentProjects>().note(project, Timestamp::now());
    }
}

/// Forget every recent project. The projects themselves stay.
pub fn clear(cx: &mut App) {
    if cx.has_global::<RecentProjects>() {
        let recent = cx.global_mut::<RecentProjects>();
        recent.projects.clear();
        recent.save();
    }
}

/// The recent projects, most recent first.
pub fn entries(cx: &App) -> Vec<Recent> {
    cx.try_global::<RecentProjects>().map(|r| r.projects().cloned().collect()).unwrap_or_default()
}

/// The recent projects' folders, most recent first.
pub fn list(cx: &App) -> Vec<PathBuf> {
    entries(cx).into_iter().map(|recent| recent.path).collect()
}

/// When something was, seen from `now`, as the writer would say it: "today",
/// "3 days ago", then the date.
pub fn when(then: Timestamp, now: Timestamp, tz: &TimeZone) -> String {
    let (then, now) = (tz.to_datetime(then).date(), tz.to_datetime(now).date());
    match now.duration_since(then).as_hours() / 24 {
        ..=0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        days @ 2..=6 => format!("{days} days ago"),
        _ => then.strftime("%-d %B %Y").to_string(),
    }
}

/// A project's name where its title isn't known: its folder's.
fn name(path: &Path) -> String {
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
    use jiff::Timestamp;
    use jiff::tz::TimeZone;
    use longhand_core::Project;

    use super::{MAX, RecentProjects, when};

    fn paths(recent: &RecentProjects) -> Vec<&std::path::Path> {
        recent.projects().map(|p| p.path.as_path()).collect()
    }

    #[test]
    fn keeps_what_a_project_was_like_last() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("recent.toml");
        let project = Project::create(dir.path().join("harbour"), "The Harbour").unwrap();
        let now: Timestamp = "2026-12-15T10:00:00Z".parse().unwrap();
        let mut recent = RecentProjects::load(Some(file.clone()));
        recent.note(&project, now);
        assert!(recent.projects.is_empty(), "only what is on the list");
        recent.add(project.root());
        assert_eq!(recent.projects[0].name(), "harbour", "the folder's name until the title is known");
        recent.note(&project, now);
        // Opening it again keeps what is known.
        recent.add(project.root());

        let reloaded = RecentProjects::load(Some(file));
        let entry = &reloaded.projects[0];
        assert_eq!((entry.name().as_str(), entry.words, entry.opened()), ("The Harbour", Some(0), Some(now)));
    }

    #[test]
    fn reads_the_list_of_paths_it_wrote_before() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("recent.toml");
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        std::fs::write(&file, format!("projects = [{a:?}, {b:?}]\n")).unwrap();
        let recent = RecentProjects::load(Some(file));
        assert_eq!(paths(&recent), [a.as_path(), b.as_path()]);
    }

    #[test]
    fn says_when_as_a_writer_would() {
        let now: Timestamp = "2026-12-15T10:00:00Z".parse().unwrap();
        let said = |then: &str| when(then.parse().unwrap(), now, &TimeZone::UTC);
        assert_eq!(said("2026-12-15T00:10:00Z"), "today");
        assert_eq!(said("2026-12-14T23:50:00Z"), "yesterday", "by the calendar, not by hours");
        assert_eq!(said("2026-12-12T12:00:00Z"), "3 days ago");
        assert_eq!(said("2026-12-01T12:00:00Z"), "1 December 2026");
        assert_eq!(said("2026-12-16T12:00:00Z"), "today", "a clock set back");
    }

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
        assert_eq!(paths(&recent), [a.as_path(), b.as_path()]);

        // Kept between runs; a folder that is gone is dropped.
        std::fs::remove_dir(&b).unwrap();
        let reloaded = RecentProjects::load(Some(file));
        assert_eq!(paths(&reloaded), [a.as_path()]);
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
        let names: Vec<String> = recent.projects().map(super::Recent::name).collect();
        assert_eq!(names.len(), MAX);
        assert_eq!(names.first().map(String::as_str), Some("p12"));
        assert_eq!(names.last().map(String::as_str), Some("p3"));
    }
}
