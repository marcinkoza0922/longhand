//! The manual from the welcome screen (`docs/design/ui/help.md`):
//! F1, Help › Manual, Search the Manual and Keyboard Reference show the
//! manual's view in place of the welcome content, with a Back button, as
//! Settings does there (`welcome_settings`). Escape or Back returns to what
//! was showing: the welcome content, or Settings if the manual was opened
//! from it. In a project the workspace handles these commands first and
//! opens the manual in the editor area.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;

use super::{LonghandApp, Screen};
use crate::manual::{self, view::ManualView};
use crate::picker;
use crate::workspace::{Help, KeyboardReference, OpenManual};

actions!(
    longhand,
    [
        /// Leave the manual for the welcome screen (or Settings, if it was opened from there).
        CloseManual,
    ]
);

pub(super) enum WelcomePage {
    Manual(Entity<ManualView>),
    Settings(Entity<crate::settings::SettingsView>, Subscription),
}

impl LonghandApp {
    pub(super) fn travel_welcome(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        if let Some(view) = &self.manual
            && view.update(cx, |view, cx| view.travel(back, cx))
        {
            return;
        }
        if back {
            if self.manual.is_some() {
                self.close_manual(window, cx);
            } else if self.settings.is_some() {
                self.close_settings(window, cx);
            }
        } else if let Some(page) = self.forward.pop() {
            match page {
                WelcomePage::Manual(view) => {
                    view.update(cx, |view, cx| view.focus(window, cx));
                    self.manual = Some(view);
                }
                WelcomePage::Settings(view, subscription) => {
                    view.update(cx, |view, cx| view.focus(window, cx));
                    self.settings = Some((view, subscription));
                }
            }
            cx.notify();
        }
    }

    /// Show the manual at `location` (`keyboard.md#pickers`), or at its
    /// start. If it is showing, go there in it, so Back returns.
    pub(super) fn open_welcome_manual(&mut self, location: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.screen, Screen::Welcome) {
            return;
        }
        let view = match &self.manual {
            Some(view) => {
                if let Some(location) = location {
                    view.update(cx, |view, cx| view.go_to(location, true, cx));
                }
                view.clone()
            }
            None => {
                self.forward.clear();
                let location = location.unwrap_or(manual::DEFAULT_HELP);
                let view = cx.new(|cx| ManualView::new(location, window, cx));
                self.manual = Some(view.clone());
                view
            }
        };
        view.update(cx, |view, cx| view.focus(window, cx));
        cx.notify();
    }

    /// F1: the section about what has the keyboard (Settings, the manual
    /// itself, a picker's), else the manual's start.
    pub(super) fn on_welcome_help(&mut self, _: &Help, window: &mut Window, cx: &mut Context<Self>) {
        let requested = cx.has_global::<manual::HelpRequest>().then(|| cx.remove_global::<manual::HelpRequest>().0);
        let section = requested.unwrap_or_else(|| manual::help_for(&window.context_stack()));
        self.open_welcome_manual(Some(section), window, cx);
    }

    pub(super) fn on_welcome_open_manual(&mut self, _: &OpenManual, window: &mut Window, cx: &mut Context<Self>) {
        self.open_welcome_manual(None, window, cx);
    }

    pub(super) fn on_welcome_keyboard_reference(
        &mut self,
        _: &KeyboardReference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_welcome_manual(Some("keyboard.md"), window, cx);
    }

    pub(super) fn on_welcome_pick_manual(&mut self, _: &picker::Manual, window: &mut Window, cx: &mut Context<Self>) {
        self.search_welcome_manual(None, window, cx);
    }

    /// Search the manual's sections, with `query` typed if given, and show
    /// the one picked.
    pub(super) fn search_welcome_manual(&mut self, query: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        crate::workspace::pick_manual_section(
            query,
            move |location, window, cx| {
                this.update(cx, |app, cx| app.open_welcome_manual(Some(&location), window, cx)).ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn on_close_manual(&mut self, _: &CloseManual, window: &mut Window, cx: &mut Context<Self>) {
        self.close_manual(window, cx);
    }

    pub(super) fn back_label(&self) -> &'static str {
        if self.settings.is_some() {
            "Back to Settings"
        } else if self.manuscript.is_some() {
            "Back to Import"
        } else {
            "Back to the welcome screen"
        }
    }

    /// Back to Settings, the split preview or the welcome content.
    pub(super) fn close_manual(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.manual.take() {
            self.forward.push(WelcomePage::Manual(view));
        }
        match &self.settings {
            Some((settings, _)) => settings.update(cx, |view, cx| view.focus(window, cx)),
            None => self.focus_welcome(window, cx),
        }
        cx.notify();
    }
}

/// The manual under a bar with a button back to what it was opened over.
pub(super) fn render(view: &Entity<ManualView>, label: &'static str, cx: &mut Context<LonghandApp>) -> AnyElement {
    let theme = cx.theme();
    // Not just "Back": the manual's own toolbar has Back, over followed links.
    v_flex()
        .size_full()
        .child(
            h_flex().flex_none().px_2().py_1().border_b_1().border_color(theme.border).child(
                Button::new("welcome-manual-back")
                    .icon(assets::IconName::ArrowLeft)
                    .ghost()
                    .small()
                    .label(label)
                    .tooltip(crate::keys::tooltip(label, &CloseManual, cx))
                    .on_click(cx.listener(|this, _, window, cx| this.close_manual(window, cx))),
            ),
        )
        .child(div().flex_1().min_h_0().child(view.clone()))
        .into_any_element()
}

#[cfg(test)]
mod tests;
