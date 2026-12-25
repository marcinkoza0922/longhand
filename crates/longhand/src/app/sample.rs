//! The sample novel (`docs/design/sample-novel.md`): **Open the sample
//! novel**, on the welcome screen and in the Help menu, opens a copy for the
//! writer to look around in and change, kept in the app's data folder; and
//! a command puts it back as it was.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::manifest::MANIFEST_FILE;
use longhand_core::sample;

use super::{LonghandApp, Screen};

actions!(
    longhand,
    [
        /// Open a novel under way, to look around in and change freely.
        OpenSampleNovel,
        /// Undo every change made to the sample novel.
        ResetSampleNovel,
    ]
);

/// Where the copy is: `~/.local/share/longhand/Harbour.longhand`.
pub(super) fn default_dir() -> Option<PathBuf> {
    Some(longhand_core::filename::project_folder(crate::desktop::data_home()?.join("longhand").join(sample::TITLE)))
}

/// Make a fresh copy at `dir` in place of what is there, which stays until
/// the new one is complete.
fn make(dir: &Path) -> Result<(), String> {
    let gone = |path: &Path| match fs::remove_dir_all(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
        _ => Ok(()),
    };
    let new = dir.with_extension("new");
    gone(&new)?;
    sample::create(&new).map_err(|e| e.to_string())?;
    gone(dir)?;
    fs::rename(&new, dir).map_err(|e| format!("{}: {e}", dir.display()))
}

impl LonghandApp {
    pub(super) fn on_open_sample(&mut self, _: &OpenSampleNovel, window: &mut Window, cx: &mut Context<Self>) {
        match self.sample_dir.clone() {
            Some(dir) if dir.join(MANIFEST_FILE).is_file() => self.open_path(&dir, window, cx),
            Some(dir) => self.make_sample(&dir, window, cx),
            None => self.show_error("There is no folder to keep the sample novel in: HOME isn't set".into(), cx),
        }
    }

    pub(super) fn on_reset_sample(&mut self, _: &ResetSampleNovel, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = self.sample_dir.clone().filter(|dir| dir.exists()) else {
            // Nothing was changed yet: a new one is as it was.
            return self.on_open_sample(&OpenSampleNovel, window, cx);
        };
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, dir) = (this.clone(), dir.clone());
            alert
                .confirm()
                .title("Reset the sample novel?")
                .description("This permanently deletes all changes and history in the sample novel. Your other projects are unaffected.")
                .ok_text("Reset sample novel")
                .on_ok(move |_, window, cx| {
                    let reset = this.update(cx, |this, cx| {
                        this.close_sample(&dir, window, cx);
                        this.make_sample(&dir, window, cx);
                    });
                    reset.ok(); // gone with its window
                    true
                })
        });
    }

    /// Leave the copy at `dir`, if it is open, without asking about edits
    /// that are to go anyway.
    fn close_sample(&mut self, dir: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Workspace(workspace) = &self.screen else { return };
        // The project has the folder's real path.
        let same = dir.canonicalize().is_ok_and(|dir| workspace.read(cx).root().canonicalize().is_ok_and(|root| root == dir));
        if same {
            self.leave_project(window, cx);
        }
    }

    fn make_sample(&mut self, dir: &Path, window: &mut Window, cx: &mut Context<Self>) {
        match make(dir) {
            Ok(()) => self.open_path(dir, window, cx),
            Err(e) => self.show_error(format!("Couldn't make the sample novel: {e}"), cx),
        }
    }
}

#[cfg(test)]
mod tests;
