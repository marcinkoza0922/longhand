//! The Key bindings page in the writer's Settings
//! ([`crate::settings::bindings`]): a page after Keyboard that isn't made of
//! settings rows, and the line under a search's matches that names the
//! commands it matches there.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use super::{SettingsEvent, SettingsView};
use crate::settings::bindings::{self, KeyBindingsEvent, KeyBindingsView};
use crate::settings::registry::{self, Scope};

/// The page Key bindings come after.
const AFTER: &str = "Keyboard";

/// The pages of `scope`, in order: the registry's, and for the writer's
/// settings Key bindings after Keyboard.
pub(super) fn pages(scope: Scope) -> Vec<&'static str> {
    let mut pages = registry::pages(scope);
    match scope {
        Scope::Config => {
            let at = pages.iter().position(|p| *p == AFTER).map_or(pages.len(), |ix| ix + 1);
            pages.insert(at, bindings::PAGE);
        }
        Scope::Novel => {}
    }
    pages
}

impl SettingsView {
    /// Whether the Key bindings page is showing (not a search).
    pub(super) fn showing_bindings(&self) -> bool {
        self.page == bindings::PAGE && self.query.trim().is_empty()
    }

    /// The Key bindings view, made the first time it is needed.
    pub(super) fn bindings_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<KeyBindingsView> {
        if let Some(view) = &self.bindings {
            return view.clone();
        }
        let view = cx.new(|cx| KeyBindingsView::new(window, cx));
        self._subscriptions.push(cx.subscribe_in(&view, window, |this, _, event, window, cx| match event {
            KeyBindingsEvent::Back => {
                this.focus(window, cx);
                cx.emit(SettingsEvent::Back);
            }
            KeyBindingsEvent::OpenManual(location) => cx.emit(SettingsEvent::OpenManual(location)),
        }));
        self.bindings = Some(view.clone());
        view
    }

    /// Show the Key bindings page, filtered by `query`.
    pub(super) fn open_bindings(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show_page(bindings::PAGE, window, cx);
        let view = self.bindings_view(window, cx);
        view.update(cx, |view, cx| {
            view.set_query(query, window, cx);
            view.focus(window, cx);
        });
    }

    /// Down from the search field on the Key bindings page: into its list.
    pub(super) fn enter_bindings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.bindings_view(window, cx);
        view.update(cx, |view, cx| view.focus(window, cx));
    }

    /// Under a search's matches: the commands it matches on the Key
    /// bindings page, which opens filtered by it.
    pub(super) fn render_bindings_matches(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let query = self.query.trim().to_owned();
        if query.is_empty() || self.scope != Scope::Config {
            return None;
        }
        let (count, titles) = KeyBindingsView::matches(&query, cx);
        if count == 0 {
            return None;
        }
        let names: Vec<&str> = titles.iter().map(AsRef::as_ref).collect();
        let label = format!(
            "{count} {} in Key bindings: {}{}",
            if count == 1 { "command" } else { "commands" },
            names.join(", "),
            if count > names.len() { ", …" } else { "" }
        );
        Some(
            Button::new("settings-bindings-matches")
                .ghost()
                .small()
                .label(label)
                .on_click(cx.listener(move |this, _, window, cx| this.open_bindings(&query, window, cx)))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
impl SettingsView {
    /// The Key bindings view, if it has been shown.
    pub fn bindings(&self) -> Option<Entity<KeyBindingsView>> {
        self.bindings.clone()
    }

    /// Show the Key bindings page, filtered by `query`.
    pub fn show_bindings(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_bindings(query, window, cx);
    }
}
