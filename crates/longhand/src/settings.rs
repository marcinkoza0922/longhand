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

use gpui_kit::{App, Entity, Window, div, px, actions, ParentElement as _, Styled as _};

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

pub(crate) fn dialog(
    dialog: gpui_kit::component::dialog::Dialog,
    window: &Window,
    view: &Entity<SettingsView>,
) -> gpui_kit::component::dialog::Dialog {
    use gpui_kit::component::dialog::{DialogClose, DialogFooter};
    // Leave room for the page rail and a label beside its control.
    // The dialog caps its width to the viewport. Reserve space for the footer.
    // Fit the default Units & Travel page without scrolling.
    let height = px(704.).min((window.viewport_size().height - px(80.)).max(px(0.)));
    dialog
        .w(px(960.))
        .p_0()
        .pb_3()
        .close_button(false)
        .child(div().h(height).child(view.clone()))
        .footer(DialogFooter::new().px_4().child(DialogClose::new().trigger(|button| button.label("Close"))))
        // Enter doesn't close the dialog: it is the fields' and the
        // rows', or the focused button's, which needs it passed on.
        .on_ok(|_, _, cx| {
            cx.propagate();
            false
        })
}

pub(crate) fn open_dialog(
    view: Entity<SettingsView>,
    window: &mut Window,
    cx: &mut App,
    close: impl Fn(&mut App) + Clone + 'static,
) {
    use gpui_kit::component::WindowExt as _;
    let first = std::cell::Cell::new(true);
    window.open_dialog(cx, move |surface, window, cx| {
        if first.replace(false) {
            view.update(cx, |view, cx| view.focus(window, cx));
        }
        let close = close.clone();
        dialog(surface, window, &view).on_close(move |_, _, cx| close(cx))
    });
}
