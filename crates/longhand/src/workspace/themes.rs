//! Themes from the workspace: "Import theme…" and reporting theme problems
//! in the status bar (`docs/design.md` §8, Themes).

use std::path::PathBuf;

use gpui_kit::*;

use super::Workspace;
use crate::theme::{self, ImportTheme};

impl Workspace {
    /// Ask for a theme file, import it and use it.
    pub(super) fn on_import_theme(&mut self, _: &ImportTheme, window: &mut Window, cx: &mut Context<Self>) {
        let detail = "The path of a Helix (.toml), kitty (.conf) or Ghostty theme file";
        self.prompt(
            "Import theme",
            detail,
            String::new(),
            "Import",
            |this, path, _, cx| {
                let path = expand_home(path.trim());
                if path.as_os_str().is_empty() {
                    return Err("Give the path of a theme file.".into());
                }
                let message = theme::import(&path, cx)?;
                this.report(message.into(), cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    /// Problems loading the writer's themes or with `[theme]`, once.
    pub(super) fn report_theme_problems(&mut self, cx: &mut Context<Self>) {
        let problems = theme::take_problems(cx);
        if let Some(first) = problems.first() {
            let more = if problems.len() > 1 { format!(" (and {} more)", problems.len() - 1) } else { String::new() };
            self.report(format!("{first}{more}").into(), cx);
        }
    }
}

/// `~/x` → `$HOME/x`.
fn expand_home(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(path),
    }
}
