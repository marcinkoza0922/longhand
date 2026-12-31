//! longhand: animate one visible branch while the scroll extent and navigation
//! use the final flattened tree.
use super::*;
use crate::motion::{MotionStatus, Transition, TransitionState};
use gpui::{Bounds, ContentMask, Pixels, Point, PositionedRow, px};
use std::time::Duration;

pub(super) struct Branch {
    id: SharedString,
    parent: usize,
    target: f32,
    clock: TransitionState<f32>,
    offset: Pixels,
    height: Pixels,
    viewport: Pixels,
    count: usize,
    started: bool,
    outgoing: Option<Rc<gpui::PreviousPaint>>,
    selection: Option<usize>,
}


impl TreeState {
    /// Opt in to disclosure motion for explicit user toggles.
    pub fn animate_branches(mut self) -> Self {
        self.animate_branches = true;
        self
    }

    pub fn set_branch_motion(&mut self, enabled: bool) {
        self.animate_branches = enabled;
        self.branch = None;
    }

    pub(super) fn prepare_branch(
        &mut self,
        parent: usize,
        event: &TreeEvent,
        cx: &App,
    ) -> Option<Branch> {
        if !self.animate_branches || cx.reduce_motion() || cx.has_active_drag() {
            return None;
        }
        let (id, target) = match event {
            TreeEvent::Expanded(id) => (id, 1.),
            TreeEvent::Collapsed(id) => (id, 0.),
        };
        let (height, viewport, offset) = self.geometry?;
        if height <= px(0.) {
            return None;
        }
        let top = height * parent + offset;
        if top + height <= px(0.) || top >= viewport {
            return None;
        }
        let previous = self.branch.take().filter(|branch| branch.id == *id);
        let started = previous.as_ref().is_some_and(|branch| branch.started);
        let clock = previous.map(|branch| branch.clock).unwrap_or_default();
        let mut branch = Branch {
            id: id.clone(),
            parent,
            target,
            clock,
            height,
            viewport,
            offset,
            count: 0,
            started,
            outgoing: None,
            selection: self.selected_ix,
        };
        if target == 0. {
            branch.count = self.descendants(parent);
        }
        Some(branch)
    }

    fn descendants(&self, parent: usize) -> usize {
        let depth = self.entries[parent].depth();
        self.entries
            .iter()
            .skip(parent + 1)
            .take_while(|row| row.depth() > depth)
            .count()
    }

    pub(super) fn positioned(
        &mut self,
        (bounds, height, offset): (Bounds<Pixels>, Pixels, Point<Pixels>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Vec<PositionedRow>> {
        let drawings = std::mem::take(&mut *self.drawings.borrow_mut());
        self.geometry = Some((height, bounds.size.height, offset.y));
        let mut branch = self.branch.take()?;
        if cx.reduce_motion()
            || cx.has_active_drag()
            || branch.offset != offset.y
            || branch.height != height
            || branch.viewport != bounds.size.height
            || branch.selection != self.selected_ix
            || height <= px(0.)
        {
            return None;
        }
        if branch.target == 0. && branch.outgoing.is_none() {
            let mut visible = drawings
                .iter()
                .filter(|(ix, _)| *ix > branch.parent && *ix <= branch.parent + branch.count);
            if let Some((_, first)) = visible.next() {
                let end = visible.last().map_or(first.end, |(_, range)| range.end);
                branch.outgoing = window.previous_paint(first.start..end).map(Rc::new);
            }
        }
        let policy = Transition::new(Duration::from_millis(120));
        if branch.target == 1. && branch.count == 0 {
            branch.count = self.descendants(branch.parent);
        }
        if !branch.started {
            branch.started = true;
            branch
                .clock
                .sample(1. - branch.target, policy.clone(), window, cx);
        }
        let sample = branch.clock.sample(branch.target, policy, window, cx);
        if sample.status == MotionStatus::Finished {
            return None;
        }
        let rows = self.place(&branch, sample.value, bounds, window, cx);
        self.branch = Some(branch);
        Some(rows)
    }

    fn place(
        &mut self,
        branch: &Branch,
        progress: f32,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<PositionedRow> {
        let Branch {
            parent,
            height,
            offset,
            viewport,
            count,
            ..
        } = *branch;
        let mut rows = Vec::new();
        let first = (-offset.to_f64() / height.to_f64()).floor() as usize;
        for ix in first..=parent {
            let entry = &mut self.entries[ix];
            entry.disclosure = (ix == parent).then_some(progress);
            let item = self.row(ix, &self.entries[ix], window, cx);
            self.entries[ix].disclosure = None;
            rows.push(PositionedRow {
                index: Some(ix),
                item,
                top: offset + height * ix,
                clip: None,
            });
        }
        let start = offset + height * (parent + 1);
        let band = (height * count).min((viewport - start).max(px(0.))) * progress;
        let mut clip = bounds;
        clip.origin.y += start;
        clip.size.height = band;
        let mut top = start;
        if branch.target == 1. {
            for child in 0..count {
                if top >= start + band {
                    break;
                }
                let ix = parent + 1 + child;
                let item = self.row(ix, &self.entries[ix], window, cx);
                rows.push(PositionedRow {
                    index: Some(ix),
                    item,
                    top,
                    clip: Some(ContentMask { bounds: clip }),
                });
                top += height;
            }
        } else if let Some(drawing) = branch.outgoing.clone() {
            let item = gpui::canvas(
                |_, _, _| (),
                move |_, (), window, _| {
                    window.paint_previous(&drawing, gpui::point(px(0.), px(0.)));
                },
            )
            .into_any_element();
            rows.push(PositionedRow {
                index: None,
                item,
                top,
                clip: Some(ContentMask { bounds: clip }),
            });
        }
        top = start + band;
        let following = parent + 1 + if branch.target == 1. { count } else { 0 };
        for ix in following..self.entries.len() {
            if top >= viewport {
                break;
            }
            rows.push(PositionedRow {
                index: Some(ix),
                item: self.row(ix, &self.entries[ix], window, cx),
                top,
                clip: None,
            });
            top += height;
        }
        rows
    }
}
