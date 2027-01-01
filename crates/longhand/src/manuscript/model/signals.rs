//! Lightweight per-document planning signals (open issues, comments, suggestions,
//! stale records), opening prose excerpts, and project-wide POV/thread lists
//! used by the corkboard's cards, badges, inline editors and context menus.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use longhand_core::annotation::Kind as AnnotationKind;
use longhand_core::scene::DocumentMeta;
use longhand_core::story::time::TimeRef;
use longhand_core::story::timeline::Timeline;
use longhand_core::story::{Event, Span, Thread};
use longhand_core::{Project, Slug};

use super::{Pending, DocumentRow, ThreadMark, When};

/// Feedback and stale record counts for one document.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DocumentSignals {
    /// Open issues with at least one passage in this document.
    pub findings: usize,
    /// Open comments or suggestions in this document.
    pub notes: usize,
    /// Stale story or Codex records based on this document.
    pub stale: usize,
}

impl DocumentSignals {
    pub fn any(self) -> bool {
        self.findings > 0 || self.notes > 0 || self.stale > 0
    }
}

/// Precomputed counts by document for one [`Project`] snapshot.
pub(super) struct SignalIndex {
    issues: HashMap<Slug, usize>,
    stale: HashMap<Slug, usize>,
}

impl SignalIndex {
    pub(super) fn new(project: &Project) -> Self {
        let mut issues: HashMap<Slug, usize> = HashMap::new();
        for placed in project.issues_by_id() {
            if !placed.issue().status.is_open() {
                continue;
            }
            // Several passages in one document still describe one issue.
            let documents: BTreeSet<&Slug> = placed.passages().map(|(p, _)| &p.scene).collect();
            for document in documents {
                *issues.entry(document.clone()).or_default() += 1;
            }
        }
        let mut stale: HashMap<Slug, usize> = HashMap::new();
        for record in project.stale_records() {
            let documents: BTreeSet<&Slug> = record.scenes.iter().map(|(s, _)| s).collect();
            for document in documents {
                *stale.entry(document.clone()).or_default() += 1;
            }
        }
        Self { issues, stale }
    }

    pub(super) fn for_document(&self, project: &Project, document: &Slug) -> DocumentSignals {
        let notes = project
            .saved_annotations(document)
            .iter()
            .filter(|(ann, _)| {
                ann.status.is_open() && matches!(ann.kind, AnnotationKind::Comment | AnnotationKind::Suggestion)
            })
            .count();
        DocumentSignals {
            findings: self.issues.get(document).copied().unwrap_or(0),
            notes,
            stale: self.stale.get(document).copied().unwrap_or(0),
        }
    }
}

/// A short excerpt of a document's opening prose, shown on cards when
/// the synopsis is blank and opening-prose fallback is enabled.
pub(super) fn opening_excerpt(prose: &str) -> String {
    let prose = prose.trim_start();
    if prose.is_empty() {
        return String::new();
    }
    let slice = prose.get(..prose.floor_char_boundary(2048)).unwrap_or_default();
    let excerpt = longhand_core::text::first_words(slice, 32);
    if let Some((end, _)) = excerpt.char_indices().nth(180) {
        format!("{}…", excerpt.get(..end).unwrap_or_default().trim_end())
    } else {
        excerpt
    }
}

/// Characters (including subtypes), the built-in narrator (unless a character
/// fills that role), plus any POV already in use, sorted by display name.
pub(super) fn pov_choices(project: &Project) -> Vec<(Slug, String)> {
    let mut map: BTreeMap<Slug, String> = BTreeMap::new();
    if let Ok(kind) = Slug::new("character") {
        for (id, entity) in project.entities() {
            if project.entity_type_is_or_subtype_of(&entity.meta().kind, &kind) {
                map.insert(id.clone(), entity.meta().name.clone());
            }
        }
    }
    if longhand_core::scene::should_include_narrator(map.iter().map(|(id, name)| (id.as_str(), name.as_str()))) {
        map.insert(longhand_core::scene::narrator_slug(), longhand_core::scene::NARRATOR_NAME.to_owned());
    }
    for scene in project.structure.documents() {
        if let Some(pov) = project.document(scene).and_then(|s| s.meta().pov.as_ref()) {
            let name = project.entity(pov).map_or_else(
                || {
                    if pov.as_str() == longhand_core::scene::NARRATOR_ID {
                        longhand_core::scene::NARRATOR_NAME.to_owned()
                    } else {
                        pov.to_string()
                    }
                },
                |e| e.meta().name.clone(),
            );
            map.entry(pov.clone()).or_insert(name);
        }
    }
    let mut choices: Vec<(Slug, String)> = map.into_iter().collect();
    choices.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then_with(|| a.0.cmp(&b.0)));
    choices
}

/// Every thread in the project, in stable order, with its palette index.
pub(super) fn all_threads(project: &Project) -> Vec<ThreadMark> {
    project
        .records::<Thread>()
        .iter()
        .enumerate()
        .map(|(index, (id, thread))| ThreadMark {
            id: id.clone(),
            title: thread.title.clone(),
            color: thread.color.clone(),
            index,
        })
        .collect()
}

/// "Move to chapter" lists every folder in binder order, regardless of hint.
pub(super) fn destination_folders(project: &Project) -> Vec<(Slug, String)> {
    let levels = project.levels();
    project
        .structure
        .sections
        .iter()
        .filter(|sec| !sec.is_file(levels))
        .map(|sec| (sec.id.clone(), sec.title.clone()))
        .collect()
}

/// Count direct children by kind, independently of their collation hints.
pub(super) fn summarize_children(folders: usize, documents: usize) -> String {
    if folders == 0 && documents == 0 {
        return "Empty".to_owned();
    }
    [(folders, "folder"), (documents, "document")]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, kind)| format!("{count} {kind}{}", if count == 1 { "" } else { "s" }))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Shared lookups for all document rows.
pub(super) struct Reader<'a> {
    project: &'a Project,
    pending: &'a Pending,
    timeline: Timeline,
    /// The events depicted in each document.
    shown: HashMap<&'a Slug, Vec<&'a Event>>,
    signals: SignalIndex,
    pov_order: HashMap<Slug, usize>,
}

impl<'a> Reader<'a> {
    pub(super) fn new(project: &'a Project, pending: &'a Pending, pov_choices: &[(Slug, String)]) -> Self {
        let mut shown: HashMap<&Slug, Vec<&Event>> = HashMap::new();
        for event in project.records::<Event>().values() {
            for scene in &event.depicted_in {
                shown.entry(scene).or_default().push(event);
            }
        }
        let pov_order = pov_choices.iter().enumerate().map(|(ix, (id, _))| (id.clone(), ix)).collect();
        Self {
            project,
            pending,
            timeline: project.timeline(),
            shown,
            signals: SignalIndex::new(project),
            pov_order,
        }
    }

    pub(super) fn document(
        &self,
        id: &Slug,
        section: Option<&longhand_core::structure::Section>,
        section_threads: &[Slug],
        depth: usize,
        index_in_section: usize,
    ) -> Option<DocumentRow> {
        let scene = self.project.document(id)?;
        let saved = scene.meta();
        let meta = self.pending.get(id).unwrap_or(saved).clone();
        let events = self.shown.get(id).map(Vec::as_slice).unwrap_or_default();
        let pov = meta.pov.as_ref().map(|id| {
            self.project.entity(id).map_or_else(
                || {
                    if id.as_str() == longhand_core::scene::NARRATOR_ID {
                        longhand_core::scene::NARRATOR_NAME.to_owned()
                    } else {
                        id.to_string()
                    }
                },
                |entity| entity.meta().name.clone(),
            )
        });
        let pov_index = meta.pov.as_ref().and_then(|id| self.pov_order.get(id).copied());
        let location = meta
            .location
            .as_ref()
            .map(|id| self.project.entity(id).map_or_else(|| id.to_string(), |e| e.meta().name.clone()));
        let author = self.project.effective_author_for_document(id, Some(&meta));
        Some(DocumentRow {
            hint: None,
            document: None,
            parent: None,
            excluded: false,
            label: crate::scene_title::display(&meta.title, scene.prose()),
            opening: opening_excerpt(scene.prose()),
            words: self.project.document_word_count(id),
            index_in_section,
            section: section.map(|s| s.id.clone()),
            depth,
            chapter: section.map_or_else(|| "Unplaced".to_owned(), |s| s.title.clone()),
            pov,
            pov_index,
            location,
            author,
            when: self.when(&meta, saved, events),
            threads: self.threads(&meta, section_threads, events),
            signals: self.signals.for_document(self.project, id),
            meta,
        })
    }

    fn when(&self, meta: &DocumentMeta, saved: &DocumentMeta, events: &[&Event]) -> When {
        let shown = |span: &Span| self.project.calendars().format(span, None);
        let Some(spec) = &meta.time else {
            let spans = events.iter().filter_map(|event| self.timeline.span(&TimeRef::Event(event.id.clone())));
            return match spans.reduce(|a, b| a.hull(&b)) {
                Some(span) => When::FromEvents(shown(&span), span),
                None => When::Undated,
            };
        };
        let item = TimeRef::Scene(meta.id.clone());
        let span = if saved.time.as_ref() == Some(spec) {
            let why = self.timeline.unresolved.iter().find(|(unresolved, _)| *unresolved == item);
            self.timeline.span(&item).ok_or_else(|| why.map_or_else(String::new, |(_, why)| why.clone()))
        } else {
            self.project.resolve_time(spec)
        };
        match span {
            Ok(span) => When::Own(shown(&span), span),
            Err(why) => When::Wrong(why),
        }
    }

    /// Its own threads, those inherited from enclosing sections, and those its events put it in.
    fn threads(&self, meta: &DocumentMeta, section_threads: &[Slug], events: &[&Event]) -> Vec<ThreadMark> {
        let mut ids: Vec<Slug> = Vec::new();
        for id in meta.threads.iter().chain(section_threads).chain(events.iter().flat_map(|event| self.project.event_threads(event))) {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        self.thread_marks(&ids)
    }

    pub(super) fn thread_marks(&self, ids: &[Slug]) -> Vec<ThreadMark> {
        let threads = self.project.records::<Thread>();
        ids.iter()
            .filter_map(|id| {
                let thread = threads.get(id)?;
                let index = threads.keys().position(|key| key == id)?;
                Some(ThreadMark { id: id.clone(), title: thread.title.clone(), color: thread.color.clone(), index })
            })
            .collect()
    }
}
