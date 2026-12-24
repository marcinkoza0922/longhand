//! Searchable font combobox for the scene editor toolbar with grouped,
//! collapsible font families and live typeface sample previews.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::combobox::{Combobox, ComboboxEvent, ComboboxState};
use gpui_kit::*;
use longhand_core::draft::{Properties, edit::Change};

use crate::editor::{SceneEditor, draft::Screen};
use crate::font_picker::{FontDelegate, FontEntry, FontGroup, FontValue, font_names, group_fonts};

/// State for the editor toolbar's font family combobox.
pub(crate) struct ToolbarFontPicker {
    state: Entity<ComboboxState<FontDelegate>>,
    entries: Vec<FontEntry>,
    values: Vec<String>,
    expanded: Rc<RefCell<HashSet<String>>>,
    _subscriptions: Vec<Subscription>,
}

impl SceneEditor {
    pub(super) fn sync_font_picker(&mut self, current: &str, window: &mut Window, cx: &mut Context<Self>) {
        let FontData { builtins, groups, entries, values, selected } = build_font_data(current, cx);
        if let Some(picker) = self.font_picker.as_mut() {
            if picker.state.read(cx).is_open() {
                return;
            }
            let same_options = picker.entries == entries && picker.values == values;
            let state = picker.state.clone();
            if !same_options {
                let expanded = picker.expanded.clone();
                let delegate = FontDelegate::new(builtins, groups, entries.clone(), expanded);
                let weak = cx.weak_entity();
                delegate.set_on_toggle(move |family, window, cx| {
                    let family = family.to_owned();
                    weak.update(cx, |this, cx| {
                        this.toggle_toolbar_font_family(&family, window, cx);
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
        let weak = cx.weak_entity();
        delegate.set_on_toggle(move |family, window, cx| {
            let family = family.to_owned();
            weak.update(cx, |this, cx| {
                this.toggle_toolbar_font_family(&family, window, cx);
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
        let confirm =
            cx.subscribe_in(&state, window, move |this, _, event: &ComboboxEvent<FontDelegate>, window, cx| {
                let ComboboxEvent::Confirm(values) = event else { return };
                let Some(FontValue::Option(ix)) = values.first() else { return };
                let Some(font) = this.toolbar_font_value(*ix) else { return };
                let mut p = Properties::default();
                if !p.set("font", &font) {
                    return;
                }
                Screen::remember(&p, cx);
                this.format_draft(&Change::Character(p), window, cx);
                this.focus(window, cx);
            });
        let dismiss = cx.subscribe_in(&state, window, move |_, cb, _: &DismissEvent, window, cx| {
            let cb = cb.clone();
            cx.defer_in(window, move |this, window, cx| {
                if cb.focus_handle(cx).is_focused(window) {
                    this.focus(window, cx);
                }
            });
        });
        self.font_picker =
            Some(ToolbarFontPicker { state, entries, values, expanded, _subscriptions: vec![confirm, dismiss] });
    }

    fn toggle_toolbar_font_family(&mut self, family: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.font_picker.as_ref() else { return };
        {
            let mut expanded = picker.expanded.borrow_mut();
            if !expanded.remove(family) {
                expanded.insert(family.to_owned());
            }
        }
        let current = self.toolbar_state.as_ref().map_or("", |c| c.value("font"));
        let fallback = super::super::prose_font(cx);
        let active = if current.is_empty() { fallback.as_ref() } else { current };
        let FontData { builtins, groups, entries, .. } = build_font_data(active, cx);
        let expanded = picker.expanded.clone();
        let state = picker.state.clone();
        let delegate = FontDelegate::new(builtins, groups, entries, expanded);
        let weak = cx.weak_entity();
        delegate.set_on_toggle(move |family, window, cx| {
            let family = family.to_owned();
            weak.update(cx, |this, cx| {
                this.toggle_toolbar_font_family(&family, window, cx);
            })
            .ok();
        });
        state.update(cx, |cb, cx| {
            cb.set_items(delegate, window, cx);
            cx.notify();
        });
    }

    fn toolbar_font_value(&self, ix: usize) -> Option<String> {
        self.font_picker.as_ref()?.values.get(ix).cloned()
    }

    pub(super) fn render_font_picker(&self, current: &str) -> AnyElement {
        let Some(picker) = self.font_picker.as_ref() else { return div().into_any_element() };
        div()
            .w(px(136.))
            .child(
                Combobox::new(&picker.state)
                    .small()
                    .menu_width(px(420.))
                    .placeholder(current.to_owned())
                    .search_placeholder("Search fonts…"),
            )
            .into_any_element()
    }
}

struct FontData {
    builtins: Vec<(usize, FontEntry)>,
    groups: Vec<(FontGroup, Vec<usize>)>,
    entries: Vec<FontEntry>,
    values: Vec<String>,
    selected: Option<usize>,
}

fn build_font_data(current: &str, cx: &mut App) -> FontData {
    let mut entries: Vec<FontEntry> = Vec::new();
    let mut values: Vec<String> = Vec::new();
    let mut builtins: Vec<(usize, FontEntry)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for font in Screen::current(cx).fonts.into_iter().chain([crate::assets::BOOK_FONT.to_owned()]) {
        if seen.insert(font.clone()) {
            let entry = FontEntry { label: font.clone().into(), preview_font: Some(font.clone().into()) };
            builtins.push((entries.len(), entry.clone()));
            entries.push(entry);
            values.push(font);
        }
    }

    let installed = font_names(cx);
    let raw_groups = group_fonts(&installed, crate::assets::BOOK_FONT);
    let mut groups: Vec<(FontGroup, Vec<usize>)> = Vec::new();
    for group in raw_groups {
        let mut indices = Vec::with_capacity(group.members.len());
        for name in &group.members {
            let ix = entries.len();
            entries.push(FontEntry { label: name.clone().into(), preview_font: Some(name.clone().into()) });
            values.push(name.clone());
            indices.push(ix);
        }
        groups.push((group, indices));
    }

    let mut selected = if current == "Mixed" || current.is_empty() {
        None
    } else {
        values.iter().position(|name| name == current)
    };
    if selected.is_none() && current != "Mixed" && !current.is_empty() {
        let ix = entries.len();
        let missing = FontEntry { label: current.to_owned().into(), preview_font: None };
        builtins.push((ix, missing.clone()));
        entries.push(missing);
        values.push(current.to_owned());
        selected = Some(ix);
    }

    FontData { builtins, groups, entries, values, selected }
}
