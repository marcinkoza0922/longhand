//! Settings in the workspace (`docs/design/ui/settings.md#the-page`): a
//! page in the editor area, binder item `settings:`, reopened at the page
//! it was left at (`views.settings.page` in the UI state); and what the
//! view asks of the workspace: going back to the editor, opening the
//! manual, searching it, opening Project settings. And `[startup] open`, the
//! Startup page's setting.

use std::rc::Rc;

use gpui_kit::*;
use longhand_core::manifest::StartupOpen;

use super::novel_settings::ProjectConfigSource;
use super::places::Travel;
use super::{Doc, FocusBinder, OpenDoc, Workspace};
use crate::binder::BinderRef;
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
    pub(super) fn open_settings(&mut self, query: Option<&str>, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.show_open(&BinderRef::Settings, window, cx);
        if let Some(Doc::Settings(view)) = self.pane.open.as_ref().map(|open| &open.doc) {
            if let Some(query) = query {
                view.update(cx, |view, cx| view.set_query(query, window, cx));
            }
        } else {
            let again = query.map(str::to_owned);
            let open = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.open_settings(again.as_deref(), focus, window, cx)
            };
            if !self.may_open(open, window, cx) {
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
            self.set_open(OpenDoc { target: BinderRef::Settings, doc: Doc::Settings(view), _subscription: subscription }, cx);
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    /// What opens with the project (`[startup] open`): the novel's choice,
    /// else the writer's.
    pub(super) fn startup(&self, cx: &App) -> StartupOpen {
        self.project
            .manifest
            .startup
            .open
            .or_else(|| cx.try_global::<crate::config::Config>().map(|c| c.startup.open))
            .unwrap_or_default()
    }

    pub(super) fn on_open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings(None, true, window, cx);
    }

    fn on_settings_event(&mut self, _: &Entity<SettingsView>, event: &SettingsEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            SettingsEvent::Back => self.leave_settings(window, cx),
            SettingsEvent::OpenManual(location) => self.open_manual(Some(location), true, window, cx),
            SettingsEvent::SearchManual(query) => self.search_manual(query, window, cx),
            SettingsEvent::OpenOther(query) => self.open_novel_settings(None, Some(query), window, cx),
        }
    }

    /// Back to the editor: what was open before Settings, else the binder.
    fn leave_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.travel(true, true, window, cx) != Travel::Nowhere {
            return;
        }
        if self.beside.is_some() {
            return self.close_pane(window, cx);
        }
        let previous = self
            .recent_items
            .iter()
            .filter_map(|id| BinderRef::parse(id))
            .find(|item| *item != BinderRef::Settings && self.exists(item));
        match previous {
            Some(item) => self.open_item(item, true, window, cx),
            None => {
                self.close_open(cx);
                self.on_focus_binder(&FocusBinder, window, cx);
            }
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
