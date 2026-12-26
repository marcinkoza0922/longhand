//! Settings over the welcome screen.

use std::rc::Rc;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::{LonghandApp, Screen};
use crate::settings::{ConfigSource, OpenSettings, SettingsEvent, SettingsView};

impl LonghandApp {
    pub(super) fn on_open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.screen, Screen::Welcome) || self.settings.is_some() {
            return;
        }
        let view = cx.new(|cx| SettingsView::new(Rc::new(ConfigSource), None, window, cx));
        let subscription = cx.subscribe_in(&view, window, |this, _, event, window, cx| match event {
            SettingsEvent::Back => {
                this.settings = None;
                window.close_dialog(cx);
            }
            SettingsEvent::OpenManual(location) => {
                this.open_welcome_manual(Some(location), window, cx);
            }
            SettingsEvent::SearchManual(query) => {
                this.settings = None;
                window.close_dialog(cx);
                this.focus_welcome(window, cx);
                this.search_welcome_manual(Some(query), window, cx);
            }
            // Project settings need a project.
            SettingsEvent::OpenOther(_) => {}
        });
        self.settings = Some((view.clone(), subscription));

        self.show_settings(view, window, cx);
    }

    pub(super) fn show_settings(&mut self, view: Entity<SettingsView>, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity().downgrade();
        crate::settings::open_dialog(view, window, cx, move |cx| {
            app.update(cx, |app, _| app.settings = None).ok();
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use crate::app::welcome_manual::tests::welcome;

    #[gpui::test]
    fn settings_open_over_welcome_until_escape(cx: &mut TestAppContext) {
        let (app, cx) = welcome(cx);
        cx.simulate_keystrokes("ctrl-,");
        cx.run_until_parked();
        app.read_with(cx, |app, _| assert!(app.settings.is_some()));
        cx.simulate_input("vim");
        cx.simulate_keystrokes("escape escape");
        cx.run_until_parked();
        app.read_with(cx, |app, _| assert!(app.settings.is_none(), "back to the welcome screen"));
    }
}
