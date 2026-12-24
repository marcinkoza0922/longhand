//! Searchable font combobox with grouped, collapsible font families and live
//! typeface sample previews.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::combobox::{Combobox, ComboboxEvent, ComboboxState};
use gpui_kit::*;

use super::SettingsView;
use super::controls::value_label;
use crate::font_picker::{FontDelegate, FontEntry, FontGroup, FontValue, font_names, group_fonts};
use crate::settings::registry::{Setting, same};

/// A setting's font combobox state and metadata.
pub(super) struct FontPicker {
    state: Entity<ComboboxState<FontDelegate>>,
    entries: Vec<FontEntry>,
    values: Vec<Option<toml::Value>>,
    expanded: Rc<RefCell<HashSet<String>>>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    pub(super) fn sync_font_picker(
        &mut self,
        setting: &'static Setting,
        absent: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.value(setting, cx);
        let FontData { builtins, groups, entries, values, selected } =
            build_font_data(setting, absent, current.as_ref(), self, cx);
        if let Some(picker) = self.font_pickers.get_mut(setting.key) {
            if picker.state.read(cx).is_open() {
                return;
            }
            let same_options = picker.entries == entries
                && picker.values.len() == values.len()
                && picker.values.iter().zip(&values).all(|(a, b)| same(a.as_ref(), b.as_ref()));
            let state = picker.state.clone();
            if !same_options {
                let expanded = picker.expanded.clone();
                let delegate = FontDelegate::new(builtins, groups, entries.clone(), expanded);
                let weak_ws = cx.entity().downgrade();
                delegate.set_on_toggle(move |family, window, cx| {
                    let family = family.to_owned();
                    weak_ws
                        .update(cx, |this, cx| {
                            this.toggle_font_family(setting, absent, &family, window, cx);
                        })
                        .ok();
                });
                picker.entries = entries;
                picker.values = values;
                state.update(cx, |cb, cx| cb.set_items(delegate, window, cx));
            }
            let target = selected.map(FontValue::Option);
            if state.read(cx).selected_value() != target {
                state.update(cx, |cb, cx| match target {
                    Some(v) => cb.set_selected_values(&[v], window, cx),
                    None => cb.clear_selection(cx),
                });
            }
            return;
        }

        let expanded = Rc::new(RefCell::new(HashSet::new()));
        let delegate = FontDelegate::new(builtins, groups, entries.clone(), expanded.clone());
        let weak_ws = cx.entity().downgrade();
        delegate.set_on_toggle(move |family, window, cx| {
            let family = family.to_owned();
            weak_ws
                .update(cx, |this, cx| {
                    this.toggle_font_family(setting, absent, &family, window, cx);
                })
                .ok();
        });
        let state = cx.new(|cx| {
            let mut cb = ComboboxState::new(delegate, vec![], window, cx).searchable(true);
            if let Some(ix) = selected {
                cb.set_selected_values(&[FontValue::Option(ix)], window, cx);
            }
            cb
        });
        let confirm = cx.subscribe_in(&state, window, move |this, _, event: &ComboboxEvent<FontDelegate>, _, cx| {
            let ComboboxEvent::Confirm(values) = event else { return };
            let Some(FontValue::Option(ix)) = values.first() else { return };
            let Some(value) = this.font_option_value(setting, *ix) else { return };
            this.source.preview(setting.key, None, cx);
            this.write(setting, value, cx);
        });
        let dismiss = cx.subscribe_in(&state, window, move |this, cb, _: &DismissEvent, window, cx| {
            this.source.preview(setting.key, None, cx);
            let cb = cb.clone();
            cx.defer_in(window, move |this, window, cx| {
                if cb.focus_handle(cx).is_focused(window)
                    && let Some(row) = this.rows.get(setting.key).cloned()
                {
                    row.focus(window, cx);
                    cx.notify();
                }
            });
        });
        self.font_pickers
            .insert(setting.key, FontPicker { state, entries, values, expanded, _subscriptions: vec![confirm, dismiss] });
    }

    fn toggle_font_family(
        &mut self,
        setting: &'static Setting,
        absent: &'static str,
        family: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(picker) = self.font_pickers.get(setting.key) else { return };
        {
            let mut expanded = picker.expanded.borrow_mut();
            if !expanded.remove(family) {
                expanded.insert(family.to_owned());
            }
        }
        let current = self.value(setting, cx);
        let FontData { builtins, groups, entries, .. } =
            build_font_data(setting, absent, current.as_ref(), self, cx);
        let expanded = picker.expanded.clone();
        let state = picker.state.clone();
        let delegate = FontDelegate::new(builtins, groups, entries, expanded);
        let weak_ws = cx.entity().downgrade();
        delegate.set_on_toggle(move |family, window, cx| {
            let family = family.to_owned();
            weak_ws
                .update(cx, |this, cx| {
                    this.toggle_font_family(setting, absent, &family, window, cx);
                })
                .ok();
        });
        state.update(cx, |cb, cx| {
            cb.set_items(delegate, window, cx);
            cx.notify();
        });
    }

    fn font_option_value(&self, setting: &Setting, ix: usize) -> Option<Option<toml::Value>> {
        self.font_pickers.get(setting.key)?.values.get(ix).cloned()
    }

    #[cfg(test)]
    pub(super) fn font_picker_title(&self, key: &str, cx: &App) -> Option<SharedString> {
        let picker = self.font_pickers.get(key)?;
        let FontValue::Option(ix) = picker.state.read(cx).selected_value()?;
        Some(picker.entries.get(ix)?.label.clone())
    }

    pub(super) fn font_picker_open(&self, cx: &App) -> bool {
        self.font_pickers.values().any(|p| p.state.read(cx).is_open())
    }

    pub(super) fn open_font_picker(
        &mut self,
        setting: &'static Setting,
        absent: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.font_pickers.contains_key(setting.key) {
            self.sync_font_picker(setting, absent, window, cx);
        }
        if let Some(picker) = self.font_pickers.get(setting.key) {
            picker.state.update(cx, |cb, cx| cb.open(window, cx));
        }
    }

    pub(super) fn render_font_picker(&self, setting: &'static Setting, read_only: bool) -> AnyElement {
        let Some(picker) = self.font_pickers.get(setting.key) else { return div().into_any_element() };
        div()
            .w(px(240.))
            .child(
                Combobox::new(&picker.state)
                    .small()
                    .menu_width(px(420.))
                    .placeholder(value_label(setting, None))
                    .search_placeholder("Search fonts…")
                    .disabled(read_only),
            )
            .into_any_element()
    }
}

struct FontData {
    builtins: Vec<(usize, FontEntry)>,
    groups: Vec<(FontGroup, Vec<usize>)>,
    entries: Vec<FontEntry>,
    values: Vec<Option<toml::Value>>,
    selected: Option<usize>,
}

fn build_font_data(
    setting: &'static Setting,
    absent: &'static str,
    current: Option<&toml::Value>,
    view: &SettingsView,
    cx: &mut App,
) -> FontData {
    let mut entries: Vec<FontEntry> = Vec::new();
    let mut values: Vec<Option<toml::Value>> = Vec::new();
    let mut builtins: Vec<(usize, FontEntry)> = Vec::new();

    let bundled = FontEntry { label: absent.into(), preview_font: Some(crate::assets::BOOK_FONT.into()) };
    builtins.push((entries.len(), bundled.clone()));
    entries.push(bundled);
    values.push(None);

    let system_serif = FontEntry {
        label: "The system's serif".into(),
        preview_font: Some(crate::assets::SYSTEM_SERIF.into()),
    };
    builtins.push((entries.len(), system_serif.clone()));
    entries.push(system_serif);
    values.push(Some(toml::Value::String(crate::assets::SYSTEM_SERIF.into())));

    let installed = font_names(cx);
    let raw_groups = group_fonts(&installed, absent);
    let mut groups: Vec<(FontGroup, Vec<usize>)> = Vec::new();
    for group in raw_groups {
        let mut indices = Vec::with_capacity(group.members.len());
        for name in &group.members {
            let ix = entries.len();
            entries.push(FontEntry { label: name.clone().into(), preview_font: Some(name.clone().into()) });
            values.push(Some(toml::Value::String(name.clone())));
            indices.push(ix);
        }
        groups.push((group, indices));
    }

    let mut selected = if current.and_then(toml::Value::as_str) == Some(absent) {
        Some(0)
    } else {
        values.iter().position(|val| same(val.as_ref(), current))
    };
    if selected.is_none()
        && let Some(current) = current
    {
        let ix = entries.len();
        let label: SharedString = view.label(setting, Some(current), cx).into();
        let missing = FontEntry { label, preview_font: None };
        builtins.push((ix, missing.clone()));
        entries.push(missing);
        values.push(Some(current.clone()));
        selected = Some(ix);
    }

    FontData { builtins, groups, entries, values, selected }
}
