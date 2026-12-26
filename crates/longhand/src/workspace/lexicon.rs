//! Modal editor for a Language entry's lexicon table.

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::*;
use longhand_core::entity::LexiconEntry;

use crate::sheet::{EntitySheet, tab_moves_focus};
use crate::workspace::Workspace;

mod quick_add;

struct LexiconEditRow {
    uid: usize,
    term: Entity<InputState>,
    forms: Entity<InputState>,
    kind: Entity<InputState>,
    meaning: Entity<InputState>,
}

impl LexiconEditRow {
    fn to_entry(&self, cx: &App) -> Option<LexiconEntry> {
        let term = self.term.read(cx).value().trim().to_owned();
        if term.is_empty() {
            return None;
        }
        let forms: Vec<String> = self
            .forms
            .read(cx)
            .value()
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        let kind = self.kind.read(cx).value().trim().to_owned();
        let meaning = self.meaning.read(cx).value().trim().to_owned();
        LexiconEntry::new(term, forms, kind, meaning).cleaned()
    }

    fn matches(&self, needle: &str, cx: &App) -> bool {
        needle.is_empty()
            || self.term.read(cx).value().to_lowercase().contains(needle)
            || self.forms.read(cx).value().to_lowercase().contains(needle)
            || self.kind.read(cx).value().to_lowercase().contains(needle)
            || self.meaning.read(cx).value().to_lowercase().contains(needle)
    }
}

struct LexiconEditor {
    filter: Entity<InputState>,
    rows: Vec<LexiconEditRow>,
    next_uid: usize,
    _sub: Subscription,
}

impl LexiconEditor {
    fn new(entries: Vec<LexiconEntry>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter by term, form or meaning…"));
        let _sub = cx.subscribe(&filter, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let mut this = Self { filter, rows: Vec::new(), next_uid: 0, _sub };
        for entry in entries {
            this.push_row(entry, false, window, cx);
        }
        this
    }

    fn push_row(&mut self, entry: LexiconEntry, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let uid = self.next_uid;
        self.next_uid += 1;
        let forms_text = entry.forms.join(", ");
        let term = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Word or phrase (e.g. darin, by the Ash)")
                .default_value(entry.term)
        });
        let forms = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Plurals / variants, comma-separated")
                .default_value(forms_text)
        });
        let kind = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Kind (word, idiom, slang…)")
                .default_value(entry.kind)
        });
        let meaning = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Meaning or usage notes")
                .default_value(entry.meaning)
        });
        if focus {
            term.update(cx, |i, cx| i.focus(window, cx));
        }
        self.rows.push(LexiconEditRow { uid, term, forms, kind, meaning });
    }

    fn focus_first(&self, window: &mut Window, cx: &mut App) {
        if let Some(first) = self.rows.first() {
            first.term.update(cx, |i, cx| i.focus(window, cx));
        } else {
            self.filter.update(cx, |i, cx| i.focus(window, cx));
        }
    }

    fn add_blank(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter.update(cx, |i, cx| i.set_value("", window, cx));
        self.push_row(LexiconEntry::default(), true, window, cx);
        cx.notify();
    }

    fn move_row(&mut self, ix: usize, delta: isize, cx: &mut Context<Self>) {
        let Some(target) = ix.checked_add_signed(delta) else { return };
        if target < self.rows.len() {
            self.rows.swap(ix, target);
            cx.notify();
        }
    }

    fn remove_row(&mut self, uid: usize, cx: &mut Context<Self>) {
        self.rows.retain(|r| r.uid != uid);
        cx.notify();
    }

    fn entries(&self, cx: &App) -> Vec<LexiconEntry> {
        let mut out = Vec::new();
        let mut seen = Vec::new();
        for row in &self.rows {
            let Some(entry) = row.to_entry(cx) else { continue };
            if seen.contains(&entry.term) {
                continue;
            }
            seen.push(entry.term.clone());
            out.push(entry);
        }
        out
    }

    fn count_label(&self, cx: &App) -> String {
        let n = self.rows.iter().filter(|r| !r.term.read(cx).value().trim().is_empty()).count();
        if n == 1 { "1 entry".to_owned() } else { format!("{n} entries") }
    }
}

impl Render for LexiconEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, card_bg) = (theme.muted_foreground, theme.border, theme.secondary.opacity(0.2));
        let needle = self.filter.read(cx).value().trim().to_lowercase();
        let len = self.rows.len();

        let toolbar = h_flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(div().flex_1().min_w_0().child(Input::new(&self.filter).small().cleanable(true)))
            .child(
                Button::new("lexicon-add-entry")
                    .debug_selector(|| "lexicon-add-entry".into())
                    .outline()
                    .xsmall()
                    .icon(IconName::Plus)
                    .label("Add entry")
                    .on_click(cx.listener(|this, _, window, cx| this.add_blank(window, cx))),
            );

        let visible: Vec<(usize, &LexiconEditRow)> =
            self.rows.iter().enumerate().filter(|(_, r)| r.matches(&needle, cx)).collect();

        let list = if self.rows.is_empty() {
            div()
                .p_3()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .text_xs()
                .text_color(muted)
                .child("No entries yet. Click Add entry to record words, slang or idioms for this language.")
                .into_any_element()
        } else if visible.is_empty() {
            div()
                .p_3()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .text_xs()
                .text_color(muted)
                .child("No entries match the filter.")
                .into_any_element()
        } else {
            v_flex()
                .gap_2()
                .children(visible.into_iter().map(|(ix, row)| {
                    let uid = row.uid;
                    v_flex()
                        .gap_1()
                        .p_2()
                        .rounded(px(6.))
                        .bg(card_bg)
                        .border_1()
                        .border_color(border.opacity(0.6))
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child(div().flex_1().min_w_0().child(Input::new(&row.term).small()))
                                .child(div().w(px(150.)).flex_none().child(Input::new(&row.kind).small()))
                                .child(
                                    Button::new(("lexicon-row-up", uid))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ArrowUp)
                                        .disabled(ix == 0 || !needle.is_empty())
                                        .on_click(cx.listener(move |this, _, _, cx| this.move_row(ix, -1, cx))),
                                )
                                .child(
                                    Button::new(("lexicon-row-down", uid))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::ArrowDown)
                                        .disabled(ix + 1 == len || !needle.is_empty())
                                        .on_click(cx.listener(move |this, _, _, cx| this.move_row(ix, 1, cx))),
                                )
                                .child(
                                    Button::new(("lexicon-row-rm", uid))
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::Close)
                                        .tooltip("Remove entry")
                                        .on_click(cx.listener(move |this, _, _, cx| this.remove_row(uid, cx))),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child(div().w(px(230.)).flex_none().child(Input::new(&row.forms).small()))
                                .child(div().flex_1().min_w_0().child(Input::new(&row.meaning).small())),
                        )
                }))
                .into_any_element()
        };

        let body = v_flex().w_full().gap_2p5().child(toolbar).child(list);
        tab_moves_focus(div().id("lexicon-editor").debug_selector(|| "lexicon-editor".into()).child(body))
    }
}

impl Workspace {
    /// Open the Lexicon editor dialog for field `ix` on `sheet`.
    pub(in crate::workspace) fn edit_lexicon(
        &mut self,
        sheet: Entity<EntitySheet>,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((_label, entries)) = sheet.read(cx).lexicon(ix) else { return };
        let name = sheet.read(cx).meta(cx).name;
        let editor = cx.new(|cx| LexiconEditor::new(entries, window, cx));
        let title = if name.trim().is_empty() { "Lexicon".to_owned() } else { format!("Lexicon — {name}") };
        let first = Cell::new(true);
        let ws_ok = cx.entity().downgrade();

        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                editor.update(cx, |e, cx| e.focus_first(window, cx));
            }
            let max_h = (window.viewport_size().height * 0.74).min(px(580.));
            let count = editor.read(cx).count_label(cx);
            let (editor_ok, ws_ok, sheet_ok) = (editor.clone(), ws_ok.clone(), sheet.clone());
            dialog
                .title(title.clone())
                .w(px(680.))
                .child(
                    div()
                        .debug_selector(|| "lexicon-modal".into())
                        .max_h(max_h)
                        .pr_3()
                        .child(editor.clone())
                        .overflow_y_scrollbar()
                        .id("lexicon-scroll"),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(count),
                        )
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(
                            DialogAction::new().child(
                                Button::new("lexicon-save")
                                    .debug_selector(|| "lexicon-save".into())
                                    .primary()
                                    .label("Save"),
                            ),
                        ),
                )
                .on_ok(move |_, _window, cx| {
                    let next = editor_ok.read(cx).entries(cx);
                    sheet_ok.update(cx, |s, cx| s.set_lexicon(ix, next, cx));
                    if sheet_ok.read(cx).is_draft(){return true;}
                    ws_ok
                        .update(cx, |ws, cx| {
                            ws.save_now(cx);
                            ws.codex_changed(cx);
                            ws.schedule_commit(cx);
                        })
                        .ok();
                    true
                })
        });
    }
}
