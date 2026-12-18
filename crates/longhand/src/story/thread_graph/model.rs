//! What the thread graph's lanes and nodes show, worked out from the
//! project beside the layout: each lane's title, detail, color and staleness,
//! each event or scene node's title, subtitle, staleness and tooltip, and the
//! axis labels along the top.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::story::records::ThreadKind;
use longhand_core::story::time::TimeRef;
use longhand_core::story::{Calendars, Event, RecordRef, Thread};
use longhand_core::{Project, Slug};

use super::ThreadMode;
use super::layout::{Graph, Inputs, LaneSpec, Spacing};
use crate::manuscript::model::{Filters, Manuscript, Pending};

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
    /// The short date (Events mode) or chapter/section title (Manuscript mode).
    pub(super) date: Option<SharedString>,
    pub(super) stale: bool,
    pub(super) tooltip: SharedString,
}

/// The graph of a project and what its nodes and lanes show.
#[derive(Default)]
pub(super) struct Model {
    pub(super) mode: ThreadMode,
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
        spacing: Spacing,
    ) -> Self {
        match mode {
            ThreadMode::Events => Self::build_events(project, spacing),
            ThreadMode::Manuscript => Self::build_manuscript(project, scope, filters),
        }
    }

    fn build_events(project: &Project, spacing: Spacing) -> Self {
        let threads = project.records::<Thread>();
        let events = project.records::<Event>();
        let timeline = project.timeline();
        let calendars = project.calendars();
        let inputs = Inputs::new(threads, events, &timeline);
        let graph = inputs.layout(spacing);

        let lanes = lane_infos(project, threads, &graph, "event", "events");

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
        Self {
            mode: ThreadMode::Events,
            scope_title: None,
            graph: Rc::new(graph),
            inputs,
            calendars: calendars.clone(),
            lanes,
            events: infos,
            years,
        }
    }

    fn build_manuscript(project: &Project, scope: Option<&Slug>, filters: &Filters) -> Self {
        let threads = project.records::<Thread>();
        let calendars = project.calendars();
        let pending = Pending::new();
        let book = Manuscript::in_section(project, &pending, scope);
        let scope_title = scope.and_then(|id| project.structure.section(id)).map(|s| s.title.clone());

        let scenes: Vec<&crate::manuscript::model::SceneRow> =
            book.scenes.iter().filter(|row| filters.matches(row)).collect();
        let story: Vec<Slug> = scenes.iter().map(|s| s.id().clone()).collect();

        let mut sorted_threads: Vec<&Thread> = threads.values().collect();
        let kind_rank = |kind: ThreadKind| ThreadKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        sorted_threads.sort_by(|a, b| {
            (kind_rank(a.kind), a.title.to_lowercase(), &a.id).cmp(&(kind_rank(b.kind), b.title.to_lowercase(), &b.id))
        });

        let mut lane_specs: Vec<LaneSpec> = sorted_threads
            .into_iter()
            .map(|thread| {
                let members: Vec<Slug> = scenes
                    .iter()
                    .filter(|row| row.threads.iter().any(|t| t.id == thread.id))
                    .map(|row| row.id().clone())
                    .collect();
                LaneSpec { thread: Some(thread.id.clone()), members }
            })
            .collect();
        let unthreaded: Vec<Slug> =
            scenes.iter().filter(|row| row.threads.is_empty()).map(|row| row.id().clone()).collect();
        if !unthreaded.is_empty() {
            lane_specs.push(LaneSpec { thread: None, members: unthreaded });
        }

        let dated = story.len();
        let inputs = Inputs { lanes: lane_specs, story, dated, spans: HashMap::new(), leads_to: Vec::new() };
        let graph = inputs.layout(Spacing::Order);
        let lanes = lane_infos(project, threads, &graph, "scene", "scenes");

        let mut infos = HashMap::new();
        for row in &scenes {
            let thread_names: Vec<&str> = row.threads.iter().map(|t| t.title.as_str()).collect();
            let mut tooltip = format!("{}\n{}", row.label, row.chapter);
            if !thread_names.is_empty() {
                tooltip.push_str(&format!("\nThreads: {}", thread_names.join(", ")));
            }
            infos.insert(
                row.id().clone(),
                EventInfo {
                    title: row.label.clone().into(),
                    date: Some(row.chapter.clone().into()),
                    stale: false,
                    tooltip: tooltip.into(),
                },
            );
        }

        let mut years = Vec::new();
        let mut last_chapter: Option<String> = None;
        for (column, id) in graph.columns.iter().enumerate() {
            let Some(row) = scenes.iter().find(|s| s.id() == id) else { continue };
            if last_chapter.as_deref() != Some(row.chapter.as_str()) {
                years.push((column, row.chapter.clone().into()));
                last_chapter = Some(row.chapter.clone());
            }
        }

        Self {
            mode: ThreadMode::Manuscript,
            scope_title,
            graph: Rc::new(graph),
            inputs,
            calendars: calendars.clone(),
            lanes,
            events: infos,
            years,
        }
    }

    /// Lay the graph out again at another spacing or zoom.
    pub(super) fn relayout(&mut self, spacing: Spacing) {
        let spacing = match self.mode {
            ThreadMode::Events => spacing,
            ThreadMode::Manuscript => Spacing::Order,
        };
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
                    color: Some((
                        thread.color.clone(),
                        threads.keys().position(|id| id == &thread.id).unwrap_or(0),
                    )),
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
