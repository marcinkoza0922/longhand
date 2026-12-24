//! Settings (`docs/design/ui/settings.md`): the writer's own settings, from
//! `~/.config/longhand/config.toml`, on a page in the editor area (or in
//! place of the welcome screen's content).
//!
//! - [`registry`]: every setting, with its key, page, name, keywords,
//!   control, default and manual section, for each [`registry::Scope`].
//! - [`search`]: ranked fuzzy search over the registry.
//! - [`source`]: reading and writing a settings file ([`source::SettingsSource`]),
//!   and [`source::ConfigSource`] for `config.toml`.
//! - [`view`]: the view itself, rows and controls, built from those.
//! - `watch`: following changes made to `config.toml` (and `keymap.toml`)
//!   outside the app.
//! - [`bindings`]: the Key bindings page, changing the keys of any command
//!   in `keymap.toml`.
//!
//! Project settings (`docs/design/ui/novel-settings.md`) reuse all of it with
//! a source for `longhand.toml`.

use gpui_kit::{App, actions};

pub mod bindings;
pub mod file;
pub mod registry;
pub mod search;
pub mod source;
pub mod view;
mod watch;

#[cfg(test)]
pub(crate) mod keys;
#[cfg(test)]
mod tests;

pub use source::{ConfigProblem, ConfigSource, SettingsSource};
pub use view::{SettingsEvent, SettingsView};

actions!(
    workspace,
    [
        /// Open Settings: your own settings, for every novel.
        OpenSettings,
    ]
);

/// Set up Settings: the state of `config.toml`.
pub fn init(cx: &mut App) {
    watch::init(cx);
}

/// What's wrong with `config.toml` as read when the app started; and
/// watching it for changes from now on.
pub fn start(problem: Option<String>, cx: &mut App) {
    set_problem(problem, cx);
    watch::start(cx);
}

/// Record what's wrong with `config.toml`, if anything: for Settings, and
/// for the status bar's problem count.
pub fn set_problem(problem: Option<String>, cx: &mut App) {
    crate::keymap::set_config_problem(problem.clone(), cx);
    cx.set_global(ConfigProblem(problem));
}

/// Read `config.toml` again and follow it, as when it changes on disk.
#[cfg(test)]
pub fn reload(cx: &mut App) {
    watch::reload(cx);
}
