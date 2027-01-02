//! Brief, local feedback after an explicit jump to something specific.

use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

pub(crate) const DURATION: Duration = Duration::from_millis(450);
pub(crate) const OPACITY: f32 = 0.22;
const FRAME: Duration = Duration::from_millis(30);

/// The caller puts down the initial tint immediately. Dropping the task
/// interrupts it. A zero sample clears the tint.
pub(crate) fn fade<T: 'static>(
    cx: &mut Context<T>,
    mut sample: impl FnMut(&mut T, f32, &mut Context<T>) + 'static,
) -> Task<()> {
    fade_for(DURATION, cx, move |owner, factor, cx| sample(owner, OPACITY * factor, cx))
}

pub(crate) fn fade_for<T: 'static>(
    duration: Duration,
    cx: &mut Context<T>,
    mut sample: impl FnMut(&mut T, f32, &mut Context<T>) + 'static,
) -> Task<()> {
    let reduce_motion = cx.reduce_motion();
    let start = cx.background_executor().now();
    cx.spawn(async move |this, cx| {
        loop {
            let delay = if reduce_motion { duration } else { FRAME };
            cx.background_executor().timer(delay).await;
            let elapsed = cx.background_executor().now().saturating_duration_since(start);
            let remaining = 1. - (elapsed.as_secs_f32() / duration.as_secs_f32()).min(1.);
            if this.update(cx, |this, cx| sample(this, remaining * remaining, cx)).is_err()
                || remaining == 0.
            {
                break;
            }
        }
    })
}

pub(crate) struct Arrival<K> {
    target: Option<K>,
    opacity: f32,
    task: Option<Task<()>>,
}

impl<K> Default for Arrival<K> {
    fn default() -> Self {
        Self { target: None, opacity: 0., task: None }
    }
}

impl<K: PartialEq + 'static> Arrival<K> {
    pub(crate) fn flash<T: 'static>(
        &mut self,
        target: K,
        field: fn(&mut T) -> &mut Self,
        cx: &mut Context<T>,
    ) {
        self.flash_for(DURATION, target, field, cx);
    }

    pub(crate) fn flash_for<T: 'static>(
        &mut self,
        duration: Duration,
        target: K,
        field: fn(&mut T) -> &mut Self,
        cx: &mut Context<T>,
    ) {
        self.target = Some(target);
        self.opacity = OPACITY;
        self.task = Some(fade_for(duration, cx, move |owner, factor, cx| {
            if factor == 0. {
                field(owner).clear();
            } else {
                field(owner).opacity = OPACITY * factor;
            }
            cx.notify();
        }));
        cx.notify();
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn target(&self) -> Option<&K> {
        self.target.as_ref()
    }

    pub(crate) fn tint(&self, key: &K, cx: &App) -> Option<Hsla> {
        self.snapshot(cx).filter(|(target, _)| *target == key).map(|(_, tint)| tint)
    }

    pub(crate) fn snapshot(&self, cx: &App) -> Option<(&K, Hsla)> {
        self.target.as_ref().map(|target| (target, cx.theme().primary.opacity(self.opacity)))
    }

    pub(crate) fn overlay(&self, key: &K, cx: &App) -> Option<Div> {
        self.tint(key, cx).map(paint)
    }
}

/// Place first inside the target so its label and controls paint over the tint.
pub(crate) fn paint(tint: Hsla) -> Div {
    div().absolute().inset_0().rounded_sm().bg(tint).debug_selector(|| "arrival-highlight".into())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{AppContext as _, TestAppContext};

    use super::{Arrival, OPACITY};

    #[derive(Default)]
    struct Example {
        arrival: Arrival<&'static str>,
    }

    #[gpui::test]
    fn arrival_fades_then_expires_and_retrigger_replaces_the_old_timer(cx: &mut TestAppContext) {
        let view = cx.new(|_| Example::default());
        let flash = |target, cx: &mut TestAppContext| {
            view.update(cx, |view, cx| view.arrival.flash(target, |v| &mut v.arrival, cx));
            cx.run_until_parked();
        };
        let advance = |ms, cx: &mut TestAppContext| {
            cx.executor().advance_clock(Duration::from_millis(ms));
            cx.run_until_parked();
        };
        let opacity = |cx: &mut TestAppContext| view.read_with(cx, |view, _| view.arrival.opacity);
        cx.update(|cx| cx.set_reduce_motion(false));
        flash("first", cx);
        assert_eq!(opacity(cx), OPACITY);
        advance(225, cx);
        let middle = opacity(cx);
        assert!(middle > 0. && middle < OPACITY, "the tint mid-fade has opacity {middle}");
        flash("second", cx);
        assert_eq!(opacity(cx), OPACITY);
        advance(275, cx);
        view.read_with(cx, |view, _| assert_eq!(view.arrival.target(), Some(&"second")));
        advance(180, cx);
        view.read_with(cx, |view, _| assert_eq!(view.arrival.target(), None));

        cx.update(|cx| cx.set_reduce_motion(true));
        flash("still", cx);
        advance(225, cx);
        assert_eq!(opacity(cx), OPACITY);
        advance(225, cx);
        view.read_with(cx, |view, _| assert_eq!(view.arrival.target(), None));
    }
}
