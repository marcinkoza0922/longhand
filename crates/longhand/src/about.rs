//! About Longhand (`docs/design/ui/menus.md#smaller-additions`): a small
//! dialog with the version, the commit, the license, and links to the
//! manual and the source.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

actions!(
    longhand,
    [
        /// Longhand's version, commit and license.
        About,
    ]
);

/// The version, and the commit when built from a git checkout:
/// `0.1.0 (commit 1a2b3c4d5e6f)`.
pub fn version() -> String {
    let version = env!("CARGO_PKG_VERSION");
    // A comparison must survive the commit that adds its reference image.
    #[cfg(test)]
    if std::env::var_os("LONGHAND_SHOT_EXPECT").is_some() {
        return format!("{version} (commit 000000000000)");
    }
    match option_env!("LONGHAND_COMMIT") {
        Some(commit) => format!("{version} (commit {commit})"),
        None => version.to_owned(),
    }
}

/// Open the dialog. Its Manual button opens the manual where the keyboard
/// was: in the project, or on the welcome screen.
pub fn open(window: &mut Window, cx: &mut App) {
    let previous = window.focused(cx);
    let manual =
        previous.as_ref().is_some_and(|focus| window.is_action_available_in(&crate::workspace::OpenManual, focus, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let muted = cx.theme().muted_foreground;
        let open_manual = {
            let previous = previous.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                window.close_dialog(cx);
                if let Some(previous) = &previous {
                    window.focus(previous, cx);
                }
                window.dispatch_action(crate::workspace::OpenManual.boxed_clone(), cx);
            }
        };
        let footer = DialogFooter::new()
            .when(manual, |footer| footer.child(Button::new("about-manual").label("Manual").on_click(open_manual)))
            .child(
                Button::new("about-source")
                    .label("Source code")
                    .tooltip(env!("CARGO_PKG_REPOSITORY"))
                    .on_click(|_, _, cx| cx.open_url(env!("CARGO_PKG_REPOSITORY"))),
            )
            .child(DialogClose::new().trigger(|button| button.primary().label("Close")));
        dialog
            .title("About Longhand")
            .w(px(420.))
            .child(
                v_flex()
                    .id("about")
                    .gap_2()
                    .child(div().text_sm().child(env!("CARGO_PKG_DESCRIPTION")))
                    .child(div().text_sm().text_color(muted).child(format!("Version {}", version())))
                    .child(div().text_sm().text_color(muted).child(format!("License: {}", env!("CARGO_PKG_LICENSE"))))
                    .child(div().text_sm().text_color(muted).child("Source Serif 4 by Adobe · SIL Open Font License 1.1")),
            )
            .footer(footer)
    });
}
