//! What the thread graph's lanes and nodes show, worked out from the
//! project beside the layout: each lane's title, detail, color and staleness,
//! each event or scene node's title, subtitle, staleness and tooltip, and the
//! axis labels along the top.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::story::time::TimeRef;
use longhand_core::story::{Calendars, Event, RecordRef, Thread};
use longhand_core::{Project, Slug};

use super::ThreadMode;
use super::layout::{Graph, Inputs, LaneSpec, Spacing};
use super::preferences::Preferences;
use super::scenes::{self, Column, Pacing};
use crate::manuscript::cards::words;
use crate::manuscript::model::{Filters, Line, Manuscript, Pending};

/// What a lane shows in its title.
pub(super) struct LaneInfo {
    pub(super) title: SharedString,
    /// "Main plot · 5 events" or "Main plot · 4 scenes".
    pub(super) detail: SharedString,
    /// The thread's `color` key and its index among the threads (`None`
    /// for Unthreaded).
    pub(super) color: Option<(Option<String>, usize)>,
    /// Whether the thread record is stale against changed scenes.
    pub(super) stale: bool,
}

/// What a node shows (an Event in Story mode, or a Scene in Manuscript mode).
pub(super) struct EventInfo {
    pub(super) title: SharedString,
    /// The short date (Events mode) or word count and POV (Manuscript mode).
    pub(super) date: Option<SharedString>,
    pub(super) stale: bool,
    pub(super) tooltip: SharedString,
}

/// The graph of a project and what its nodes and lanes show.
#[derive(Default)]
pub(super) struct Model {
    pub(super) mode: ThreadMode,
    pub(super) book: Manuscript,
    /// The unplaced tail has no position in the story.
    pub(super) placed: usize,
    pub(super) columns: Vec<Column>,
    pub(super) threads: BTreeMap<Slug, Thread>,
    pub(super) order: Vec<Slug>,
    pub(super) counts: BTreeMap<Slug, usize>,
    pub(super) pacing: BTreeMap<Slug, Pacing>,
    pub(super) scope_title: Option<String>,
    pub(super) graph: Rc<Graph>,
    /// What the graph is laid out from, to lay it out again at another
    /// spacing or zoom.
    pub(super) inputs: Inputs,
    /// The project's calendars, for the axis to scale.
    pub(super) calendars: Calendars,
    pub(super) lanes: Vec<LaneInfo>,
    pub(super) events: HashMap<Slug, EventInfo>,
    /// Axis labels by order: (column, year or section title).
    pub(super) years: Vec<(usize, SharedString)>,
}

impl Model {
    pub(super) fn build(
        project: &Project,
        mode: ThreadMode,
        scope: Option<&Slug>,
        filters: &Filters,
        pending: &Pending,
        prefs: &Preferences,
    ) -> Self {
        let mut book = Manuscript::in_section(project, pending, scope);
        book.planning.filters = filters.clone();
        let threads = project.records::<Thread>();
        let events = project.records::<Event>();
        let timeline = project.timeline();
        let mut inputs = Inputs::new(threads, events, &timeline);
        let order = inputs.lanes.iter().filter_map(|lane| lane.thread.clone()).collect();
        let counts = inputs.lanes.iter().filter_map(|lane| Some((lane.thread.clone()?, lane.members.len()))).collect();
        let loose = book.lines.iter().find_map(|line| match line {
            Line::Unplaced(heading) => Some(heading.scenes),
            Line::Section(_) | Line::Document(_) | Line::Gap(_) => None,
        });
        let placed = book.scenes.len().saturating_sub(loose.unwrap_or(0));
        let pacing = threads.keys().map(|id| (id.clone(), Pacing::of(&book, placed, id))).collect();
        let mut model = Self {
            mode,
            book,
            placed,
            threads: threads.clone(),
            order,
            counts,
            pacing,
            calendars: project.calendars().clone(),
            ..Self::default()
        };
        if mode == ThreadMode::Manuscript {
            model.scope_title = scope.and_then(|id| project.structure.section(id)).map(|s| s.title.clone());
            inputs = model.document_inputs(project, inputs.lanes);
        }
        prefs.arrange(&mut inputs.lanes, |id| threads.get(id).map(|t| t.kind));
        model.inputs = inputs;
        match mode {
            ThreadMode::Events => {
                model.relayout(Spacing::Order);
                model.event_labels(project);
                model.lanes = lane_infos(project, threads, &model.graph, "event", "events");
            }
            ThreadMode::Manuscript => {
                model.layout_scenes(prefs, 1000., 1.);
                model.lanes = lane_infos(project, threads, &model.graph, "scene", "scenes");
            }
        }
        model
    }

    fn event_labels(&mut self, project: &Project) {
        let graph = &self.graph;
        let calendars = &self.calendars;
        let events = project.records::<Event>();
        let timeline = project.timeline();
        let mut infos = HashMap::new();
        for (id, event) in events {
            let span = timeline.span(&TimeRef::Event(id.clone()));
            let date = match (&event.time, span) {
                (Some(time), Some(span)) => {
                    Some(time.label.clone().unwrap_or_else(|| calendars.format(&span, None)).into())
                }
                _ => None,
            };
            let stale = project.staleness(&RecordRef::Event(id.clone()));
            let title = non_empty(&event.title, id);
            let mut tooltip = format!(
                "{title}\n{}",
                match (&date, &event.time) {
                    (Some(date), _) => SharedString::to_string(date),
                    (None, Some(_)) => "Its time doesn't resolve".to_owned(),
                    (None, None) => "Undated".to_owned(),
                }
            );
            if let Some(stale) = &stale {
                let scenes: Vec<String> = stale.scenes.iter().map(|(scene, _)| scene.to_string()).collect();
                tooltip.push_str(&format!("\nStale: based on scenes that changed ({})", scenes.join(", ")));
            }
            let date = date.or_else(|| event.time.as_ref().map(|_| "Time doesn't resolve".into()));
            infos.insert(
                id.clone(),
                EventInfo { title: title.into(), date, stale: stale.is_some(), tooltip: tooltip.into() },
            );
        }

        let mut years = Vec::new();
        let mut last = None;
        for (column, id) in graph.columns.iter().enumerate().take(graph.dated_columns) {
            let Some(span) = timeline.span(&TimeRef::Event(id.clone())) else { continue };
            let year = calendars.date_at(span.start, None).year;
            if last != Some(year) {
                let label = match calendars.default_calendar().epoch_label.as_str() {
                    "" => year.to_string(),
                    epoch => format!("{year} {epoch}"),
                };
                years.push((column, label.into()));
                last = Some(year);
            }
        }
        self.events = infos;
        self.years = years;
    }

    fn document_inputs(&mut self, project: &Project, mut lanes: Vec<LaneSpec>) -> Inputs {
        let mut shown: HashMap<&Slug, Vec<&Event>> = HashMap::new();
        for event in project.records::<Event>().values() {
            for id in &event.depicted_in {
                shown.entry(id).or_default().push(event);
            }
        }
        lanes.retain(|lane| lane.thread.is_some());
        let mut slots = HashMap::new();
        for (ix, lane) in lanes.iter_mut().enumerate() {
            lane.members.clear();
            slots.insert(lane.thread.clone(), ix);
        }
        let mut unthreaded = Vec::new();
        let mut story = Vec::new();
        let mut last_section = None;
        let mut enclosing = Vec::new();
        for (ix, row) in self.book.scenes.iter().enumerate() {
            let chapter = if row.section.is_none() && ix < self.placed { "Manuscript" } else { &row.chapter };
            if last_section != Some(&row.section) || ix == self.placed {
                self.years.push((ix, SharedString::from(chapter.to_owned())));
                last_section = Some(&row.section);
                enclosing.clear();
                if let Some(id) = &row.section {
                    enclosing.extend(project.structure.ancestors(id));
                    enclosing.extend(project.structure.section(id));
                }
            }
            story.push(row.id().clone());
            let mut detail = words(row.words);
            if let Some(pov) = &row.pov {
                detail.push_str(&format!(" · {pov}"));
            }
            let mut tooltip = format!("{}\n{chapter} · {detail}", row.label);
            for mark in &row.threads {
                let mut sources = Vec::new();
                for section in &enclosing {
                    if section.threads.contains(&mark.id) {
                        sources.push(format!("section “{}”", section.title));
                    }
                }
                for event in shown.get(row.id()).into_iter().flatten() {
                    if project.event_threads(event).any(|id| id == &mark.id) {
                        sources.push(format!("event “{}”", non_empty(&event.title, &event.id)));
                    }
                }
                tooltip.push_str(&format!("\n{}", mark.title));
                if !sources.is_empty() {
                    let via = if row.meta.threads.contains(&mark.id) { "Also inherited" } else { "Inherited" };
                    tooltip.push_str(&format!(" · {via} from {}", sources.join(", ")));
                }
                if let Some(&slot) = slots.get(&Some(mark.id.clone()))
                    && let Some(lane) = lanes.get_mut(slot)
                {
                    lane.members.push(row.id().clone());
                }
            }
            if row.threads.is_empty() {
                unthreaded.push(row.id().clone());
            }
            self.events.insert(
                row.id().clone(),
                EventInfo {
                    title: row.label.clone().into(),
                    date: Some(detail.into()),
                    stale: false,
                    tooltip: tooltip.into(),
                },
            );
        }
        if !unthreaded.is_empty() {
            lanes.push(LaneSpec { thread: None, members: unthreaded });
        }
        Inputs { lanes, dated: self.placed, story, ..Inputs::default() }
    }

    pub(super) fn layout_scenes(&mut self, prefs: &Preferences, width: f32, unit: f32) {
        let (graph, columns) = scenes::layout(&self.book, &self.inputs, prefs, width, unit);
        self.graph = Rc::new(graph);
        self.columns = columns;
    }

    pub(super) fn relayout(&mut self, spacing: Spacing) {
        self.graph = Rc::new(self.inputs.layout(spacing));
    }
}

fn lane_infos(
    project: &Project,
    threads: &BTreeMap<Slug, Thread>,
    graph: &Graph,
    one: &str,
    many: &str,
) -> Vec<LaneInfo> {
    graph
        .lanes
        .iter()
        .map(|lane| {
            let count = lane.nodes.len();
            let plural = if count == 1 { one } else { many };
            match lane.thread.as_ref().and_then(|id| threads.get(id)) {
                Some(thread) => LaneInfo {
                    title: non_empty(&thread.title, &thread.id).into(),
                    detail: format!("{} · {count} {plural}", thread.kind.label()).into(),
                    color: Some((thread.color.clone(), threads.keys().position(|id| id == &thread.id).unwrap_or(0))),
                    stale: project.staleness(&RecordRef::Thread(thread.id.clone())).is_some(),
                },
                None => LaneInfo {
                    title: "Unthreaded".into(),
                    detail: format!("{count} {plural} in no thread").into(),
                    color: None,
                    stale: false,
                },
            }
        })
        .collect()
}

fn non_empty(title: &str, id: &Slug) -> String {
    if title.trim().is_empty() { id.to_string() } else { title.to_owned() }
}
