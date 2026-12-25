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
use crate::font_picker::{FontDelegate, FontOptions, FontValue};

/// State for the editor toolbar's font family combobox.
pub(crate) struct ToolbarFontPicker {
    state: Entity<ComboboxState<FontDelegate>>,
    options: FontOptions,
    recent: Vec<String>,
    missing: Option<String>,
    expanded: Rc<RefCell<HashSet<String>>>,
    _subscriptions: Vec<Subscription>,
}

impl SceneEditor {
    pub(super) fn sync_font_picker(&mut self, current: &str, window: &mut Window, cx: &mut Context<Self>) {
        let recent = cx.try_global::<Screen>().map_or(&[][..], |s| s.fonts.as_slice());
        let active = (!current.is_empty() && current != "Mixed").then_some(current);
        if let Some(picker) = &self.font_picker {
            if picker.state.read(cx).is_open() {
                return;
            }
            let selected = active.and_then(|name| picker.options.position(name));
            // A font change normally changes only the selection. Missing
            // faces have their own temporary shortcut, removed on leaving.
            if picker.recent == recent
                && picker.missing.as_deref().is_none_or(|font| Some(font) == active)
                && (active.is_none() || selected.is_some())
            {
                picker.options.sync_selection(&picker.state, selected, &picker.expanded.borrow(), window, cx);
                return;
            }
        }
        let recent = recent.to_vec();
        let mut options = FontOptions::new(crate::assets::BOOK_FONT, cx);
        let mut seen = HashSet::new();
        for name in recent.iter().map(String::as_str).chain([crate::assets::BOOK_FONT]) {
            if seen.insert(name) {
                let label = SharedString::from(name.to_owned());
                options.add(label.clone(), Some(label));
            }
        }
        let mut missing = None;
        let selected = active.map(|name| {
            options.position(name).unwrap_or_else(|| {
                missing = Some(name.to_owned());
                options.add(name.to_owned().into(), None)
            })
        });
        let expanded = self.font_picker.as_ref().map(|p| p.expanded.clone()).unwrap_or_default();
        let delegate = self.font_delegate(options.clone(), expanded.clone(), cx);
        if let Some(picker) = &mut self.font_picker {
            picker.options = options;
            picker.recent = recent;
            picker.missing = missing;
            picker.state.update(cx, |cb, cx| cb.set_items(delegate, window, cx));
            picker.options.sync_selection(&picker.state, selected, &picker.expanded.borrow(), window, cx);
            return;
        }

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
                if !p.set("font", font) {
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
        self.font_picker = Some(ToolbarFontPicker {
            state,
            options,
            recent,
            missing,
            expanded,
            _subscriptions: vec![confirm, dismiss],
        });
    }

    fn toggle_toolbar_font_family(&mut self, family: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.font_picker.as_ref() else { return };
        {
            let mut expanded = picker.expanded.borrow_mut();
            if !expanded.remove(family) {
                expanded.insert(family.to_owned());
            }
        }
        let delegate = self.font_delegate(picker.options.clone(), picker.expanded.clone(), cx);
        picker.state.update(cx, |cb, cx| cb.set_items(delegate, window, cx));
    }

    fn font_delegate(
        &self,
        options: FontOptions,
        expanded: Rc<RefCell<HashSet<String>>>,
        cx: &Context<Self>,
    ) -> FontDelegate {
        let delegate = FontDelegate::new(options, expanded);
        let weak = cx.weak_entity();
        delegate.set_on_toggle(move |family, window, cx| {
            let family = family.to_owned();
            weak.update(cx, |this, cx| {
                this.toggle_toolbar_font_family(&family, window, cx);
            })
            .ok();
        });
        delegate
    }

    fn toolbar_font_value(&self, ix: usize) -> Option<&str> {
        Some(self.font_picker.as_ref()?.options.label(ix)?.as_ref())
    }

    pub(super) fn render_font_picker(&self, current: &str, cx: &Context<Self>) -> AnyElement {
        let Some(picker) = self.font_picker.as_ref() else { return div().into_any_element() };
        let keep_selection = cx.listener(|this, _, window, cx| {
            let Some(cb) = this.font_picker.as_ref().map(|p| p.state.clone()) else { return };
            cx.defer_in(window, move |this, _, cx| {
                if cb.read(cx).is_open() {
                    let focus = cb.read(cx).focus_handle(cx);
                    this.keep_selection_with(Some(focus), cx);
                }
            });
        });
        div()
            .w(px(136.))
            .capture_any_mouse_up(keep_selection)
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
