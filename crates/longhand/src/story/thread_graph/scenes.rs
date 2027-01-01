//! Scene positions, manuscript distances and lane summaries. The axis always
//! covers the whole scope, including filtered scenes and scenes in hidden lanes.

use std::collections::HashMap;

use longhand_core::Slug;
use longhand_core::num::LossyFrom as _;

use super::layout::{Edge, EdgeKind, Graph, Inputs, Lane, Node, Rect, pt};
use super::preferences::{Detail, Preferences};
use crate::manuscript::cards::words;
use crate::manuscript::model::{Gap, Manuscript, DocumentRow};

pub(super) fn distance(gap: Gap) -> String {
    let n = gap.scenes;
    format!("{n} {} · {}", if n == 1 { "scene" } else { "scenes" }, words(gap.words))
}

#[derive(Default)]
pub(super) struct Pacing {
    pub last: Option<usize>,
    pub longest: Option<(usize, usize, Gap)>,
    pub since: Gap,
    pub missing: Vec<String>,
    pub count: usize,
}

impl Pacing {
    pub fn of(book: &Manuscript, placed: usize, id: &Slug) -> Self {
        let mut report = Self::default();
        let mut chapters = book.scenes.chunk_by(|a, b| a.section == b.section);
        let member = |row: &DocumentRow| row.threads.iter().any(|mark| &mark.id == id);
        for chapter in chapters.by_ref() {
            if let Some(row) = chapter.first()
                && row.section.is_some()
                && !chapter.iter().any(member)
            {
                report.missing.push(row.chapter.clone());
            }
        }
        for (ix, row) in book.scenes.iter().enumerate() {
            if member(row) {
                report.count += 1;
                if ix >= placed {
                    continue;
                }
                if let Some(prev) = report.last
                    && report.since.scenes > 0
                    && report
                        .longest
                        .is_none_or(|(_, _, gap)| (report.since.words, report.since.scenes) > (gap.words, gap.scenes))
                {
                    report.longest = Some((prev, ix, report.since));
                }
                report.since = Gap::default();
                report.last = Some(ix);
            } else if ix < placed && report.last.is_some() {
                report.since.scenes += 1;
                report.since.words += row.words;
            }
        }
        report
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Column {
    pub left: f32,
    pub width: f32,
    pub matches: bool,
}

impl Column {
    pub fn center(self) -> f32 {
        self.left + self.width / 2.
    }
}

/// Widths in graph coordinates. The overview fits exactly, even for
/// unwritten scenes. Taller levels reserve enough room for readable labels.
pub(super) fn layout(
    book: &Manuscript,
    inputs: &Inputs,
    prefs: &Preferences,
    width: f32,
    unit: f32,
) -> (Graph, Vec<Column>) {
    let count = f32::lossy_from(book.scenes.len().max(1));
    let mean = (book.scenes.iter().map(|s| f32::lossy_from(s.words)).sum::<f32>() / count).max(1.);
    let weights =
        book.scenes.iter().map(|scene| if prefs.words { (f32::lossy_from(scene.words) / mean).max(0.12) } else { 1. });
    let available = width.max(1.) / weights.clone().sum::<f32>().max(0.01);
    let (stride, lane_h, node_h, base) = match prefs.detail {
        Detail::Overview => (available, 48., 14., 0.),
        Detail::Compact => (132. * unit, 56., 28., 98.),
        Detail::Cards => (216. * unit, 84., 48., 176.),
    };
    let lane_h = lane_h * unit;
    let node_h = node_h * unit;
    let mut left = 0.;
    let columns: Vec<_> = book
        .scenes
        .iter()
        .zip(weights)
        .map(|(scene, weight)| {
            let width = (stride * weight).max(base * unit);
            let col = Column { left, width, matches: book.planning.filters.matches(scene) };
            left += width;
            col
        })
        .collect();
    let mut graph = Graph {
        width: if prefs.detail == Detail::Overview { width.max(1.) } else { left },
        height: lane_h * f32::lossy_from(inputs.lanes.len()),
        columns: inputs.story.clone(),
        dated_columns: columns.len(),
        ..Graph::default()
    };
    let places: HashMap<_, _> = inputs.story.iter().enumerate().map(|(ix, id)| (id, ix)).collect();
    let mut shared = HashMap::new();
    for (l, spec) in inputs.lanes.iter().enumerate() {
        let top = lane_h * f32::lossy_from(l);
        let mut lane = Lane { thread: spec.thread.clone(), top, height: lane_h, nodes: Vec::new(), rows: 1 };
        for scene in &spec.members {
            let Some(&column) = places.get(scene) else { continue };
            let Some(col) = columns.get(column).filter(|c| c.matches) else { continue };
            let w = match prefs.detail {
                Detail::Overview => (col.width * 0.72).clamp(1., node_h),
                Detail::Compact => (col.width - 12. * unit).min(142. * unit),
                Detail::Cards => (col.width - 24. * unit).min(208. * unit),
            };
            let h = if prefs.detail == Detail::Overview { node_h.min(w.max(7. * unit)) } else { node_h };
            let rect = Rect { x: col.center() - w / 2., y: top + (lane_h - h) / 2., w, h };
            let n = graph.nodes.len();
            if column < inputs.dated
                && spec.thread.is_some()
                && let Some(&from) = lane.nodes.last()
                && let Some(prev) = graph.nodes.get(from)
            {
                graph.edges.push(Edge {
                    kind: EdgeKind::Thread,
                    from,
                    to: n,
                    route: vec![pt(prev.rect.right(), rect.center_y()), pt(rect.x, rect.center_y())],
                });
            }
            if let Some(from) = shared.insert(scene, n)
                && let Some(prev) = graph.nodes.get(from)
            {
                graph.edges.push(Edge {
                    kind: EdgeKind::Shared,
                    from,
                    to: n,
                    route: vec![pt(rect.center_x(), prev.rect.bottom()), pt(rect.center_x(), rect.y)],
                });
            }
            graph.nodes.push(Node { event: scene.clone(), lane: l, row: 0, column, dated: true, rect });
            lane.nodes.push(n);
        }
        graph.lanes.push(lane);
    }
    (graph, columns)
}
