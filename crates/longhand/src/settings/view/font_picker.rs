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
use crate::font_picker::{FontDelegate, FontOptions, FontValue};
use crate::settings::registry::{Setting, same};

/// A setting's font combobox state and metadata.
pub(super) struct FontPicker {
    state: Entity<ComboboxState<FontDelegate>>,
    data: FontData,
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
        if self.font_pickers.get(setting.key).is_some_and(|p| p.state.read(cx).is_open()) {
            return;
        }
        let data = build_font_data(setting, absent, current.as_ref(), self, cx);
        let selected = data.selected;
        if let Some(picker) = self.font_pickers.get_mut(setting.key) {
            if !same(picker.data.missing.as_ref(), data.missing.as_ref()) {
                let delegate = font_delegate(setting, data.options.clone(), picker.expanded.clone(), cx);
                picker.state.update(cx, |cb, cx| cb.set_items(delegate, window, cx));
                picker.data = data;
            }
            picker.data.options.sync_selection(&picker.state, Some(selected), &picker.expanded.borrow(), window, cx);
            return;
        }

        let expanded = Rc::new(RefCell::new(HashSet::new()));
        let delegate = font_delegate(setting, data.options.clone(), expanded.clone(), cx);
        let state = cx.new(|cx| {
            let mut cb = ComboboxState::new(delegate, vec![], window, cx).searchable(true);
            cb.set_selected_values(&[FontValue::Option(selected)], window, cx);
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
            .insert(setting.key, FontPicker { state, data, expanded, _subscriptions: vec![confirm, dismiss] });
    }

    fn toggle_font_family(
        &mut self,
        setting: &'static Setting,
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
        let delegate = font_delegate(setting, picker.data.options.clone(), picker.expanded.clone(), cx);
        picker.state.update(cx, |cb, cx| cb.set_items(delegate, window, cx));
    }

    fn font_option_value(&self, setting: &Setting, ix: usize) -> Option<Option<toml::Value>> {
        let data = &self.font_pickers.get(setting.key)?.data;
        if ix == data.bundled {
            Some(None)
        } else if ix == data.system {
            Some(Some(toml::Value::String(crate::assets::SYSTEM_SERIF.into())))
        } else if ix == data.selected && data.missing.is_some() {
            Some(data.missing.clone())
        } else {
            Some(Some(toml::Value::String(data.options.label(ix)?.to_string())))
        }
    }

    #[cfg(test)]
    pub(super) fn font_picker_title(&self, key: &str, cx: &App) -> Option<SharedString> {
        let picker = self.font_pickers.get(key)?;
        let FontValue::Option(ix) = picker.state.read(cx).selected_value()?;
        Some(picker.data.options.label(ix)?.clone())
    }

    pub(super) fn font_picker_open(&self, cx: &App) -> bool {
        self.font_pickers.values().any(|p| p.state.read(cx).is_open())
    }

    pub(super) fn font_picker_row_open(&self, key: &str, cx: &App) -> bool {
        self.font_pickers.get(key).is_some_and(|p| p.state.read(cx).is_open())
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
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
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

fn font_delegate(
    setting: &'static Setting,
    options: FontOptions,
    expanded: Rc<RefCell<HashSet<String>>>,
    cx: &Context<SettingsView>,
) -> FontDelegate {
    let delegate = FontDelegate::new(options, expanded);
    let weak = cx.weak_entity();
    delegate.set_on_toggle(move |family, window, cx| {
        weak.update(cx, |this, cx| this.toggle_font_family(setting, family, window, cx)).ok();
    });
    delegate
}

struct FontData {
    options: FontOptions,
    bundled: usize,
    system: usize,
    selected: usize,
    missing: Option<toml::Value>,
}

fn build_font_data(
    setting: &'static Setting,
    absent: &'static str,
    current: Option<&toml::Value>,
    view: &SettingsView,
    cx: &mut App,
) -> FontData {
    let mut options = FontOptions::new(absent, cx);
    let bundled = options.add(absent.into(), Some(crate::assets::BOOK_FONT.into()));
    let system = options.add("The system's serif".into(), Some(crate::assets::SYSTEM_SERIF.into()));
    let mut missing = None;
    let selected = match current {
        None => bundled,
        Some(value) if value.as_str() == Some(absent) => bundled,
        Some(value) if value.as_str() == Some(crate::assets::SYSTEM_SERIF) => system,
        Some(value) => value.as_str().and_then(|name| options.installed_position(name)).unwrap_or_else(|| {
            missing = Some(value.clone());
            options.add(view.label(setting, Some(value), cx).into(), None)
        }),
    };
    FontData { options, bundled, system, selected, missing }
}
