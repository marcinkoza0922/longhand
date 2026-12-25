//! Choices, a source's options, themes and fonts as dropdowns: each
//! setting's select, made when its row is first drawn and kept to the
//! setting's value and the values it can take. Themes and fonts can be
//! searched, and are previewed as the keyboard moves through them; the menu
//! closing without a choice puts the old one back.

use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectHighlight, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex};
use gpui_kit::*;

use super::SettingsView;
use super::controls::value_label;
use crate::settings::registry::{Control, Setting, same};

/// A setting's dropdown.
pub(super) struct Dropdown {
    state: Entity<SelectState<SearchableVec<Entry>>>,
    /// What it was last given, to see when that changes.
    entries: Vec<Entry>,
    _subscriptions: Vec<Subscription>,
}

/// A value in a dropdown, with what its row says.
#[derive(Clone, PartialEq)]
pub(super) struct Entry {
    /// Its place among the entries: the select's value for it.
    ix: usize,
    label: SharedString,
    /// Muted text after the label: a theme's mode and collection.
    detail: Option<SharedString>,
    /// What choosing it writes; `None` removes the setting.
    value: Option<toml::Value>,
}

impl SelectItem for Entry {
    type Value = usize;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn render(&self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        h_flex()
            .gap_2()
            .min_w_0()
            .child(div().flex_none().child(self.label.clone()))
            .children(
                self.detail
                    .clone()
                    .map(|d| div().min_w_0().truncate().text_xs().text_color(cx.theme().muted_foreground).child(d)),
            )
    }

    fn value(&self) -> &usize {
        &self.ix
    }

    /// Every word of the query in the label or the detail: "gruv hard".
    fn matches(&self, query: &str) -> bool {
        let text = match &self.detail {
            Some(detail) => format!("{} {detail}", self.label).to_lowercase(),
            None => self.label.to_lowercase(),
        };
        query.to_lowercase().split_whitespace().all(|word| text.contains(word))
    }
}

pub(crate) use crate::font_picker::font_names;

/// Whether choosing among `setting`'s values previews them.
fn previews(setting: &Setting) -> bool {
    matches!(setting.control, Control::Theme { .. } | Control::Font { .. })
}

impl SettingsView {
    /// Make `setting`'s dropdown if it has none, and keep it to the
    /// setting's value and values, unless its menu is open.
    pub(super) fn sync_dropdown(&mut self, setting: &'static Setting, window: &mut Window, cx: &mut Context<Self>) {
        if let Control::Font { absent } = setting.control {
            self.sync_font_picker(setting, absent, window, cx);
            return;
        }
        let current = self.value(setting, cx);
        let (entries, selected) = self.entries(setting, current.as_ref(), cx);
        let Some(dropdown) = self.dropdowns.get_mut(setting.key) else {
            let dropdown = self.make_dropdown(setting, entries, selected, window, cx);
            self.dropdowns.insert(setting.key, dropdown);
            return;
        };
        let state = dropdown.state.clone();
        if state.read(cx).is_open() {
            return;
        }
        if dropdown.entries != entries {
            dropdown.entries = entries.clone();
            state.update(cx, |select, cx| select.set_items(SearchableVec::new(entries), window, cx));
        }
        if state.read(cx).selected_value() != selected.as_ref() {
            state.update(cx, |select, cx| match selected {
                Some(ix) => select.set_selected_value(&ix, window, cx),
                None => select.set_selected_index(None, window, cx),
            });
        }
    }

    fn make_dropdown(
        &mut self,
        setting: &'static Setting,
        entries: Vec<Entry>,
        selected: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Dropdown {
        let searchable = previews(setting) || entries.len() > 12;
        let items = SearchableVec::new(entries.clone());
        let state = cx.new(|cx| {
            let mut select = SelectState::new(items, None, window, cx).searchable(searchable);
            if let Some(ix) = selected {
                select.set_selected_value(&ix, window, cx);
            }
            select
        });
        let confirm = cx.subscribe_in(&state, window, move |this, _, event: &SelectEvent<SearchableVec<Entry>>, _, cx| {
            let SelectEvent::Confirm(Some(ix)) = event else { return };
            let Some(value) = this.entry_value(setting, *ix) else { return };
            if previews(setting) {
                // Before the write: ending a preview puts back what was there.
                this.source.preview(setting.key, None, cx);
            }
            this.write(setting, value, cx);
        });
        let highlight = cx.subscribe_in(&state, window, move |this, _, event: &SelectHighlight<usize>, _, cx| {
            let SelectHighlight(Some(ix)) = event else { return };
            if previews(setting)
                && let Some(value) = this.entry_value(setting, *ix)
            {
                this.source.preview(setting.key, Some(value), cx);
            }
        });
        let dismiss = cx.subscribe_in(&state, window, move |this, select, _: &DismissEvent, window, cx| {
            if previews(setting) {
                this.source.preview(setting.key, None, cx);
            }
            // The keyboard back on the row, where Up and Down move between
            // settings, once the select has taken it back for its button.
            let select = select.clone();
            cx.defer_in(window, move |this, window, cx| {
                if select.focus_handle(cx).is_focused(window)
                    && let Some(row) = this.rows.get(setting.key).cloned()
                {
                    row.focus(window, cx);
                    cx.notify();
                }
            });
        });
        Dropdown { state, entries, _subscriptions: vec![confirm, highlight, dismiss] }
    }

    /// What `key`'s dropdown shows chosen.
    #[cfg(test)]
    pub fn dropdown_title(&self, key: &str, cx: &App) -> Option<SharedString> {
        if let Some(title) = self.font_picker_title(key, cx) {
            return Some(title);
        }
        let dropdown = self.dropdowns.get(key)?;
        let ix = *dropdown.state.read(cx).selected_value()?;
        Some(dropdown.entries.get(ix)?.label.clone())
    }

    /// Whether a dropdown's menu is open.
    pub(super) fn dropdown_open(&self, cx: &App) -> bool {
        self.dropdowns.values().any(|d| d.state.read(cx).is_open()) || self.font_picker_open(cx)
    }

    /// Whether `key`'s dropdown or font picker menu is open. Used so the row
    /// stays active on the first frame the popup mounts, before its focus
    /// handle is in the dispatch tree.
    pub(super) fn row_dropdown_open(&self, key: &str, cx: &App) -> bool {
        self.dropdowns.get(key).is_some_and(|d| d.state.read(cx).is_open())
            || self.font_picker_row_open(key, cx)
    }

    /// What the entry at `ix` of `setting`'s dropdown writes.
    fn entry_value(&self, setting: &Setting, ix: usize) -> Option<Option<toml::Value>> {
        let entry = self.dropdowns.get(setting.key)?.entries.get(ix)?;
        Some(entry.value.clone())
    }

    /// The values `setting` can take, as a dropdown's entries, and which of
    /// them it has now. A value that isn't among them (a theme since
    /// removed) is added at the end, so the dropdown still shows it.
    fn entries(&self, setting: &Setting, current: Option<&toml::Value>, cx: &mut App) -> (Vec<Entry>, Option<usize>) {
        let mut values: Vec<(SharedString, Option<SharedString>, Option<toml::Value>)> = Vec::new();
        match &setting.control {
            Control::Choice(choices) => {
                for c in *choices {
                    values.push((self.choice_label(setting, c.label, c.value, cx).into(), None, c.value.to_value()));
                }
            }
            Control::Options { absent } => {
                values.push(((*absent).into(), None, None));
                values.extend(self.source.options(setting.key, cx).into_iter().map(|(label, value)| (label, None, Some(value))));
            }
            Control::Theme { absent, offer_absent } => {
                if *offer_absent {
                    values.push(((*absent).into(), Some("Light and dark themes".into()), None));
                }
                for theme in crate::theme::list(cx) {
                    let detail = theme.detail();
                    let value = toml::Value::String(theme.name.to_string());
                    values.push((theme.name.clone(), Some(detail.into()), Some(value)));
                }
            }
            Control::Font { absent } => {
                values.push(((*absent).into(), None, None));
                values.push(("The system's serif".into(), None, Some(toml::Value::String(crate::assets::SYSTEM_SERIF.into()))));
                let fonts = font_names(cx);
                values.extend(fonts.iter().filter(|f| *f != absent).map(|f| {
                    (f.clone().into(), None, Some(toml::Value::String(f.clone())))
                }));
            }
            Control::Switch
            | Control::Number(_)
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Lines { .. }
            | Control::Date
            | Control::Key
            | Control::Rules { .. }
            | Control::Folder
            | Control::Cover
            | Control::Fields | Control::Templates | Control::Levels | Control::World
            | Control::Multiline { .. } | Control::Guidelines => {}
        }
        let mut selected = match &setting.control {
            Control::Font { absent } if current.and_then(toml::Value::as_str) == Some(*absent) => Some(0),
            Control::Choice(choices) => choices.iter().position(|c| c.value.is(current)),
            Control::Switch
            | Control::Number(_)
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Lines { .. }
            | Control::Date
            | Control::Key
            | Control::Theme { .. }
            | Control::Font { .. }
            | Control::Options { .. }
            | Control::Rules { .. }
            | Control::Folder
            | Control::Cover
            | Control::Fields | Control::Templates | Control::Levels | Control::World
            | Control::Multiline { .. } | Control::Guidelines => values.iter().position(|(_, _, value)| same(value.as_ref(), current)),
        };
        if selected.is_none()
            && let Some(current) = current
        {
            selected = Some(values.len());
            values.push((self.label(setting, Some(current), cx).into(), None, Some(current.clone())));
        }
        let entries =
            values.into_iter().enumerate().map(|(ix, (label, detail, value))| Entry { ix, label, detail, value }).collect();
        (entries, selected)
    }

    /// Open `setting`'s dropdown, as Enter on its row does.
    pub(super) fn open_dropdown(&mut self, setting: &'static Setting, window: &mut Window, cx: &mut Context<Self>) {
        if let Control::Font { absent } = setting.control {
            self.open_font_picker(setting, absent, window, cx);
            return;
        }
        if !self.dropdowns.contains_key(setting.key) {
            self.sync_dropdown(setting, window, cx);
        }
        if let Some(dropdown) = self.dropdowns.get(setting.key) {
            dropdown.state.update(cx, |select, cx| select.open(window, cx));
        }
    }

    /// `setting`'s dropdown, as its row shows it.
    pub(super) fn render_dropdown(&self, setting: &'static Setting, read_only: bool) -> AnyElement {
        if matches!(setting.control, Control::Font { .. }) {
            return self.render_font_picker(setting, read_only);
        }
        let Some(dropdown) = self.dropdowns.get(setting.key) else { return div().into_any_element() };
        let (width, menu_width) = match setting.control {
            Control::Theme { .. } => (px(240.), px(360.)),
            Control::Font { .. } => (px(240.), px(280.)),
            Control::Switch
            | Control::Choice(_)
            | Control::Number(_)
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Lines { .. }
            | Control::Date
            | Control::Key
            | Control::Options { .. }
            | Control::Rules { .. }
            | Control::Folder
            | Control::Cover
            | Control::Fields | Control::Templates | Control::Levels | Control::World
            | Control::Multiline { .. } | Control::Guidelines => (px(200.), px(240.)),
        };
        div()
            .w(width)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .child(
                Select::new(&dropdown.state)
                    .small()
                    .menu_width(menu_width)
                    .placeholder(value_label(setting, None))
                    .accessibility_label(setting.name)
                    .search_placeholder(format!("Search {}", setting.name.to_lowercase()))
                    .disabled(read_only),
            )
            .into_any_element()
    }
}
