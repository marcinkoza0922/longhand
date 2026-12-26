//! A settings view (`docs/design/ui/settings.md#the-page`): the search
//! field on top, the pages on the left, the selected page's settings in
//! groups on the right, one row each. Typing in the search field replaces
//! the page with the matching settings from every page, best first.
//!
//! The view knows its settings only through the registry and a
//! [`SettingsSource`], so the same view serves the writer's Settings page and
//! Project settings. What happens outside it (going back, opening the manual)
//! is for its host, through [`SettingsEvent`].
//!
//! Keyboard: the search field has the keyboard when the view opens. Down
//! moves into the results; Up and Down move between settings (a row is
//! focusable, so Tab goes on to its controls); Enter on a row works its
//! control (flips a switch, opens a dropdown, goes into a field); Escape
//! clears the search, and again asks the host to go back.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::*;

use super::registry::{self, Control, Scope, Setting};
use super::search::{self, Hit};
use super::source::SettingsSource;

mod bindings_page;
pub(crate) mod choices;
mod chrome;
mod controls;
mod font_picker;
mod guidelines;
mod render;
mod rules;

pub(crate) use controls::{keystroke_text, value_label};

actions!(
    settings,
    [
        /// Move to the next setting (from the search field, the first).
        SelectNext,
        /// Move to the previous setting (from the first, the search field).
        SelectPrevious,
        /// Work the selected setting's control.
        Activate,
        /// Clear the search, or go back.
        Back,
        /// Leave a setting's field for its row.
        LeaveField,
    ]
);

/// The view's key context.
pub const CONTEXT: &str = "Settings";
/// A setting's row.
pub const ROW_CONTEXT: &str = "SettingsRow";
/// The search field's wrapper.
pub const SEARCH_CONTEXT: &str = "SettingsSearch";

/// What the view asks of its host.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingsEvent {
    /// Escape with no search: go back (to the editor, the welcome screen).
    Back,
    /// A row's manual link: open the manual at this section.
    OpenManual(&'static str),
    /// No setting matched: Search the manual for the query.
    SearchManual(String),
    /// The query matches settings of the other scope: open them, searching
    /// for it.
    OpenOther(String),
}

/// A text field of a row, and what it was made for.
struct Field {
    input: FieldInput,
    _subscription: Subscription,
}

enum FieldInput {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}

pub struct SettingsView {
    source: Rc<dyn SettingsSource>,
    scope: Scope,
    /// The header's title, if not the scope's ("Project settings — Harbour").
    title: Option<SharedString>,
    /// The page shown while there is no search.
    page: &'static str,
    search: Entity<InputState>,
    query: String,
    hits: Vec<Hit>,
    /// Matches of the query in the other scope ("2 matches in Novel
    /// settings"), when the host can open it.
    other_hits: Vec<Hit>,
    show_other: bool,
    fields: HashMap<&'static str, Field>,
    /// Choices, options and themes: each one's dropdown.
    dropdowns: HashMap<&'static str, choices::Dropdown>,
    /// Fonts: each one's grouped, searchable combobox.
    font_pickers: HashMap<&'static str, font_picker::FontPicker>,
    /// Each row's focus handle, made when it is first drawn.
    rows: HashMap<&'static str, FocusHandle>,
    /// Key fields' focus handles: focused, they record the next key.
    key_fields: HashMap<&'static str, FocusHandle>,
    /// Why a setting's last change wasn't made.
    errors: HashMap<&'static str, SharedString>,
    /// A report at the top: what Start over did, or why it couldn't.
    notice: Option<SharedString>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// Where each visible row is among the list's children, for scrolling.
    row_items: Vec<usize>,
    /// The Key bindings page, once shown.
    bindings: Option<Entity<crate::settings::bindings::KeyBindingsView>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl SettingsView {
    /// A view of `source`'s settings, at `page` (the first page if it isn't one).
    pub fn new(source: Rc<dyn SettingsSource>, page: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let scope = source.scope();
        let pages = bindings_page::pages(scope);
        let page = page.and_then(|p| pages.iter().copied().find(|q| *q == p)).or(pages.first().copied()).unwrap_or("");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(format!("Search {}", scope.title().to_lowercase())));
        let this = cx.entity().downgrade();
        let intercept = cx.intercept_keystrokes(move |event, window, cx| {
            this.update(cx, |view, cx| view.intercept_key(event, window, cx)).ok();
        });
        let subscriptions = vec![cx.subscribe_in(&search, window, Self::on_search_event), intercept];
        Self {
            source,
            scope,
            title: None,
            page,
            search,
            query: String::new(),
            hits: Vec::new(),
            other_hits: Vec::new(),
            show_other: false,
            fields: HashMap::new(),
            dropdowns: HashMap::new(),
            font_pickers: HashMap::new(),
            rows: HashMap::new(),
            key_fields: HashMap::new(),
            errors: HashMap::new(),
            notice: None,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            row_items: Vec::new(),
            bindings: None,
            _subscriptions: subscriptions,
        }
    }

    /// Say when the query matches settings of the other scope, with a line
    /// that opens them ([`SettingsEvent::OpenOther`]).
    pub fn set_show_other(&mut self, on: bool, cx: &mut Context<Self>) {
        self.show_other = on;
        self.update_hits();
        cx.notify();
    }

    /// Title the header `title` rather than the scope's name.
    pub fn set_title(&mut self, title: impl Into<SharedString>, cx: &mut Context<Self>) {
        let title = title.into();
        if self.title.as_ref() != Some(&title) {
            self.title = Some(title);
            cx.notify();
        }
    }

    /// Give the search field the keyboard.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.search.focus_handle(cx).focus(window, cx);
    }

    /// After a page is chosen with the mouse: the search field keeps the
    /// keyboard if it has it; a row of the old page gives it to the view,
    /// where Down moves into the new page.
    fn keep_focus_in_view(&self, window: &mut Window, cx: &mut App) {
        if !self.search.focus_handle(cx).contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
    }

    /// The page shown while there is no search.
    pub fn page(&self) -> &'static str {
        self.page
    }

    #[cfg(test)]
    pub(crate) fn vertical_overflow(&self) -> Pixels {
        self.scroll.max_offset().y
    }

    #[cfg(test)]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Search for `query`, as if it had been typed.
    pub fn set_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.set_value(query.to_owned(), window, cx));
        self.query_changed(query.to_owned(), cx);
    }

    pub fn show_page(&mut self, page: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        if !self.query.is_empty() {
            self.set_query("", window, cx);
        }
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn on_search_event(&mut self, search: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let query = search.read(cx).value().to_string();
                self.query_changed(query, cx);
            }
            InputEvent::PressEnter { .. } => self.activate_search(window, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        }
    }

    fn query_changed(&mut self, query: String, cx: &mut Context<Self>) {
        if query == self.query {
            return;
        }
        self.query = query;
        self.update_hits();
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn update_hits(&mut self) {
        self.hits = search::search(&self.query, registry::settings(self.scope));
        self.other_hits = if self.show_other {
            search::search(&self.query, registry::settings(self.scope.other()))
        } else {
            Vec::new()
        };
    }

    /// The settings shown, in order: the search's matches, or the page's.
    pub fn visible(&self) -> Vec<&'static Setting> {
        if self.showing_bindings() {
            Vec::new()
        } else if self.query.trim().is_empty() {
            registry::settings(self.scope).iter().filter(|s| s.page == self.page).collect()
        } else {
            self.hits.iter().map(|h| h.setting).collect()
        }
    }

    /// The visible row that has the keyboard, or holds what has it.
    fn selected(&self, window: &Window, cx: &App) -> Option<usize> {
        self.visible()
            .iter()
            .position(|s| self.rows.get(s.key).is_some_and(|row| row.contains_focused(window, cx)))
    }

    fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(setting) = self.visible().get(ix).copied() else { return };
        let row = self.rows.entry(setting.key).or_insert_with(|| cx.focus_handle()).clone();
        row.focus(window, cx);
        if let Some(item) = self.row_items.get(ix) {
            self.scroll.scroll_to_item(*item);
        }
        cx.notify();
    }

    fn on_select_next(&mut self, _: &SelectNext, window: &mut Window, cx: &mut Context<Self>) {
        if self.showing_bindings() {
            self.enter_bindings(window, cx);
            return;
        }
        let next = self.selected(window, cx).map_or(0, |ix| ix + 1);
        if next < self.visible().len() {
            self.select(next, window, cx);
        }
    }

    fn on_select_previous(&mut self, _: &SelectPrevious, window: &mut Window, cx: &mut Context<Self>) {
        match self.selected(window, cx) {
            Some(0) | None => self.focus(window, cx),
            Some(ix) => self.select(ix - 1, window, cx),
        }
    }

    fn on_activate(&mut self, _: &Activate, window: &mut Window, cx: &mut Context<Self>) {
        match self.selected(window, cx).and_then(|ix| self.visible().get(ix).copied()) {
            // On one of the row's own buttons or boxes, Enter is its.
            Some(setting) if self.rows.get(setting.key).is_some_and(|row| !row.is_focused(window)) => cx.propagate(),
            Some(setting) => self.activate(setting, window, cx),
            None => self.activate_search(window, cx),
        }
    }

    /// Enter in the search field: into the first match, or with none,
    /// search the manual.
    fn activate_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.trim().is_empty() {
            return;
        }
        if self.hits.is_empty() {
            cx.emit(SettingsEvent::SearchManual(self.query.trim().to_owned()));
        } else {
            self.select(0, window, cx);
        }
    }

    fn on_back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.is_empty() {
            cx.emit(SettingsEvent::Back);
        } else {
            self.set_query("", window, cx);
            self.focus(window, cx);
        }
    }

    fn on_leave_field(&mut self, _: &LeaveField, window: &mut Window, cx: &mut Context<Self>) {
        // Escape in a dropdown's search field is the dropdown's: it closes.
        if self.dropdown_open(cx) {
            cx.propagate();
            return;
        }
        if let Some(ix) = self.selected(window, cx) {
            self.select(ix, window, cx);
        }
    }

    /// Work `setting`'s control, as Enter on its row does.
    pub fn activate(&mut self, setting: &'static Setting, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only(cx) {
            return;
        }
        match &setting.control {
            Control::Switch => {
                let on = self.value(setting, cx).and_then(|v| v.as_bool()).unwrap_or(false);
                self.write(setting, Some(toml::Value::Boolean(!on)), cx);
            }
            Control::Choice(_) | Control::Options { .. } | Control::Theme { .. } | Control::Font { .. } => {
                self.open_dropdown(setting, window, cx);
            }
            // Its switches are reached with Tab.
            Control::Templates | Control::World | Control::Rules { .. } | Control::Guidelines => {}
            Control::Levels | Control::Fields => self.show_page("Schemas", window, cx),
            Control::Folder => self.choose_folder(setting, cx),
            Control::Cover => self.choose_cover(setting, cx),
            Control::Number(_)
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Lines { .. }
            | Control::Multiline { .. }
            | Control::Date => {
                if let Some(focus) = self.fields.get(setting.key).map(|f| f.focus_handle(cx)) {
                    focus.focus(window, cx);
                }
            }
            Control::Key => {
                let focus = self.key_fields.entry(setting.key).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone();
                focus.focus(window, cx);
                cx.notify();
            }
        }
    }


    fn choose_cover(&mut self, setting: &'static Setting, cx: &mut Context<Self>) {
        let Some(root) = self.source.project_root(cx) else { return };
        crate::export::cover::choose(root, cx, move |this, result, cx| match result {
            Ok(path) => this.write(setting, Some(toml::Value::String(path)), cx),
            Err(e) => this.set_error(setting.key, Some(e), cx),
        });
    }

    /// Whether the unified Schemas tree editor occupies the right pane.
    pub(super) fn showing_schemas(&self, cx: &App) -> bool {
        self.scope == Scope::Novel && self.page == "Schemas" && self.query.trim().is_empty() && !self.read_only(cx)
    }

    /// While the file can't be used, nothing changes.
    fn read_only(&self, cx: &App) -> bool {
        self.source.problem(cx).is_some()
    }

    /// `setting`'s value now; `None` if it has none.
    pub fn value(&self, setting: &Setting, cx: &App) -> Option<toml::Value> {
        super::file::get(&self.source.table(cx), setting.key).cloned()
    }

    /// Change `setting` to `value`; its default removes it from the file.
    pub fn write(&mut self, setting: &'static Setting, value: Option<toml::Value>, cx: &mut Context<Self>) {
        let value = value.filter(|v| !setting.default.is(Some(v)));
        let written = self.source.write(setting.key, value, cx);
        self.set_error(setting.key, written.err(), cx);
    }

    /// Why `key`'s last change wasn't made, to say in its row; `None` if it was.
    pub fn set_error(&mut self, key: &'static str, error: Option<String>, cx: &mut Context<Self>) {
        match error {
            Some(error) => self.errors.insert(key, error.into()),
            None => self.errors.remove(key),
        };
        cx.notify();
    }

    /// Whether `setting` differs from its default, so it is marked and can
    /// be reset.
    pub fn is_changed(&self, setting: &Setting, cx: &App) -> bool {
        let table = self.source.table(cx);
        match &setting.control {
            Control::Rules { enabled } => {
                let named = |key: &str| super::file::get(&table, key).and_then(toml::Value::as_array).is_some_and(|l| !l.is_empty());
                named(setting.key) || named(enabled)
            }
            // Its presets are the way back.
            Control::Levels | Control::Fields | Control::Templates | Control::World => false,
            Control::Folder | Control::Cover
            | Control::Switch
            | Control::Choice(_)
            | Control::Number(_)
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Lines { .. }
            | Control::Multiline { .. }
            | Control::Guidelines
            | Control::Date
            | Control::Key
            | Control::Theme { .. }
            | Control::Font { .. }
            | Control::Options { .. } => setting.is_changed(super::file::get(&table, setting.key)),
        }
    }

    /// Put `setting` back to its default: remove its keys from the file.
    pub fn reset(&mut self, setting: &'static Setting, cx: &mut Context<Self>) {
        for key in setting.keys() {
            if let Err(e) = self.source.write(key, None, cx) {
                self.errors.insert(setting.key, e.into());
                cx.notify();
                return;
            }
        }
        self.errors.remove(setting.key);
        cx.notify();
    }

    /// The search field's focus handle.
    #[cfg(test)]
    pub fn search_focus(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }

    /// `key`'s row's focus handle, once the row has been drawn.
    #[cfg(test)]
    pub fn row_focus(&self, key: &str) -> Option<FocusHandle> {
        self.rows.get(key).cloned()
    }

    /// Why `key`'s last change wasn't made.
    #[cfg(test)]
    pub fn error(&self, key: &str) -> Option<SharedString> {
        self.errors.get(key).cloned()
    }

    /// "Start over": set the broken file aside.
    pub(crate) fn start_over(&mut self, cx: &mut Context<Self>) {
        self.notice = Some(match self.source.start_over(cx) {
            Ok(message) | Err(message) => message.into(),
        });
        self.errors.clear();
        cx.notify();
    }
}

impl Field {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.input {
            FieldInput::Line(input) => input.focus_handle(cx),
            FieldInput::Lines(input) => input.focus_handle(cx),
        }
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
