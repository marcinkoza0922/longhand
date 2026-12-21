//! Discover local programs and desktop registrations without starting any of them.

use std::collections::HashMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::Preferences;

pub(crate) struct Programs {
    path: OsString,
    paths: HashMap<String, PathBuf>,
    pub(super) schemes: Vec<String>,
    pub(super) claude_desktop: bool,
}

impl Programs {
    pub fn discover(prefs: &Preferences) -> Self {
        let mut dirs = env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .filter(|dir| dir.is_absolute())
            .collect::<Vec<_>>();
        if let Some(home) = env::home_dir() {
            dirs.extend([".local/bin", ".cargo/bin", ".npm-global/bin", "bin"].map(|name| home.join(name)));
        }
        if let Ok(exe) = env::current_exe()
            && let Some(dir) = exe.parent()
            && !dirs.iter().any(|p| executable(&p.join("longhand")))
        {
            dirs.push(dir.to_owned());
        }
        let paths = prefs
            .paths
            .iter()
            .filter_map(|line| line.split_once('='))
            .map(|(name, path)| (name.trim().to_owned(), PathBuf::from(path.trim())))
            .collect();
        let mut programs = Self {
            path: env::join_paths(dirs).unwrap_or_default(),
            paths,
            schemes: Vec::new(),
            claude_desktop: false,
        };
        programs.claude_desktop = programs.resolve("claude-desktop").is_ok();
        if let Some(home) = env::home_dir() {
            let config = env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
            programs.registrations(&config.join("mimeapps.list"));
            let data = env::var_os("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from);
            programs.applications(&data);
        }
        for path in
            env::split_paths(&env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into()))
        {
            programs.applications(&path);
        }
        programs
    }

    fn applications(&mut self, dir: &Path) {
        let apps = dir.join("applications");
        self.claude_desktop |= ["claude.desktop", "claude-desktop.desktop", "Claude.desktop"]
            .iter()
            .any(|name| apps.join(name).is_file());
        self.registrations(&apps.join("mimeapps.list"));
        self.registrations(&apps.join("mimeinfo.cache"));
    }

    fn registrations(&mut self, file: &Path) {
        if !file.is_absolute() {
            return;
        }
        if let Ok(text) = fs::read_to_string(file) {
            let mut removed = false;
            for line in text.lines().map(str::trim) {
                if line.starts_with('[') {
                    removed = line == "[Removed Associations]";
                }
                if !removed
                    && let Some((scheme, apps)) = line.strip_prefix("x-scheme-handler/").and_then(|s| s.split_once('='))
                    && !apps.trim().is_empty()
                {
                    self.schemes.push(scheme.to_owned());
                }
            }
        }
    }

    pub fn handles(&self, scheme: &str) -> bool {
        self.schemes.iter().any(|registered| registered == scheme)
    }

    pub fn path(&self) -> &OsStr {
        &self.path
    }

    pub fn resolve(&self, name: &str) -> Result<PathBuf, String> {
        if name.is_empty() {
            return Err("Choose a program in Settings › Agents.".into());
        }
        let path = self.paths.get(name).map_or_else(|| Path::new(name), PathBuf::as_path);
        if !self.paths.contains_key(name) && path.file_name() == Some(path.as_os_str()) {
            if let Some(found) = env::split_paths(&self.path)
                .filter(|dir| dir.is_absolute())
                .map(|dir| dir.join(name))
                .find(|path| executable(path))
            {
                return Ok(found);
            }
        } else if path.is_absolute() && executable(path) {
            return Ok(path.to_owned());
        }
        Err(format!(
            "Couldn’t find {name}. Check the program path in Settings › Agents."
        ))
    }

    pub fn terminal(&self, configured: Option<&str>, root: &Path) -> Result<Command, String> {
        let (name, path) = if let Some(name) = configured {
            (name, self.resolve(name)?)
        } else {
            [
                "xdg-terminal-exec",
                "konsole",
                "gnome-terminal",
                "kitty",
                "alacritty",
                "ghostty",
                "wezterm",
                "xterm",
            ]
            .into_iter()
            .find_map(|name| self.resolve(name).ok().map(|path| (name, path)))
            .ok_or("No supported terminal found. Choose a terminal in Settings › Agents.")?
        };
        let mut command = Command::new(path);
        match name {
            "xdg-terminal-exec" | "ghostty" => {
                let xdg = name == "xdg-terminal-exec";
                let mut dir = OsString::from(if xdg { "--dir=" } else { "--working-directory=" });
                dir.push(root);
                command.arg(dir).arg(if xdg { "--" } else { "-e" });
            }
            "konsole" => {
                command.arg("--workdir").arg(root).arg("-e");
            }
            "gnome-terminal" => {
                command.arg("--working-directory").arg(root).arg("--");
            }
            "kitty" => {
                command.arg("--directory").arg(root);
            }
            "alacritty" => {
                command.arg("--working-directory").arg(root).arg("-e");
            }
            "wezterm" => {
                command.args(["start", "--cwd"]).arg(root).arg("--");
            }
            "xterm" => {
                command.arg("-e");
            }
            _ => return Err(format!("Unknown terminal {name}. Check Settings › Agents.")),
        }
        Ok(command)
    }
}

fn executable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else { return false };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if meta.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    meta.is_file()
}
