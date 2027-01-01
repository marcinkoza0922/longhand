//! Choose an issue source, preserving its identity while selecting a passage.
use super::source::Source;
use super::*;
use crate::{
    picker::{Picker, PickerItem},
    sheet::FeedbackAction,
    story::issues_view::Row,
};
use longhand_core::review::{Document, ReviewKey, Target, TextSlot};

impl Workspace {
    pub(in crate::workspace) fn pick_source(
        &mut self,
        issue: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (scenes, mut items) = self.document_items();
        let mut targets = scenes.into_iter().map(|id| Target::Scene(id, 0..0)).collect::<Vec<_>>();
        for (id, entry) in self.project.entities() {
            let name = &entry.meta().name;
            items.push(PickerItem::new(name.clone()).detail("Codex"));
            targets.push(Target::Entry(id.clone()));
            items.push(PickerItem::new(format!("{name} › Name")).detail("Codex"));
            targets.push(Target::Field(id.clone(), "name".into()));
            for field in self.project.entity_type_effective_fields(&entry.meta().kind) {
                items.push(PickerItem::new(format!("{name} › {}", field.label())).detail("Codex"));
                targets.push(Target::Field(id.clone(), field.key.clone()));
            }
        }
        let weak = cx.weak_entity();
        Picker::open(
            "Choose a location…",
            items,
            move |ix, window, cx| {
                let Some(target) = targets.get(ix).cloned() else {
                    return;
                };
                weak.update(cx, |ws, cx| {
                    if let Target::Scene(id, _) = target {
                        ws.open_document(id.clone(), true, window, cx);
                        if ws.open_document_id() == Some(&id) {
                            ws.pending_location = issue.clone().map(|issue| (issue, id));
                            let command = if issue.is_some() {
                                "Add to issue…"
                            } else {
                                "Report issue…"
                            };
                            ws.report_info(format!("Select text and choose {command}").into(), None, cx);
                        }
                    } else if let Some(id) = &issue {
                        ws.link_location(id.clone(), target, window, cx);
                    } else {
                        ws.source_feedback(FeedbackAction::Report, target, None, window, cx);
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn link_location(
        &mut self,
        id: Slug,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = match Source::capture(self, target) {
            Ok(source) => source,
            Err(e) => return self.report(e.into(), cx),
        };
        self.ask_feedback(
            "Add location",
            format!("{}\nLocation note", source.detail()),
            String::new(),
            "Add",
            Rc::new(|_| div().into_any_element()),
            Rc::new(move |ws, note, window, cx| {
                source.check(ws, cx)?;
                ws.project
                    .add_issue_location(&id, &source.target, &note)
                    .map_err(|e| e.to_string())?;
                ws.pending_location = None;
                ws.issues_changed(cx);
                ws.refresh_feedback(cx);
                ws.open_view(crate::binder::StoryView::Issues, true, window, cx);
                if let Some(page) = ws.issues() {
                    page.update(cx, |page, cx| {
                        page.reveal_key(&ReviewKey::Issue(id.clone()), window, cx)
                    });
                }
                Ok(())
            }),
            window,
            cx,
        );
    }
    pub(super) fn suggest_for_issue(&mut self, row: &Row, window: &mut Window, cx: &mut Context<Self>) {
        let ReviewKey::Issue(id) = &row.summary.key else {
            return;
        };
        let id = id.clone();
        let mut items = Vec::new();
        let mut targets = Vec::new();
        for (loc, label) in row.summary.locations.iter().zip(&row.labels) {
            let target = match (&loc.document, &loc.field, &loc.range) {
                (Document::Scene(id), _, Some(range)) => Target::Scene(id.clone(), range.clone()),
                (Document::Scene(_), _, None) => continue,
                (Document::Entry(id), key, Some(range)) => Target::EntryText(
                    id.clone(),
                    key.clone().map_or(TextSlot::Notes, TextSlot::Field),
                    range.clone(),
                ),
                (Document::Entry(id), Some(key), None) => Target::Field(id.clone(), key.clone()),
                (Document::Entry(id), None, None) => Target::Entry(id.clone()),
            };
            if loc.availability != longhand_core::review::Availability::Current {
                continue;
            }
            items.push(PickerItem::new(label.clone()).detail(loc.excerpt.clone()));
            targets.push(target);
        }
        if targets.is_empty() {
            return self.report("Check the issue’s locations first.".into(), cx);
        }
        let weak = cx.weak_entity();
        Picker::open(
            "Suggest a change to…",
            items,
            move |ix, window, cx| {
                if let Some(target) = targets.get(ix) {
                    weak.update(cx, |ws, cx| {
                        ws.source_feedback(FeedbackAction::Suggest, target.clone(), Some(id.clone()), window, cx)
                    })
                    .ok();
                }
            },
            window,
            cx,
        );
    }
}
