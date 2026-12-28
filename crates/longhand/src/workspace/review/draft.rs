//! Edit a proposed entry on a detached sheet with no workspace save subscription.
use super::source::Source;
use super::*;
use crate::sheet::EntitySheet;
use crate::workspace::prompt::PromptBox;
use gpui_kit::component::{input::TextareaState, v_flex};
use longhand_core::review::Target;

impl Workspace {
    pub(super) fn suggest_entry_draft(
        &mut self,
        source: Source,
        related: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (id, key) = match &source.target {
            Target::Entry(id) => (id, None),
            Target::Field(id, key) => (id, Some(key.clone())),
            Target::Scene(..) | Target::EntryText(..) => return,
        };
        let Some(entry) = self.project.entity(id).cloned() else {
            return;
        };
        let ty = self.project.resolved_entity_type(&entry.meta().kind);
        let sheet = cx.new(|cx| {
            let mut sheet = EntitySheet::new(
                entry.meta().clone(),
                entry.prose(),
                ty,
                self.cards.clone(),
                |_, _| {},
                window,
                cx,
            );
            sheet.update_targets(&self.project, cx);
            sheet.set_appearance_table(self.project.appearance_table_for_entity(entry.meta()), cx);
            sheet.draft_for(key.clone());
            sheet
        });
        let subscription = cx.subscribe_in(&sheet, window, |ws, sheet, event, window, cx| {
            use crate::sheet::EntitySheetEvent;
            match event {
                EntitySheetEvent::ChooseDate(ix) => ws.choose_field_date(sheet, *ix, window, cx),
                EntitySheetEvent::EditAppearance { field_index } => {
                    ws.edit_appearance(sheet.clone(), *field_index, window, cx)
                }
                EntitySheetEvent::EditAppearanceTable { field_index } => {
                    ws.edit_appearance_table(sheet.clone(), *field_index, window, cx)
                }
                EntitySheetEvent::EditLexicon { field_index } => {
                    ws.edit_lexicon(sheet.clone(), *field_index, window, cx)
                }
                EntitySheetEvent::ReviewMark(_) | EntitySheetEvent::Review(_)
                | EntitySheetEvent::Feedback(..)
                | EntitySheetEvent::Finding(_)
                | EntitySheetEvent::FeedbackChanged
                | EntitySheetEvent::Changed
                | EntitySheetEvent::EditStarted
                | EntitySheetEvent::SaveRequested
                | EntitySheetEvent::EditFinished
                | EntitySheetEvent::SelectionChanged
                | EntitySheetEvent::DiagnosticsChanged
                | EntitySheetEvent::OpenEntity { .. }
                | EntitySheetEvent::OpenManuscript(_)
                | EntitySheetEvent::Create(_)
                | EntitySheetEvent::AddAlias(..)
                | EntitySheetEvent::AddToDictionary(_)
                | EntitySheetEvent::AddToLanguageLexicon(_)
                | EntitySheetEvent::IgnoreHere { .. } | EntitySheetEvent::IgnoreDiagnostic { .. }
                | EntitySheetEvent::MarkUpToDate(_)
                | EntitySheetEvent::ChangeType(_)
                | EntitySheetEvent::PreviewAt(_)
                | EntitySheetEvent::OpenFact(_)
                | EntitySheetEvent::EditFact(_)
                | EntitySheetEvent::RemoveSubjectFact { .. }
                | EntitySheetEvent::SetKnowledge { .. }
                | EntitySheetEvent::TrackFieldFact { .. }
                | EntitySheetEvent::OpenFactBuilder { .. }
                | EntitySheetEvent::EndOrChangeFact { .. }
                | EntitySheetEvent::DeleteFact(_)
                | EntitySheetEvent::QuickAddRoute { .. }
                | EntitySheetEvent::DeleteRoute(_)
                | EntitySheetEvent::OpenWorldSettings => {}
            }
        });
        let (options, values) = self.suggestion_options(related, window, cx);
        let notes = key.is_none();
        let input = if notes {
            PromptBox::Text(cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(2, 5)
                    .default_value(entry.prose().to_owned())
            }))
        } else {
            PromptBox::Line(values.reason.clone())
        };
        let form = sheet.clone();
        let issue = values.issue.clone();
        let extra = Rc::new(move |cx: &mut App| {
            let _subscription = &subscription;
            let extra = if notes {
                options(cx)
            } else {
                crate::sheet::form_row("Related issue", cx)
                    .child(component::select::Select::new(&issue))
                    .into_any_element()
            };
            v_flex().gap_2().child(form.clone()).child(extra).into_any_element()
        });
        let detail = if notes {
            format!("{} · Notes", source.label)
        } else {
            format!(
                "{} · Current: {}\nReason",
                source.label,
                key.as_deref().and_then(|k| entry.meta().field(k)).map_or_else(
                    || if key.as_deref() == Some("name") {
                        entry.meta().name.clone()
                    } else {
                        "None".into()
                    },
                    |v| longhand_core::diff::value_text(&v)
                )
            )
        };
        self.ask_with(
            input,
            "Suggest change".into(),
            detail.into(),
            "Suggest",
            Rc::new(move |ws, value, _, cx| {
                source.check(ws, cx)?;
                let mut draft = entry.clone();
                let mut meta = sheet.read(cx).draft_values(cx)?;
                if let Some(key) = &key {
                    let mut selected = entry.meta().clone();
                    if key == "name" {
                        selected.name = meta.name;
                    } else {
                        selected.set_field(key, meta.field(key));
                    }
                    meta = selected;
                }
                draft.set_meta(meta).map_err(|e| e.to_string())?;
                if notes {
                    draft.set_prose(&value);
                }
                let (reason, issue) = values.values(cx);
                ws.project
                    .suggest_entry(&draft, "human", &reason, issue)
                    .map_err(|e| e.to_string())?;
                ws.feedback_saved(cx);
                Ok(())
            }),
            Some(extra),
            window,
            cx,
        );
    }
}
