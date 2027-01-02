//! The brief separation beside a valid drag insertion boundary.

use std::time::Duration;

use gpui_base::{MotionStatus, Transition, TransitionState};
use gpui_kit::*;

struct Offset<K> {
    item: K,
    value: Pixels,
    transition: TransitionState<Pixels>,
}

/// Render offsets for items on either side of the insertion point. A moving
/// boundary retargets these values from their current position. The drop line
/// and the wrappers that resolve the target stay in their original geometry.
pub(crate) struct InsertionMotion<K>(Vec<Offset<K>>);

impl<K> Default for InsertionMotion<K> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: Clone + Eq> InsertionMotion<K> {
    pub(crate) fn sample(
        &mut self,
        neighbors: Option<&[Option<K>; 2]>,
        distance: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(neighbors) = neighbors.filter(|_| cx.has_active_drag() && !cx.reduce_motion()) else {
            self.0.clear();
            return;
        };
        let policy = Transition::new(Duration::from_millis(120));
        for item in neighbors.iter().flatten() {
            if !self.0.iter().any(|offset| offset.item == *item) {
                let transition = TransitionState::default();
                transition.sample(Pixels::ZERO, policy.clone(), window, cx);
                self.0.push(Offset { item: item.clone(), value: Pixels::ZERO, transition });
            }
        }
        self.0.retain_mut(|offset| {
            let target = match &neighbors {
                [Some(before), _] if *before == offset.item => -distance,
                [_, Some(after)] if *after == offset.item => distance,
                _ => Pixels::ZERO,
            };
            let sampled = offset.transition.sample(target, policy.clone(), window, cx);
            offset.value = sampled.value.round();
            target != Pixels::ZERO || sampled.status != MotionStatus::Finished
        });
    }

    pub(crate) fn offset(&self, item: &K) -> Pixels {
        self.0.iter().find(|offset| &offset.item == item).map_or(Pixels::ZERO, |offset| offset.value)
    }

    pub(crate) fn offsets(&self) -> impl Iterator<Item = (&K, Pixels)> {
        self.0.iter().map(|offset| (&offset.item, offset.value))
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}
