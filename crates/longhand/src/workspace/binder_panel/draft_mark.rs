//! The current Draft document's binder dot crossfades in the row's reserved end space.

use std::{collections::HashMap, time::Duration};

use gpui_base::{Transition, TransitionState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Default)]
pub(in crate::workspace) struct DraftMarks {
    view: Option<EntityId>,
    opacities: HashMap<SharedString, TransitionState<f32>>,
}

impl DraftMarks {
    pub(super) fn sample(
        &mut self,
        draft: Option<&(EntityId, SharedString)>,
        window: &mut Window,
        cx: &mut App,
    ) -> HashMap<SharedString, f32> {
        let Some((view, current)) = draft else {
            *self = Self::default();
            return HashMap::new();
        };
        let same_view = self.view == Some(*view);
        if !same_view {
            self.view = Some(*view);
            self.opacities.clear();
        }
        let policy = Transition::new(Duration::from_millis(120));
        self.opacities.entry(current.clone()).or_insert_with(|| {
            let state = TransitionState::default();
            if same_view {
                state.sample(0., policy.clone(), window, cx);
            }
            state
        });
        let mut drawn = HashMap::new();
        self.opacities.retain(|id, state| {
            let target = if id == current { 1. } else { 0. };
            let opacity = state.sample(target, policy.clone(), window, cx).value;
            let show = id == current || opacity > 0.;
            if show {
                drawn.insert(id.clone(), opacity);
            }
            show
        });
        drawn
    }
}

pub(super) fn dot(ix: usize, id: &SharedString, color: Hsla, opacity: f32, current: bool) -> impl IntoElement {
    let name = format!("binder-draft-{id}");
    let label = "Current document in Draft";
    div().id(("binder-draft", ix)).debug_selector(move || name)
        .size_1p5().rounded_full().bg(color.opacity(opacity))
        .when(current, |dot| dot.role(Role::Image).aria_label(label).tooltip(crate::keys::tip(label)))
}
