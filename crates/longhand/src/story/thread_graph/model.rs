//! What the thread graph's lanes and nodes show, worked out from the
//! project beside the layout: each lane's title, detail and color, each
//! event's title, date, staleness and tooltip, and the years along the axis.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::story::time::TimeRef;
use longhand_core::story::{Calendars, Event, RecordRef, Thread};
use longhand_core::{Project, Slug};

use super::layout::{Graph, Inputs, Spacing};

/// What a lane shows in its title.
pub(super) struct LaneInfo {
    pub(super) title: SharedString,
    /// "Main plot · 5 events".
    pub(super) detail: SharedString,
    /// The thread's `color` key and its index among the threads (`None`
    /// for Unthreaded).
    pub(super) color: Option<(Option<String>, usize)>,
}

/// What a node shows.
pub(super) struct EventInfo {
    pub(super) title: SharedString,
    /// The short date; `None` if undated.
    pub(super) date: Option<SharedString>,
    pub(super) stale: bool,
    pub(super) tooltip: SharedString,
}

/// The graph of a project and what its nodes and lanes show.
#[derive(Default)]
pub(super) struct Model {
    pub(super) graph: Rc<Graph>,
    /// What the graph is laid out from, to lay it out again at another
    /// spacing or zoom.
    pub(super) inputs: Inputs,
    /// The project's calendars, for the axis to scale.
    pub(super) calendars: Calendars,
    pub(super) lanes: Vec<LaneInfo>,
    pub(super) events: HashMap<Slug, EventInfo>,
    /// A label on the axis by order where the year changes: (column, year).
    pub(super) years: Vec<(usize, SharedString)>,
}

impl Model {
    pub(super) fn build(project: &Project, spacing: Spacing) -> Self {
        let threads = project.records::<Thread>();
        let events = project.records::<Event>();
        let timeline = project.timeline();
        let calendars = project.calendars();
        let inputs = Inputs::new(threads, events, &timeline);
        let graph = inputs.layout(spacing);

        let lanes = (graph.lanes.iter())
            .map(|lane| {
                let count = lane.nodes.len();
                let plural = if count == 1 { "event" } else { "events" };
                match lane.thread.as_ref().and_then(|id| threads.get(id)) {
                    Some(thread) => LaneInfo {
                        title: non_empty(&thread.title, &thread.id).into(),
                        detail: format!("{} · {count} {plural}", thread.kind.label()).into(),
                        color: Some((
                            thread.color.clone(),
                            threads.keys().position(|id| id == &thread.id).unwrap_or(0),
                        )),
                    },
                    None => LaneInfo {
                        title: "Unthreaded".into(),
                        detail: format!("{count} {plural} in no thread").into(),
                        color: None,
                    },
                }
            })
            .collect();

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
        Self { graph: Rc::new(graph), inputs, calendars: calendars.clone(), lanes, events: infos, years }
    }

    /// Lay the graph out again at another spacing or zoom.
    pub(super) fn relayout(&mut self, spacing: Spacing) {
        self.graph = Rc::new(self.inputs.layout(spacing));
    }
}

fn non_empty(title: &str, id: &Slug) -> String {
    if title.trim().is_empty() { id.to_string() } else { title.to_owned() }
}
