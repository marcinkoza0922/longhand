//! Capture a source before opening a picker or form and check it again on submit.
use super::*;
use crate::picker::{Picker, PickerItem};
use crate::sheet::{Choice, ChoiceState, FeedbackAction, choice_state, form_row};
use crate::workspace::{Doc, ask::Extra};
use gpui_kit::component::{
    checkbox::Checkbox,
    input::{Input, InputState},
    select::Select,
    v_flex,
};
use longhand_core::{annotation::AUTHOR_HUMAN, issue::IssueKind, review::Target};

pub(super) struct Source {
    pub target: Target,
    pub original: String,
    pub label: String,
}

impl Source {
    pub(super) fn capture(ws: &Workspace, target: Target) -> Result<Self, String> {
        let original = ws.project.review_source(&target).map_err(|e| e.to_string())?;
        let label = match &target {
            Target::Entry(id) | Target::Field(id, _) | Target::EntryText(id, ..) => {
                let entity = ws.project.entity(id).ok_or("Missing entry.")?;
                let mut name = entity.meta().name.clone();
                if let Target::Field(_, key) | Target::EntryText(_, longhand_core::review::TextSlot::Field(key), _) =
                    &target
                {
                    let label = ws
                        .project
                        .entity_type_effective_fields(&entity.meta().kind)
                        .iter()
                        .find(|f| &f.key == key)
                        .map_or_else(|| longhand_core::entity::humanize(key), |f| f.label().to_string());
                    name.push_str(&format!(" › {label}"));
                } else if matches!(target, Target::EntryText(..)) {
                    name.push_str(" › Notes");
                }
                name
            }
            Target::Scene(id, _) => ws.scene_title(id),
        };
        Ok(Self {
            target,
            original,
            label,
        })
    }
    pub fn check(&self, ws: &mut Workspace, cx: &mut Context<Workspace>) -> Result<(), String> {
        ws.save_review_sources(cx)?;
        if ws.project.review_source(&self.target).map_err(|e| e.to_string())? != self.original {
            return Err("The source changed. Review it again.".into());
        }
        Ok(())
    }
    fn quote(&self) -> Option<&str> {
        match &self.target {
            Target::Scene(_, range) | Target::EntryText(_, _, range) => self.original.get(range.clone()),
            Target::Field(..) | Target::Entry(_) => None,
        }
    }
    pub(super) fn detail(&self) -> String {
        self.quote().map_or_else(
            || self.label.clone(),
            |quote| format!("{} · “{}”", self.label, crate::editor::annotations::excerpt(quote, 80)),
        )
    }
}

pub(crate) struct Options {
    pub reason: Entity<InputState>,
    pub issue: Entity<ChoiceState>,
}
impl Options {
    pub fn values(&self, cx: &App) -> (String, Option<Slug>) {
        let reason = self.reason.read(cx).value().trim().to_owned();
        let issue = self
            .issue
            .read(cx)
            .selected_value()
            .and_then(|s| s.as_ref())
            .and_then(|s| Slug::new(s).ok());
        (reason, issue)
    }
}
impl Workspace {
    pub(in crate::workspace) fn suggestion_options(
        &self,
        related: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Extra, Options) {
        let mut choices = vec![Choice::new("None", None)];
        choices.extend(
            self.project
                .findings()
                .into_iter()
                .map(|p| p.finding())
                .filter(|i| i.status.is_open())
                .map(|i| Choice::new(i.summary.clone(), Some(i.id.to_string()))),
        );
        let issue = choice_state(choices, related.map(|id| id.to_string()), window, cx);
        let reason = cx.new(|cx| InputState::new(window, cx));
        let options = Options {
            reason: reason.clone(),
            issue: issue.clone(),
        };
        let extra = Rc::new(move |cx: &mut App| {
            v_flex()
                .gap_2()
                .child(form_row("Reason", cx).child(Input::new(&reason)))
                .child(form_row("Related issue", cx).child(Select::new(&issue)))
                .into_any_element()
        });
        (extra, options)
    }
    pub(in crate::workspace) fn show_entry_review(
        &mut self,
        field: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_inspector_shown(true, window, cx);
        self.refresh_inspector(window, cx);
        self.inspector.update(cx, |i, cx| {
            i.show_review_tab(cx);
            i.set_review_field(field, cx);
        });
    }
    pub(in crate::workspace) fn place_entry_feedback(&mut self,key:&longhand_core::review::ReviewKey,cx:&mut Context<Self>){
        let Some(Doc::Entity(sheet))=self.pane.open.as_ref().map(|o|&o.doc) else{return};
        let Some(note)=self.story_doc.feedback.rows.iter().find(|row|row.summary.key==*key).and_then(|row|row.note.as_ref()) else{return};
        let Some(slot)=note.entry.as_ref().and_then(|e|e.slot()) else{return};
        let Some(target)=sheet.read(cx).placement_target(&slot,cx) else{
            return self.report("Select text in the original field first.".into(),cx);
        };
        if let Err(error)=self.save_review_sources(cx){
            return self.report(error.into(),cx);
        }
        match self.project.place_feedback(key,&target){
            Ok(())=>self.feedback_saved(cx),
            Err(error)=>self.report_error(error,cx),
        }
    }

    pub(in crate::workspace) fn entry_feedback(
        &mut self,
        action: FeedbackAction,
        key: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(Doc::Entity(sheet)) = self.pane.open.as_ref().map(|o| &o.doc) else {
            return false;
        };
        let sheet = sheet.read(cx);
        let target = key.map_or_else(
            || sheet.review_target(window, cx, matches!(action, FeedbackAction::Suggest)),
            |key| Target::Field(sheet.id().clone(), key),
        );
        self.source_feedback(action, target, None, window, cx);
        true
    }
    pub(in crate::workspace) fn source_feedback(
        &mut self,
        action: FeedbackAction,
        target: Target,
        related: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = match self
            .save_review_sources(cx)
            .and_then(|()| Source::capture(self, target))
        {
            Ok(source) => source,
            Err(error) => return self.report(error.into(), cx),
        };
        match action {
            FeedbackAction::Comment => {
                self.ask_feedback(
                    "Add comment",
                    format!("{}\nComment*", source.detail()),
                    String::new(),
                    "Comment",
                    Rc::new(|_| div().into_any_element()),
                    Rc::new(move |ws, body, _, cx| {
                        source.check(ws, cx)?;
                        ws.project
                            .comment(&source.target, AUTHOR_HUMAN, &body)
                            .map_err(|e| e.to_string())?;
                        ws.feedback_saved(cx);
                        Ok(())
                    }),
                    window,
                    cx,
                );
            }
            FeedbackAction::Suggest => {
                let Some(quote) = source.quote().map(str::to_owned) else {
                    return self.suggest_entry_draft(source, related, window, cx);
                };
                let (extra, options) = self.suggestion_options(related, window, cx);
                self.ask_feedback(
                    "Suggest change",
                    format!("{}\nProposed", source.detail()),
                    quote,
                    "Suggest",
                    extra,
                    Rc::new(move |ws, text, _, cx| {
                        source.check(ws, cx)?;
                        let (reason, issue) = options.values(cx);
                        ws.project
                            .suggest_text(&source.target, AUTHOR_HUMAN, &text, &reason, issue)
                            .map_err(|e| e.to_string())?;
                        ws.sync_source(&source.target, cx);
                        Ok(())
                    }),
                    window,
                    cx,
                );
            }
            FeedbackAction::Report => self.report_source(source, IssueKind::Other, window, cx),
            FeedbackAction::Add => self.add_source(source, window, cx),
        }
    }
    fn sync_source(&mut self, target: &Target, cx: &mut Context<Self>) {
        if let Target::Scene(id, _) = target {
            for open in self.panes().filter_map(|pane| pane.open.as_ref()) {
                if let Some(editor) = open.editor_for_scene(id, cx) {
                    let notes = self.project.annotations(id);
                    editor.update(cx, |editor, cx| editor.set_annotations(notes, cx));
                }
            }
        }
        self.feedback_saved(cx);
    }
    pub(in crate::workspace) fn report_passage(
        &mut self,
        kind: IssueKind,
        id: Slug,
        range: std::ops::Range<usize>,
        quote: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = match Source::capture(self, Target::Scene(id, range)) {
            Ok(source) if source.quote() == Some(&quote) => source,
            _ => return self.report("The passage changed. Select it again.".into(), cx),
        };
        self.report_source(source, kind, window, cx);
    }
    fn report_source(&mut self, source: Source, kind: IssueKind, window: &mut Window, cx: &mut Context<Self>) {
        let choices = IssueKind::ALL
            .map(|k| Choice::new(k.label(), Some(k.key().to_owned())))
            .into();
        let kind = choice_state(choices, Some(kind.key().to_owned()), window, cx);
        let evidence = cx.new(|cx| InputState::new(window, cx));
        let uncertain = Rc::new(std::cell::Cell::new(false));
        let (selected, body, flag) = (kind.clone(), evidence.clone(), uncertain.clone());
        let extra = Rc::new(move |cx: &mut App| {
            let flag = flag.clone();
            v_flex()
                .gap_2()
                .child(form_row("Kind*", cx).child(Select::new(&selected)))
                .child(form_row("Evidence", cx).child(Input::new(&body)))
                .child(
                    Checkbox::new("uncertain")
                        .label("Uncertain")
                        .checked(flag.get())
                        .on_click(move |checked, window, _| {
                            flag.set(*checked);
                            window.refresh();
                        }),
                )
                .into_any_element()
        });
        self.ask_feedback(
            "Report issue",
            format!("{}\nSummary*", source.detail()),
            String::new(),
            "Report",
            extra,
            Rc::new(move |ws, summary, _, cx| {
                source.check(ws, cx)?;
                let kind = kind
                    .read(cx)
                    .selected_value()
                    .and_then(|v| v.as_deref())
                    .and_then(IssueKind::from_key)
                    .unwrap_or(IssueKind::Other);
                let evidence = evidence.read(cx).value().trim().to_owned();
                ws.project
                    .report_with_evidence(
                        kind,
                        &summary,
                        AUTHOR_HUMAN,
                        &source.target,
                        (!evidence.is_empty()).then_some(evidence).into_iter().collect(),
                        uncertain.get(),
                    )
                    .map_err(|e| e.to_string())?;
                ws.findings_changed(cx);
                Ok(())
            }),
            window,
            cx,
        );
    }
    fn add_source(&mut self, source: Source, window: &mut Window, cx: &mut Context<Self>) {
        let (ids, items): (Vec<_>, Vec<_>) = self
            .project
            .findings()
            .into_iter()
            .map(|p| p.finding())
            .filter(|i| i.status.is_open())
            .map(|i| (i.id.clone(), PickerItem::new(i.summary.clone()).detail(i.kind.label())))
            .unzip();
        if ids.is_empty() {
            return self.report("Report an issue first.".into(), cx);
        }
        let weak = cx.weak_entity();
        Picker::open(
            "Add to issue…",
            items,
            move |ix, _, cx| {
                let Some(id) = ids.get(ix) else { return };
                weak.update(cx, |ws, cx| {
                    match source.check(ws, cx).and_then(|()| {
                        ws.project
                            .add_issue_location(id, &source.target, "")
                            .map_err(|e| e.to_string())
                    }) {
                        Ok(()) => ws.findings_changed(cx),
                        Err(error) => ws.report(error.into(), cx),
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }
}
