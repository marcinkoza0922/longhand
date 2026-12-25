//! View and Edit modes on a Codex [`EntitySheet`]: mode transitions,
//! content detection, keyboard scrolling in View mode, and the header toggle.

use std::collections::BTreeMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::*;
use longhand_core::entity::{ALIASES_KEY, FIRST_NAME_KEY, LAST_NAME_KEY};

use super::{Control, EntitySheet, EntitySheetEvent, PageDown, PageUp, ScrollDown, ScrollUp, ToggleEditMode};

/// Whether a Codex entry is being read as a clean dossier or edited as a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetMode {
    View,
    Edit,
}

const SCROLL_STEP: f32 = 48.;
const PAGE_FALLBACK: f32 = 360.;

impl EntitySheet {
    /// Current display mode (`Edit` always for typed notes).
    pub fn mode(&self) -> SheetMode {
        if self.note.is_some() { SheetMode::Edit } else { self.mode }
    }

    /// Whether this sheet is currently rendering in read-only View mode.
    pub fn is_view_mode(&self) -> bool {
        self.note.is_none() && self.mode == SheetMode::View
    }

    /// Whether this entry has any content beyond its name (and auto-split
    /// first/last name parts), used to decide whether opening it starts in
    /// View mode or Edit mode.
    pub fn has_meaningful_content(&self, cx: &App) -> bool {
        if !self.prose(cx).trim().is_empty()
            || !self.others.is_empty()
            || !self.meta.changes.is_empty()
            || !self.knowledge.subject_facts.is_empty()
            || !self.knowledge.knowledge.is_empty()
            || self.knowledge.structured_sections.values().any(|v| !v.is_empty())
            || !self.travel.routes.is_empty()
            || !self.travel.warnings.is_empty()
        {
            return true;
        }
        self.fields.iter().any(|field| {
            !matches!(field.def.key.as_str(), FIRST_NAME_KEY | LAST_NAME_KEY) && self.field_has_value(field)
        })
    }

    /// Choose the initial mode after the workspace finishes attaching
    /// knowledge, travel, and targets: populated Codex entries open in View
    /// mode, while blank entries open directly in Edit mode.
    pub fn enter_initial_mode(&mut self, cx: &mut Context<Self>) {
        if self.note.is_some() {
            return;
        }
        let target = if self.has_meaningful_content(cx) { SheetMode::View } else { SheetMode::Edit };
        self.apply_mode(target, false, cx);
    }

    /// Snapshot each alias row's `uid → trimmed value` at the start of an edit
    /// session so in-place alias renames can be identified when clicking Done.
    pub(super) fn capture_alias_origins(&mut self, cx: &App) {
        self.alias_origins.clear();
        let Some(field) = self.fields.iter().find(|f| f.def.key == ALIASES_KEY) else { return };
        let Control::List(items) = &field.control else { return };
        for item in items {
            let val = item.input.read(cx).value().trim().to_owned();
            if !val.is_empty() {
                self.alias_origins.insert(item.uid, val);
            }
        }
    }

    /// Map of `old_alias → new_alias` for alias rows edited in place during
    /// the current Edit session.
    pub fn alias_renames(&self, cx: &App) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        let Some(field) = self.fields.iter().find(|f| f.def.key == ALIASES_KEY) else { return out };
        let Control::List(items) = &field.control else { return out };
        for item in items {
            if let Some(old) = self.alias_origins.get(&item.uid) {
                let next = item.input.read(cx).value().trim().to_owned();
                if !next.is_empty() && &next != old {
                    out.insert(old.clone(), next);
                }
            }
        }
        out
    }

    /// Switch explicitly between View and Edit mode (no-op for typed notes).
    pub fn set_mode(&mut self, mode: SheetMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.note.is_some() || self.mode == mode {
            return;
        }
        self.apply_mode(mode, true, cx);
        match mode {
            SheetMode::View => self.view_focus.focus(window, cx),
            SheetMode::Edit => {
                if self.fields_collapsed {
                    self.focus(window, cx);
                } else {
                    self.focus_fields(window, cx);
                }
            }
        }
    }

    /// Apply mode state without moving focus (used on initial open and before
    /// a caller moves focus to a specific field or prose).
    pub(super) fn apply_mode(&mut self, mode: SheetMode, emit: bool, cx: &mut Context<Self>) {
        if self.note.is_some() {
            return;
        }
        let prev = self.mode;
        if mode == SheetMode::View {
            self.editing_change = None;
            self.route_draft = None;
        } else {
            self.capture_alias_origins(cx);
        }
        self.mode = mode;
        let read_only = mode == SheetMode::View;
        self.body.update(cx, |body, cx| body.set_read_only(read_only, cx));
        if emit && prev != mode {
            match mode {
                SheetMode::Edit => cx.emit(EntitySheetEvent::EditStarted),
                SheetMode::View => cx.emit(EntitySheetEvent::EditFinished),
            }
        }
        cx.notify();
    }

    pub(super) fn on_toggle_edit_mode(&mut self, _: &ToggleEditMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.note.is_some() {
            return;
        }
        let next = match self.mode {
            SheetMode::View => SheetMode::Edit,
            SheetMode::Edit => SheetMode::View,
        };
        self.set_mode(next, window, cx);
    }

    pub(super) fn on_scroll_up(&mut self, _: &ScrollUp, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(SCROLL_STEP, cx);
    }

    pub(super) fn on_scroll_down(&mut self, _: &ScrollDown, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(-SCROLL_STEP, cx);
    }

    pub(super) fn on_page_up(&mut self, _: &PageUp, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(self.page_step(), cx);
    }

    pub(super) fn on_page_down(&mut self, _: &PageDown, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(-self.page_step(), cx);
    }

    fn page_step(&self) -> f32 {
        let h = self.scroll.bounds().size.height.as_f32();
        if h > 80. { (h - 48.).max(80.) } else { PAGE_FALLBACK }
    }

    /// Scale scroll position proportionally when document zoom changes.
    pub fn scale_scroll(&self, ratio: f64, cx: &mut Context<Self>) {
        use longhand_core::num::LossyFrom as _;
        let current = f64::from(self.scroll.offset().y.as_f32());
        if current.abs() < 0.5 {
            return;
        }
        let max_y = self.scroll.max_offset().y.as_f32().max(0.);
        let scaled = f32::lossy_from(current * ratio).clamp(-max_y, 0.);
        self.scroll.set_offset(point(px(0.), px(scaled)));
        cx.notify();
    }

    fn scroll_by(&self, delta_y: f32, cx: &mut Context<Self>) {
        let max_y = self.scroll.max_offset().y.as_f32().max(0.);
        let current = self.scroll.offset().y.as_f32();
        let clamped = (current + delta_y).clamp(-max_y, 0.);
        self.scroll.set_offset(point(px(0.), px(clamped)));
        cx.notify();
    }

    /// Header button that toggles between View and Edit mode on Codex entries.
    pub(super) fn render_mode_toggle(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.note.is_some() {
            return None;
        }
        let key = crate::keys::keys(&ToggleEditMode, cx);
        let tip = |label: &str| match &key {
            Some(k) => format!("{label} ({k})"),
            None => label.to_owned(),
        };
        let text_xs = super::card::text_xs(cx);
        let btn = match self.mode {
            SheetMode::View => Button::new("sheet-toggle-mode")
                .debug_selector(|| "sheet-toggle-mode".into())
                .outline()
                .xsmall()
                .h_auto()
                .py_0p5()
                .text_size(text_xs)
                .tab_stop(false)
                .icon(assets::IconName::Pencil)
                .label("Edit")
                .tooltip(tip("Edit entry"))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.set_mode(SheetMode::Edit, window, cx);
                })),
            SheetMode::Edit => Button::new("sheet-toggle-mode")
                .debug_selector(|| "sheet-toggle-mode".into())
                .primary()
                .xsmall()
                .h_auto()
                .py_0p5()
                .text_size(text_xs)
                .tab_stop(false)
                .icon(IconName::Check)
                .label("Done")
                .tooltip(tip("Finish editing"))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.set_mode(SheetMode::View, window, cx);
                })),
        };
        Some(btn.into_any_element())
    }
}
