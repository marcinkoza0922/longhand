//! Settings from the welcome screen (`docs/design/ui/settings.md#the-page`):
//! `workspace::OpenSettings` shows the Settings view in place of the welcome
//! content, with a Back button. Its manual links, and Enter on a search with
//! no match, show the manual over it (`welcome_manual`), and Back there
//! returns to Settings. In a project the workspace handles the command first
//! and opens Settings in the editor area.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;

use super::{LonghandApp, Screen};
use crate::settings::{ConfigSource, OpenSettings, SettingsEvent, SettingsView};

impl LonghandApp {
    pub(super) fn on_open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.screen, Screen::Welcome) {
            return;
        }
        // From the manual: Settings take its place.
        self.forward.clear();
        self.manual = None;
        let view = match &self.settings {
            Some((view, _)) => view.clone(),
            None => {
                let view = cx.new(|cx| SettingsView::new(Rc::new(ConfigSource), None, window, cx));
                let subscription = cx.subscribe_in(&view, window, |this, _, event, window, cx| match event {
                    SettingsEvent::Back => this.close_settings(window, cx),
                    SettingsEvent::OpenManual(location) => this.open_welcome_manual(Some(location), window, cx),
                    SettingsEvent::SearchManual(query) => this.search_welcome_manual(Some(query), window, cx),
                    // Project settings need a project.
                    SettingsEvent::OpenOther(_) => {}
                });
                self.settings = Some((view.clone(), subscription));
                view
            }
        };
        view.update(cx, |view, cx| view.focus(window, cx));
        cx.notify();
    }

    /// Back to the welcome content.
    pub(super) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((view, subscription)) = self.settings.take() {
            self.forward.push(super::welcome_manual::WelcomePage::Settings(view, subscription));
        }
        self.focus_welcome(window, cx);
        cx.notify();
    }
}

/// The Settings view under a bar with Back.
pub(super) fn render(view: &Entity<SettingsView>, cx: &mut Context<LonghandApp>) -> AnyElement {
    let theme = cx.theme();
    v_flex()
        .size_full()
        .child(
            h_flex().flex_none().px_2().py_1().border_b_1().border_color(theme.border).child(
                Button::new("settings-back")
                    .icon(assets::IconName::ArrowLeft)
                    .ghost()
                    .small()
                    .label("Back to the welcome screen")
                    .tooltip("Back (Escape)")
                    .on_click(cx.listener(|this, _, window, cx| this.close_settings(window, cx))),
            ),
        )
        .child(div().flex_1().min_h_0().child(view.clone()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use crate::app::LonghandApp;

    #[gpui::test]
    fn settings_take_the_welcome_screens_place_until_escape(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::init_with(crate::config::Config::default(), None, cx);
        });
        let (app, cx) = cx.add_window_view(|window, cx| LonghandApp::new(None, window, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("ctrl-,");
        cx.run_until_parked();
        app.read_with(cx, |app, _| assert!(app.settings.is_some()));
        cx.simulate_input("vim");
        cx.simulate_keystrokes("escape escape");
        cx.run_until_parked();
        app.read_with(cx, |app, _| assert!(app.settings.is_none(), "back to the welcome screen"));
    }
}
