//! The window's menu bar (`docs/design/ui/menus.md#the-menu-bar`): built
//! from [`crate::menus`] for the screen showing, rebuilt when the preset,
//! the keymaps, the recent projects or the name of the novel's lowest level
//! change, and reached from the keyboard
//! with F10, Alt alone, or (Standard) Alt and a menu's letter. The letters
//! are underlined only while Alt is held or a menu opened from the keyboard
//! is open.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Colorize as _, GlobalState, Sizable as _, h_flex};
use gpui_kit::*;

use super::{LonghandApp, Screen};
use crate::menus::{self, FocusMenuBar, OpenMenu};
use crate::picker::Commands;

#[cfg(test)]
mod tests;

/// Whether the menu bar is drawn in the window: everywhere but macOS, where
/// the menus are the system's.
pub(super) const IN_WINDOW: bool = !cfg!(target_os = "macos");

/// The menu bar's height.
pub(super) const HEIGHT: Pixels = px(30.);

impl LonghandApp {
    /// Follow what the menus are built from.
    pub(super) fn observe_menus(cx: &mut Context<Self>) -> Vec<Subscription> {
        vec![
            cx.observe_global::<crate::keymap::Keymaps>(|this, cx| this.rebuild_menus(cx)),
            cx.observe_global::<crate::config::Config>(|this, cx| this.rebuild_menus(cx)),
            cx.observe_global::<crate::editor::MarkSettings>(|this, cx| this.rebuild_menus(cx)),
            cx.observe_global::<menus::MenuToggles>(|this, cx| this.rebuild_menus(cx)),
            cx.observe_global::<crate::editor::ProseSelection>(|this, cx| this.rebuild_menus(cx)),
            cx.observe_global::<crate::recent_projects::RecentProjects>(|this, cx| this.rebuild_menus(cx)),
        ]
    }

    /// Build the menus for the screen showing, and hand them to the menu bar
    /// (and, on macOS, to the system).
    pub(super) fn rebuild_menus(&mut self, cx: &mut Context<Self>) {
        let project = matches!(self.screen, Screen::Workspace(_));
        let options = menus::Options { project, mnemonics: menus::mnemonics(cx) };
        let drawn = menus::build(options, cx).into_iter().map(Menu::owned).collect();
        GlobalState::global_mut(cx).set_app_menus(drawn);
        cx.set_menus(menus::build(menus::Options { project, mnemonics: false }, cx));
        self.menu_bar.update(cx, |bar, cx| bar.reload(cx));
    }

    /// F10, or Alt alone: open the first menu, or close the open one.
    pub(super) fn on_focus_menu_bar(&mut self, _: &FocusMenuBar, window: &mut Window, cx: &mut Context<Self>) {
        self.menu_bar.update(cx, |bar, cx| {
            if bar.is_open() {
                bar.close(window, cx);
            } else {
                bar.open(0, window, cx);
            }
        });
        cx.notify();
    }

    /// Alt and a menu's letter: open that menu.
    pub(super) fn on_open_menu(&mut self, action: &OpenMenu, window: &mut Window, cx: &mut Context<Self>) {
        let ix = GlobalState::global(cx)
            .app_menus()
            .iter()
            .position(|menu| menus::plain_name(&menu.name) == action.menu.as_ref());
        if let Some(ix) = ix {
            self.menu_bar.update(cx, |bar, cx| bar.open(ix, window, cx));
            cx.notify();
        }
    }

    /// Alt pressed and released with nothing else moves the keyboard to the
    /// menu bar, as F10 does. While Alt is held (without Ctrl or the
    /// platform key, which make other shortcuts), the menus' letters are
    /// underlined.
    pub(super) fn on_modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let m = event.modifiers;
        let alt_held = m.alt && !m.control && !m.platform;
        self.menu_bar.update(cx, |bar, cx| bar.set_alt_held(alt_held, cx));
        if m.alt && !m.control && !m.shift && !m.platform && !m.function {
            self.lone_alt = true;
        } else if !m.modified() && std::mem::take(&mut self.lone_alt) {
            self.on_focus_menu_bar(&FocusMenuBar, window, cx);
        } else {
            self.lone_alt = false;
        }
    }

    /// A key or a click while Alt is down: it wasn't Alt alone.
    pub(super) fn not_lone_alt(&mut self) {
        self.lone_alt = false;
    }

    /// The menu bar, as drawn above the screen. Hidden in Focus and Reading modes unless
    /// a menu is actively open (F10 / Alt).
    pub(super) fn render_menu_bar(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        if let Screen::Workspace(ws) = &self.screen {
            let ws = ws.read(cx);
            if (ws.in_focus_mode() || ws.in_reading_mode()) && !self.menu_bar.read(cx).is_open() {
                return None;
            }
        }
        IN_WINDOW.then(|| {
            let theme = cx.theme();
            let surface = theme.title_bar;
            let highlight = surface.lighten(0.5);
            let shade = surface.darken(0.35);
            h_flex()
                .flex_none()
                .h(HEIGHT)
                .px_1()
                .border_b_1()
                .border_color(theme.border)
                .bg(surface)
                .child(div().flex_1().min_w_0().h_full().child(self.menu_bar.clone()))
                .child(
                    Button::new("menu-commands")
                        .debug_selector(|| "menu-commands".into())
                        .bg(surface)
                        .shadow(vec![
                            BoxShadow::new(px(0.), px(1.), shade.opacity(0.6)).blur_radius(px(1.)),
                            BoxShadow::new(px(0.), px(1.), highlight).inset(),
                            BoxShadow::new(px(0.), px(-1.), shade.opacity(0.6)).inset(),
                        ])
                        .active(|style| style.shadow(vec![
                            BoxShadow::new(px(0.), px(1.), shade).inset(),
                        ]))
                        .small()
                        .flex_none()
                        .icon(assets::IconName::ChevronRight)
                        .label("Commands")
                        .tooltip(crate::keys::tooltip("Open command palette", &Commands, cx))
                        .on_click(|_, window, cx| window.dispatch_action(Box::new(Commands), cx)),
                )
        })
    }
}
