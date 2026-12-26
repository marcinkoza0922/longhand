//! Build ordered summaries once per workspace refresh, including both live panes.

use super::Workspace;
use crate::binder::BinderRef;
use crate::bottom_panel::Highlight;
use crate::editor::annotations::{author_label, excerpt, time_label};
use crate::story::issues_view::{Group, Model, Row, Scope};
use crate::workspace::Doc;
use gpui_kit::*;
use longhand_core::{
    annotation::{Kind as NoteKind, SceneAnnotations},
    language::DiagnosticKind,
    review::{Availability, Document, Kind, Location, Outcome, ReviewKey, Summary, TextSlot},
};
use std::collections::HashMap;
use std::rc::Rc;

impl Workspace {
    pub(in crate::workspace) fn refresh_feedback(&mut self, cx: &mut Context<Self>) {
        let mut model = Model::default();
        let (records, problems) = self.project.record_suggestions();
        let (mut summaries, problems) = self.project.review_with_records(None, &records, problems);
        model.problems = problems
            .into_iter()
            .map(|p| format!("{} · {}", p.path.display(), p.message))
            .collect();
        let mut live = HashMap::new();
        for pane in self.panes() {
            if let Some(open) = &pane.open {
                match &open.doc {
                    Doc::Scene(editor) => {
                        if let Some(id) = open.scene_id() {
                            live.insert(Document::Scene(id.clone()), editor.clone());
                        }
                    }
                    Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(view)) => {
                        let view = view.read(cx);
                        for (id, editor) in view.dirty_editors() {
                            live.insert(Document::Scene(id), editor);
                        }
                        if let Some(id) = view.active_scene()
                            && let Some(editor) = view.active_editor()
                        {
                            live.insert(Document::Scene(id.clone()), editor);
                        }
                    }
                    Doc::Entity(sheet) => {
                        let sheet = sheet.read(cx);
                        live.insert(Document::Entry(sheet.id().clone()), sheet.body().clone());
                    }
                    Doc::Note(_)
                    | Doc::Research(_)
                    | Doc::Timeline(_)
                    | Doc::Knowledge(_)
                    | Doc::Issues(_)
                    | Doc::Record(_)
                    | Doc::Calendar(_)
                    | Doc::Manual(_)
                    | Doc::History(_)
                    | Doc::Progress(_)
                    | Doc::Manuscript(_)
                    | Doc::Import(_) => {}
                }
            }
        }
        model.previous = self.recent_items.iter().find_map(|id| match BinderRef::parse(id)? {
            BinderRef::Scene(id) => Some(Document::Scene(id)),
            BinderRef::Entity(id) => Some(Document::Entry(id)),
            BinderRef::Group(_)
            | BinderRef::Section(_)
            | BinderRef::EntityType(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Calendar(_)
            | BinderRef::Event(_)
            | BinderRef::Fact(_)
            | BinderRef::Thread(_)
            | BinderRef::Finding(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Note(_)
            | BinderRef::NoteFolder(_)
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_) => None,
        });
        let mut highlights = Vec::new();
        let mut scenes: Vec<_> = self.project.structure.scenes().cloned().collect();
        let mut unplaced = self.project.unplaced_scenes();
        unplaced.sort();
        scenes.extend(unplaced.into_iter().cloned());
        let mut positions = HashMap::new();
        model.scopes.push((Scope::Project, "Whole project".into()));
        model.scopes.push((Scope::Codex, "All Codex entries".into()));
        for section in &self.project.structure.sections {
            model
                .scopes
                .push((Scope::Section(section.id.clone()), section.title.clone()));
        }
        for (ix, id) in scenes.iter().enumerate() {
            let doc = Document::Scene(id.clone());
            positions.insert(doc.clone(), ix);
            let title = self.scene_title(id);
            model.scopes.push((Scope::Document(doc.clone()), title.clone()));
            let editor = live.get(&doc).map(|e| e.read(cx));
            let text = editor.map(|e| e.text(cx));
            let prose = text
                .as_deref()
                .or_else(|| self.project.scene(id).map(|s| s.prose()))
                .unwrap_or_default();
            let notes = editor.map_or_else(|| self.project.saved_annotations(id), |e| e.annotations());
            if editor.is_some() {
                summaries.retain(|s| !matches!(&s.key,ReviewKey::Scene(scene,_) if scene == id));
                summaries.extend(self.project.live_review(id, notes, prose));
            }
            for (a, range) in notes.iter().filter(|(a, _)| a.kind == NoteKind::ReaderHighlight) {
                let quote = range
                    .and_then(|r| prose.get(r.clone()))
                    .or_else(|| a.anchor.as_ref().map(|q| q.quote.as_str()))
                    .unwrap_or_default();
                highlights.push(Highlight {
                    color: a.highlight_color(),
                    scene: id.clone(),
                    title: title.clone(),
                    id: a.id.clone(),
                    quote: excerpt(quote, 80),
                    placed: range.is_some(),
                });
            }
        }
        self.bottom_panel
            .update(cx, |panel, cx| panel.set_highlights(highlights, cx));
        let mut entries: Vec<_> = self.project.entities().collect();
        entries.sort_by_key(|(_, e)| e.meta().name.to_lowercase());
        for (ix, (id, entry)) in entries.into_iter().enumerate() {
            let doc = Document::Entry(id.clone());
            positions.insert(doc.clone(), scenes.len() + ix);
            model.scopes.push((Scope::Document(doc), entry.meta().name.clone()));
        }
        let mut records: HashMap<_, _> = records.into_iter().map(|r| (r.id.clone(), r)).collect();
        for summary in summaries {
            let mut row = self.feedback_row(summary, &positions);
            match &row.summary.key {
                ReviewKey::Scene(scene, id) => {
                    let notes = live
                        .get(&Document::Scene(scene.clone()))
                        .map_or_else(|| self.project.saved_annotations(scene), |e| e.read(cx).annotations());
                    let id = id.clone();
                    attach_note(&mut row, notes, id);
                }
                ReviewKey::Entry(entry, id) => {
                    if let Some(notes) = self.project.entry_annotations(entry) {
                        let id = id.clone();
                        attach_note(&mut row, notes, id);
                    }
                }
                ReviewKey::Issue(id) => {
                    if let Some(issue) = self.project.finding(id).map(|p| p.finding()) {
                        row.issue = Some(issue.kind);
                        row.kind = format!("Issue · {}", issue.kind.label());
                        row.evidence.clone_from(&issue.evidence);
                        row.evidence.extend(issue.records.iter().cloned());
                        row.evidence.extend(issue.reason.iter().cloned());
                        row.discussion.extend(issue.replies.iter().map(|r| {
                            (
                                format!("{} · {}", author_label(&r.author), time_label(&r.created)),
                                r.body.clone(),
                            )
                        }));
                        for passage in &issue.passages {
                            if passage.quote != passage.found {
                                row.evidence.push(format!("Originally “{}”", passage.quote));
                            }
                            if !passage.note.is_empty() {
                                row.evidence.push(passage.note.clone());
                            }
                        }
                        row.evidence.extend(
                            issue
                                .entries
                                .iter()
                                .filter(|l| !l.note.is_empty())
                                .map(|l| l.note.clone()),
                        );
                    }
                }
                ReviewKey::Record(id) => {
                    if let Some(record) = records.remove(id) {
                        let p = self.proposal_item(&record);
                        row.source = p.record.clone();
                        row.title = p.note.clone();
                        row.search.push_str(&record.proposed);
                        row.search.push_str(&record.base);
                        if let Some(book) = record.review_data().ok().and_then(|d| d.book) {
                            row.scopes.push(Scope::Section(book));
                        }
                        row.proposal = Some(p);
                    }
                }
                ReviewKey::Language { .. } | ReviewKey::Stale(_) => continue,
            }
            if row.summary.kind==Kind::Suggestion && row.summary.availability==Availability::Changed
                && let Some(note)=&row.note && let Some(loc)=row.summary.locations.first()
                && let Some(range)=&loc.range {
                let current=match &loc.document{
                    Document::Scene(id)=>live.get(&loc.document).map(|e|e.read(cx).text(cx)).or_else(||self.project.scene(id).map(|s|s.prose().to_owned())),
                    Document::Entry(id)=>note.entry.as_ref().and_then(|e|e.slot()).and_then(|slot|self.project.slot_text(id,&slot).ok()),
                };
                if let Some(text)=current.as_ref().and_then(|s|s.get(range.clone())){
                    row.evidence.push(format!("Current · {text}"));
                }
            }
            finish(&mut model.rows, row);
        }
        for (scope, _) in &model.scopes {
            let Scope::Document(doc) = scope else { continue };
            let Some(editor) = live.get(doc) else { continue };
            let editor = editor.read(cx);
            let text = editor.text(cx);
            let revision = longhand_core::story::stale::prose_hash(&text);
            for diagnostic in editor.diagnostics() {
                let range = diagnostic.range.clone();
                let quote = text.get(range.clone()).unwrap_or_default().to_owned();
                let key = ReviewKey::Language {
                    document: doc.clone(),
                    slot: TextSlot::Notes,
                    rule: diagnostic.rule.clone(),
                    range: range.clone(),
                    revision: revision.clone(),
                };
                let loc = Location {
                    id: None,
                    document: doc.clone(),
                    field: None,
                    range: Some(range),
                    excerpt: quote,
                    availability: Availability::Current,
                };
                let mut row = self.feedback_row(derived(key, diagnostic.message.clone(), vec![loc]), &positions);
                row.group = if diagnostic.kind == DiagnosticKind::Spelling {
                    Group::Spelling
                } else {
                    Group::Grammar
                };
                row.kind = row.group.label().to_owned();
                row.diagnostic = Some(diagnostic.clone());
                finish(&mut model.rows, row);
            }
        }
        for stale in self.stale_items() {
            let mut locations: Vec<_> = stale
                .scenes
                .iter()
                .map(|s| Location {
                    id: None,
                    document: Document::Scene(s.id.clone()),
                    field: None,
                    range: None,
                    excerpt: String::new(),
                    availability: if s.missing {
                        Availability::Missing
                    } else {
                        Availability::Current
                    },
                })
                .collect();
            if let Some(BinderRef::Entity(id)) = &stale.target {
                locations.push(Location {
                    id: None,
                    document: Document::Entry(id.clone()),
                    field: None,
                    range: None,
                    excerpt: String::new(),
                    availability: Availability::Current,
                });
            }
            let mut row = self.feedback_row(
                derived(ReviewKey::Stale(stale.record.clone()), stale.name.clone(), locations),
                &positions,
            );
            row.group = Group::Stale;
            row.order = (usize::MAX, usize::MAX);
            row.kind = stale.kind.clone();
            row.stale = Some(stale);
            finish(&mut model.rows, row);
        }
        for pane in self.panes(){
            if let Some(Doc::Entity(sheet))=pane.open.as_ref().map(|o|&o.doc){
                let doc=Document::Entry(sheet.read(cx).id().clone());
                let mut counts=std::collections::BTreeMap::new();
                for row in model.rows.iter().filter(|r|r.group==Group::Feedback && r.summary.outcome==Outcome::Open){
                    let mut fields=std::collections::BTreeSet::new();
                    for loc in row.summary.locations.iter().filter(|l|l.document==doc){
                        fields.insert(String::new());
                        if let Some(key)=&loc.field{fields.insert(key.clone());}
                    }
                    for key in fields{*counts.entry(key).or_default()+=1;}
                }
                sheet.update(cx,|sheet,cx|sheet.set_review_counts(counts,cx));
            }
        }
        let model = Rc::new(model);
        self.story_doc.feedback = model.clone();
        for pane in self.panes() {
            if let Some(Doc::Issues(view)) = pane.open.as_ref().map(|open| &open.doc) {
                view.update(cx, |view, cx| view.update_model(model.clone(), cx));
            }
        }
        self.inspector_dirty = true;
        cx.notify();
    }

    fn feedback_row(&self, summary: Summary, positions: &HashMap<Document, usize>) -> Row {
        let mut order = (usize::MAX, usize::MAX);
        let mut labels = Vec::new();
        let mut scopes = Vec::new();
        let mut sections = HashMap::new();
        for loc in &summary.locations {
            let doc = &loc.document;
            scopes.push(Scope::Document(doc.clone()));
            let mut name = match doc {
                Document::Scene(id) => {
                    if let Some(section) = self.project.structure.section_of(id) {
                        let mut ids = vec![section.id.clone()];
                        ids.extend(
                            self.project
                                .structure
                                .ancestors(&section.id)
                                .iter()
                                .map(|s| s.id.clone()),
                        );
                        scopes.extend(ids.iter().cloned().map(Scope::Section));
                        sections.insert(doc.clone(), ids);
                    }
                    self.scene_title(id)
                }
                Document::Entry(id) => {
                    scopes.push(Scope::Codex);
                    self.project
                        .entity(id)
                        .map_or_else(|| id.to_string(), |e| e.meta().name.clone())
                }
            };
            if let Some(field) = &loc.field {
                let label=if let Document::Entry(id)=doc{
                    self.project.entity(id).and_then(|e|self.project.entity_type_effective_fields(&e.meta().kind).into_iter().find(|f|&f.key==field)).map_or_else(||longhand_core::entity::humanize(field),|f|f.label().to_string())
                }else{field.clone()};
                name.push_str(&format!(" › {label}"));
            }
            labels.push(name);
            order = order.min((
                positions.get(doc).copied().unwrap_or(usize::MAX),
                loc.range.as_ref().map_or(usize::MAX, |r| r.start),
            ));
        }
        let author = if summary.author.is_empty() || summary.author == "human" {
            "Me".into()
        } else {
            author_label(&summary.author)
        };
        let kind = match summary.kind {
            Kind::Comment => "Comment",
            Kind::Issue => "Issue",
            Kind::Suggestion => "Suggestion",
            Kind::PreviousEdit => "Previous edit",
        };
        Row {
            title: summary.title.clone(),
            search: String::new(),
            source: labels.join(" · "),
            labels,
            author,
            kind: kind.into(),
            summary,
            group: Group::Feedback,
            scopes,
            order,
            sections,
            issue: None,
            note: None,
            proposal: None,
            diagnostic: None,
            stale: None,
            discussion: Vec::new(),
            evidence: Vec::new(),
            import: None,
        }
    }
}

fn attach_note(row: &mut Row, notes: &SceneAnnotations, id: String) {
    let Some(note) = notes.get(&id) else { return };
    row.import = note
        .extra
        .get("returned")
        .and_then(|v| v.get("file_blake3"))
        .and_then(|v| v.as_str())
        .map(str::to_owned);
    row.discussion.extend(notes.replies(&id).map(|r| {
        (
            format!("{} · {}", author_label(&r.author), time_label(&r.created)),
            r.body.clone(),
        )
    }));
    row.search.push_str(note.replacement.as_deref().unwrap_or_default());
    if row.summary.kind == Kind::PreviousEdit && row.title.is_empty(){row.title=note.original.clone().unwrap_or_default();}
    row.note = Some(note.clone());
}

fn finish(rows: &mut Vec<Rc<Row>>, mut row: Row) {
    row.search
        .push_str(&format!(" {} {} {} {}", row.kind, row.title, row.source, row.author));
    for loc in &row.summary.locations {
        row.search.push_str(&format!(" {}", loc.excerpt));
    }
    for (_, body) in &row.discussion {
        row.search.push_str(&format!(" {body}"));
    }
    for evidence in &row.evidence {
        row.search.push_str(&format!(" {evidence}"));
    }
    if row.title.is_empty() {
        row.title = row.summary.excerpt.clone();
    }
    rows.push(Rc::new(row));
}

fn derived(key: ReviewKey, title: String, locations: Vec<Location>) -> Summary {
    Summary {
        key,
        kind: Kind::Issue,
        outcome: Outcome::Open,
        author: "Automatic checks".into(),
        created: String::new(),
        decided_at: None,
        title,
        excerpt: String::new(),
        locations,
        issue: None,
        uncertain: false,
        replies: 0,
        record: None,
        availability: Availability::Current,
    }
}
