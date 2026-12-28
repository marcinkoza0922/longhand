//! Stage a new Language sheet from a spelling result.
use super::*;
use crate::sheet::EntitySheetEvent;
use longhand_core::{
    Slug,
    entity::{EntityMeta, FieldKind, lexicon_to_json},
};
use std::{cell::RefCell, rc::Rc};

impl Workspace {
    pub(in crate::workspace) fn language_field(&self) -> Option<String> {
        let kind = Slug::new("language").expect("built-in slug");
        if !crate::binder::visible_type(&self.project, &kind, self.show_empty_types) {
            return None;
        }
        self.project
            .resolved_entity_type(&kind)?
            .fields
            .into_iter()
            .find(|f| f.kind == FieldKind::Lexicon)
            .map(|f| f.key)
    }

    pub(in crate::workspace) fn add_word_to_language_lexicon(
        &mut self,
        word: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.language_field() else {
            return;
        };
        let Ok(kind) = Slug::new("language") else {
            return;
        };
        let ty = self.project.resolved_entity_type(&kind);
        let mut meta = EntityMeta::new(kind.clone(), kind, "");
        let Some(value) = lexicon_to_json(&[LexiconEntry::new(word, vec![], "", "")]) else {
            return;
        };
        meta.extra.insert(key.clone(), value);
        let sheet = cx.new(|cx| {
            let mut sheet =
                EntitySheet::new(meta, "", ty, self.cards.clone(), |_, _| {}, window, cx);
            sheet.update_targets(&self.project, cx);
            sheet.draft_for(None);
            sheet
        });
        let subscription = cx.subscribe_in(&sheet, window, |ws, sheet, event, window, cx| {
            if let EntitySheetEvent::EditLexicon { field_index } = event {
                ws.edit_lexicon(sheet.clone(), *field_index, window, cx);
            }
            if let EntitySheetEvent::ChooseDate(ix) = event {
                ws.choose_field_date(sheet, *ix, window, cx);
            }
        });
        let first = Cell::new(true);
        let error = Rc::new(RefCell::new(String::new()));
        let ws = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, window, cx| {
            let _subscription = &subscription;
            if first.replace(false) {
                sheet.update(cx, |s, cx| s.focus_name(window, cx));
            }
            let (ws, sheet_ok, error_ok, key) =
                (ws.clone(), sheet.clone(), error.clone(), key.clone());
            dialog
                .title("New Language")
                .w(px(640.))
                .child(
                    div()
                        .id("new-language")
                        .max_h(window.viewport_size().height * 0.7)
                        .overflow_y_scrollbar()
                        .child(sheet.clone()),
                )
                .child(
                    div()
                        .text_color(cx.theme().danger)
                        .child(error.borrow().clone()),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(
                            DialogAction::new()
                                .child(Button::new("save-language").primary().label("Save")),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    let result = ws.update(cx, |ws, cx| {
                        let meta = sheet_ok.read(cx).draft_values(cx)?;
                        if ws.language_field().as_ref() != Some(&key) {
                            return Err("Languages changed. Open the form again.".into());
                        }
                        if !meta.extra.contains_key(&key) {
                            return Err("Add a word to the lexicon.".into());
                        }
                        let id = ws
                            .project
                            .create_entity_with_fields(&meta.kind, &meta.name, meta.extra)
                            .map_err(|e| e.to_string())?;
                        ws.codex_changed(cx);
                        ws.schedule_commit(cx);
                        let link = cx.entity().downgrade();
                        window.defer(cx, move |window, cx| {
                            link.update(cx, |ws, cx| ws.open_entity(id, true, window, cx))
                                .ok();
                        });
                        Ok::<_, String>(())
                    });
                    match result {
                        Ok(Ok(())) => true,
                        Ok(Err(message)) => {
                            *error_ok.borrow_mut() = message;
                            window.refresh();
                            false
                        }
                        Err(_) => false,
                    }
                })
        });
    }
}
