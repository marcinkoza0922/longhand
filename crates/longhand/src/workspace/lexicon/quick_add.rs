//! Quick-add a word from a prose spelling squiggle into a Language entry's lexicon.

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{FieldKind, LexiconEntry, lexicon_to_json, parse_lexicon};

use crate::picker::{Picker, PickerItem};
use crate::sheet::{EntitySheet, tab_moves_focus};
use crate::workspace::{Doc, Workspace};

impl Workspace {
    /// All Codex entries whose resolved type has a `FieldKind::Lexicon` field,
    /// returning `(id, display_name, field_key)` sorted by name.
    pub(in crate::workspace) fn language_entries(&self) -> Vec<(Slug, String, String)> {
        let mut out: Vec<(Slug, String, String)> = self
            .project
            .entities()
            .filter_map(|(_, entity)| {
                let ty = self.project.resolved_entity_type(&entity.meta().kind)?;
                let field = ty.fields.iter().find(|f| f.kind == FieldKind::Lexicon)?;
                let name = if entity.meta().name.trim().is_empty() {
                    entity.meta().id.to_string()
                } else {
                    entity.meta().name.clone()
                };
                Some((entity.meta().id.clone(), name, field.key.clone()))
            })
            .collect();
        out.sort_by_key(|(_, name, _)| name.to_lowercase());
        out
    }

    /// Quick-add `word` to a Language entry's lexicon from a spelling squiggle.
    pub(in crate::workspace) fn add_word_to_language_lexicon(
        &mut self,
        word: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let word = word.trim().to_owned();
        if word.is_empty() {
            return;
        }
        let languages = self.language_entries();
        match languages.as_slice() {
            [] => {}
            [(id, name, key)] => {
                self.open_quick_add_lexicon_dialog(id.clone(), name.clone(), key.clone(), word, window, cx);
            }
            _ => {
                let items: Vec<PickerItem> = languages
                    .iter()
                    .map(|(id, name, _)| PickerItem::new(name.clone()).detail(id.to_string()))
                    .collect();
                let ws_weak = cx.entity().downgrade();
                let term = word;
                Picker::open(
                    "Choose language",
                    items,
                    move |ix, window, cx| {
                        let Some((id, name, key)) = languages.get(ix).cloned() else { return };
                        let term = term.clone();
                        ws_weak
                            .update(cx, |ws, cx| {
                                ws.open_quick_add_lexicon_dialog(id, name, key, term, window, cx);
                            })
                            .ok();
                    },
                    window,
                    cx,
                );
            }
        }
    }

    fn open_quick_add_lexicon_dialog(
        &mut self,
        id: Slug,
        language_name: String,
        field_key: String,
        word: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let term = cx.new(|cx| InputState::new(window, cx).placeholder("Word or phrase").default_value(word));
        let forms = cx.new(|cx| InputState::new(window, cx).placeholder("Plurals / variants, comma-separated"));
        let kind = cx.new(|cx| InputState::new(window, cx).placeholder("Kind (word, idiom, slang…)"));
        let meaning = cx.new(|cx| InputState::new(window, cx).placeholder("Meaning or usage notes"));
        let first = Cell::new(true);
        let ws_ok = cx.entity().downgrade();
        let title = format!("Add to {language_name} lexicon");

        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                term.update(cx, |i, cx| i.focus(window, cx));
            }
            let (term_ok, forms_ok, kind_ok, meaning_ok) =
                (term.clone(), forms.clone(), kind.clone(), meaning.clone());
            let (id_ok, key_ok, ws_ok) = (id.clone(), field_key.clone(), ws_ok.clone());
            let body = v_flex()
                .gap_2()
                .w_full()
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().text_xs().text_color(cx.theme().muted_foreground).child("Term *"))
                        .child(Input::new(&term).small()),
                )
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().text_xs().text_color(cx.theme().muted_foreground).child("Forms"))
                        .child(Input::new(&forms).small()),
                )
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().text_xs().text_color(cx.theme().muted_foreground).child("Kind"))
                        .child(Input::new(&kind).small()),
                )
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().text_xs().text_color(cx.theme().muted_foreground).child("Meaning"))
                        .child(Input::new(&meaning).small()),
                );
            dialog
                .title(title.clone())
                .w(px(460.))
                .child(tab_moves_focus(
                    div().id("quick-add-lexicon").debug_selector(|| "quick-add-lexicon".into()).child(body),
                ))
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(
                            DialogAction::new().child(
                                Button::new("quick-add-lexicon-save")
                                    .debug_selector(|| "quick-add-lexicon-save".into())
                                    .primary()
                                    .label("Add to lexicon"),
                            ),
                        ),
                )
                .on_ok(move |_, _window, cx| {
                    let term_val = term_ok.read(cx).value().trim().to_owned();
                    let forms_val: Vec<String> = forms_ok
                        .read(cx)
                        .value()
                        .split(',')
                        .map(|s| s.trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let kind_val = kind_ok.read(cx).value().trim().to_owned();
                    let meaning_val = meaning_ok.read(cx).value().trim().to_owned();
                    let Some(entry) = LexiconEntry::new(term_val, forms_val, kind_val, meaning_val).cleaned() else {
                        return false;
                    };
                    ws_ok
                        .update(cx, |ws, cx| {
                            ws.append_lexicon_entry(&id_ok, &key_ok, entry, cx);
                        })
                        .ok();
                    true
                })
        });
    }

    pub(in crate::workspace) fn append_lexicon_entry(
        &mut self,
        id: &Slug,
        field_key: &str,
        entry: LexiconEntry,
        cx: &mut Context<Self>,
    ) {
        let Some(entity) = self.project.entity(id) else { return };
        let mut meta = entity.meta().clone();
        let prose = entity.prose().to_owned();
        let mut entries = meta
            .extra
            .get(field_key)
            .and_then(|v| parse_lexicon(v).ok())
            .unwrap_or_default();
        if !entries.iter().any(|e| e.term == entry.term) {
            entries.push(entry);
        }
        match lexicon_to_json(&entries) {
            Some(val) => {
                meta.extra.insert(field_key.to_owned(), val);
            }
            None => {
                meta.extra.remove(field_key);
            }
        }
        if let Err(e) = self.project.save_entity(meta, &prose) {
            self.report_error(e, cx);
            return;
        }
        let open_sheets: Vec<Entity<EntitySheet>> = self
            .panes()
            .filter_map(|p| {
                let Doc::Entity(sheet) = &p.open.as_ref()?.doc else { return None };
                (sheet.read(cx).id() == id).then(|| sheet.clone())
            })
            .collect();
        for sheet in open_sheets {
            if let Some(ix) = sheet.read(cx).lexicon_index(field_key) {
                sheet.update(cx, |s, cx| s.set_lexicon(ix, entries.clone(), cx));
            }
        }
        self.codex_changed(cx);
        self.schedule_commit(cx);
    }
}
