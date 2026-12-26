//! Writer settings dialog and the last selected page.

use gpui_kit::component::WindowExt as _;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::manifest::StartupOpen;

use super::novel_settings::ProjectConfigSource;
use super::Workspace;
use crate::picker::Picker;
use crate::settings::{OpenSettings, SettingsEvent, SettingsView};

/// Settings' entry in the UI state's `views`: the page it was at.
pub(super) const VIEW_KEY: &str = "settings";

pub(super) fn view_state(page: &str) -> toml::Table {
    toml::Table::from_iter([("page".to_owned(), toml::Value::from(page))])
}

impl Workspace {
    /// Open Settings at the page it was left at, searching for `query` if
    /// given. If it is open, search there.
    pub(super) fn open_settings(&mut self, query: Option<&str>, _focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((view, _)) = &self.settings {
            if let Some(query) = query {
                view.update(cx, |view, cx| view.set_query(query, window, cx));
            }
            return;
        }
        let page = self.view_states.get(VIEW_KEY).and_then(|state| state.get("page")?.as_str()).map(str::to_owned);
        let source = Rc::new(ProjectConfigSource { workspace: cx.entity().downgrade() });
        let view = cx.new(|cx| {
            let mut view = SettingsView::new(source, page.as_deref(), window, cx);
            view.set_show_other(true, cx);
            if let Some(query) = query {
                view.set_query(query, window, cx);
            }
            view
        });
        let subscription = cx.subscribe_in(&view, window, Self::on_settings_event);
        self.settings = Some((view.clone(), subscription));
        let workspace = cx.entity().downgrade();
        crate::settings::open_dialog(view, window, cx, move |cx| {
            workspace.update(cx, |ws, cx| ws.remember_settings(cx)).ok();
        });
    }

    fn remember_settings(&mut self, cx: &mut Context<Self>) {
        if let Some((view, _)) = self.settings.take() {
            self.view_states.insert(VIEW_KEY.to_owned(), view_state(view.read(cx).page()));
            self.persist_ui_state(cx);
        }
    }

    /// What opens with the project (`[startup] open` in the writer's config).
    pub(super) fn startup(&self, cx: &App) -> StartupOpen {
        cx.try_global::<crate::config::Config>().map(|c| c.startup.open).unwrap_or_default()
    }

    pub(super) fn on_open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings(None, true, window, cx);
    }

    fn on_settings_event(&mut self, _: &Entity<SettingsView>, event: &SettingsEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_settings(cx);
        window.close_dialog(cx);
        match event {
            SettingsEvent::Back => {},
            SettingsEvent::OpenManual(location) => self.open_manual(Some(location), true, window, cx),
            SettingsEvent::SearchManual(query) => self.search_manual(query, window, cx),
            SettingsEvent::OpenOther(query) => self.open_novel_settings(None, Some(query), window, cx),
        }
    }

    /// Search the manual, with `query` typed.
    pub(super) fn search_manual(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (locations, items): (Vec<String>, Vec<_>) = super::manual::manual_items(true, cx).into_iter().unzip();
        let this = cx.entity().downgrade();
        let picker = Picker::open(
            "Search the manual…",
            items,
            move |ix, window, cx| {
                let Some(location) = locations.get(ix).cloned() else { return };
                this.update(cx, |ws, cx| ws.open_manual(Some(&location), true, window, cx)).ok();
            },
            window,
            cx,
        );
        picker.update(cx, |picker, cx| {
            picker.set_help("getting-started.md#getting-help");
            picker.type_query(query, window, cx);
        });
    }
}
