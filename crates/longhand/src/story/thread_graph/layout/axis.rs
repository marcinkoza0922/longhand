//! The x axis to scale: story time (ticks, which are seconds) to content
//! x. Linear within each **stretch**; an empty stretch wider than
//! [`BREAK_OVER`] at the current zoom is cut down to a **break**
//! [`BREAK_W`] wide. Also the zoom's limits and fitting the dated events
//! to a width.

use longhand_core::num::LossyFrom as _;

/// An empty stretch wider than this is cut down to a break.
pub const BREAK_OVER: f32 = 640.;
/// A break's width, from the end of what comes before it to the start of
/// what comes after.
pub const BREAK_W: f32 = 96.;
/// The most zoomed in: an hour across 400 px.
pub const MAX_SCALE: f64 = 400. / 3600.;
/// The least zoomed in: a thousand years across 1,000 px.
pub const MIN_SCALE: f64 = 1000. / (1000. * 365.25 * 86400.);
/// The widest the graph may get, so pixel positions (`f32`) stay precise.
pub const MAX_WIDTH: f32 = 4_000_000.;
/// How much one step zooms in or out.
pub const ZOOM_STEP: f64 = 1.25;

/// A part of the axis drawn linearly: ticks from `start` to `end` from
/// content x `x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    pub start: i64,
    /// Where its last node ends, in ticks (a node is wider than an instant).
    pub end: f64,
    pub x: f32,
}

/// An empty stretch cut down: from content x `x`, [`BREAK_W`] wide, standing
/// for the time from `from` (the last end before it) to `to` (the next start).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Break {
    pub x: f32,
    pub from: i64,
    pub to: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Axis {
    /// Pixels per tick (second).
    pub scale: f64,
    pub stretches: Vec<Stretch>,
    pub breaks: Vec<Break>,
    /// The right end of the last stretch (where the last dated node ends).
    pub end: f32,
}

impl Axis {
    /// The axis for spans (ticks `[start, end)`, sorted by start) at a
    /// scale, starting at content x `x0`, where each span's node is at least
    /// `node_w` wide.
    pub fn new(spans: &[(i64, i64)], scale: f64, x0: f32, node_w: f32) -> Self {
        Self::breaking_over(spans, scale, x0, node_w, BREAK_OVER)
    }

    /// [`Axis::new`], breaking empty stretches wider than `break_over`.
    fn breaking_over(spans: &[(i64, i64)], scale: f64, x0: f32, node_w: f32, break_over: f32) -> Self {
        let scale = if scale.is_finite() && scale > 0. { scale } else { MIN_SCALE };
        let node_ticks = f64::from(node_w) / scale;
        // Where a span's node reaches, in ticks.
        let reach = |&(start, end): &(i64, i64)| f64::lossy_from(start) + node_ticks.max(f64::lossy_from(end - start));
        let mut axis = Axis { scale, stretches: Vec::new(), breaks: Vec::new(), end: x0 };
        let Some((first, rest)) = spans.split_first() else { return axis };
        let mut stretch = Stretch { start: first.0, end: reach(first), x: x0 };
        let mut last_end = first.1;
        for span in rest {
            let gap = (f64::lossy_from(span.0) - stretch.end) * scale;
            if gap > f64::from(break_over) {
                let end_x = axis.end_x(&stretch);
                axis.stretches.push(stretch);
                axis.breaks.push(Break { x: end_x, from: last_end, to: span.0 });
                stretch = Stretch { start: span.0, end: reach(span), x: end_x + BREAK_W };
                last_end = span.1;
            } else {
                stretch.end = stretch.end.max(reach(span));
                last_end = last_end.max(span.1);
            }
        }
        axis.end = axis.end_x(&stretch);
        axis.stretches.push(stretch);
        axis
    }

    /// Where a stretch ends, in content x.
    pub fn end_x(&self, stretch: &Stretch) -> f32 {
        stretch.x + f32::lossy_from((stretch.end - f64::lossy_from(stretch.start)) * self.scale)
    }

    /// The content x of a tick: in the stretch it falls in, or beside the
    /// nearest one before it (or the first).
    pub fn x_of(&self, tick: f64) -> f32 {
        let i = self.stretches.partition_point(|s| f64::lossy_from(s.start) <= tick).saturating_sub(1);
        let Some(s) = self.stretches.get(i) else { return self.end };
        s.x + f32::lossy_from((tick - f64::lossy_from(s.start)) * self.scale)
    }

    /// The tick at a content x, within the stretch at or before it (a
    /// break gives the end of the stretch before it).
    pub fn tick_at(&self, x: f32) -> f64 {
        let i = self.stretches.partition_point(|s| s.x <= x).saturating_sub(1);
        let Some(s) = self.stretches.get(i) else { return 0. };
        let tick = f64::lossy_from(s.start) + f64::from(x - s.x) / self.scale;
        tick.clamp(f64::lossy_from(s.start), s.end)
    }

    /// The width a span's node gets: at least `node_w`, as wide as the
    /// span if that is wider.
    pub fn node_width(&self, (start, end): (i64, i64), node_w: f32) -> f32 {
        node_w.max(f32::lossy_from(f64::lossy_from(end - start) * self.scale).min(MAX_WIDTH))
    }
}

/// A scale within the zoom's limits for these spans: between
/// [`MIN_SCALE`] and [`MAX_SCALE`], and zoomed out until the graph is no
/// wider than [`MAX_WIDTH`].
pub fn clamp(spans: &[(i64, i64)], scale: f64, x0: f32, node_w: f32) -> f64 {
    let mut scale = if scale.is_finite() { scale.clamp(MIN_SCALE, MAX_SCALE) } else { MIN_SCALE };
    while scale > MIN_SCALE && Axis::new(spans, scale, x0, node_w).end > MAX_WIDTH {
        scale = (scale / ZOOM_STEP).max(MIN_SCALE);
    }
    scale
}

/// The largest scale, a whole number of zoom steps out from
/// [`MAX_SCALE`], at which the spans fit in `width` (the axis starting at
/// `x0`, with as much room after it) drawn without breaks, so all of story
/// time is in sight; [`MIN_SCALE`] if none does.
pub fn fit(spans: &[(i64, i64)], width: f32, x0: f32, node_w: f32) -> f64 {
    let mut scale = MAX_SCALE;
    while scale > MIN_SCALE {
        if Axis::breaking_over(spans, scale, x0, node_w, f32::INFINITY).end + x0 <= width {
            return scale;
        }
        scale /= ZOOM_STEP;
    }
    MIN_SCALE
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;
    const YEAR: i64 = 365 * DAY;

    #[test]
    fn time_is_linear_within_a_stretch() {
        let spans = [(0, 0), (DAY, DAY), (3 * DAY, 4 * DAY)];
        let scale = 200. / 86_400.;
        let axis = Axis::new(&spans, scale, 28., 184.);
        assert!(axis.breaks.is_empty());
        assert_eq!(axis.x_of(0.), 28.);
        assert!((axis.x_of(86_400.) - 228.).abs() < 0.01);
        assert!((axis.x_of(3. * 86_400.) - 628.).abs() < 0.01);
        // The last node is a day long, so wider than a node: 200 px.
        assert!((axis.end - 828.).abs() < 0.01, "{}", axis.end);
        assert!((axis.tick_at(228.) - 86_400.).abs() < 1.);
    }

    #[test]
    fn a_long_empty_stretch_becomes_a_break() {
        // A prologue 25 years before a story with an event a day for a week.
        let mut spans = vec![(0, 0)];
        spans.extend((0..=7).map(|d| (25 * YEAR + d * DAY, 25 * YEAR + d * DAY)));
        let scale = 200. / 86_400.;
        let axis = Axis::new(&spans, scale, 28., 184.);
        assert_eq!(axis.stretches.len(), 2);
        assert_eq!(axis.breaks, vec![Break { x: 28. + 184., from: 0, to: 25 * YEAR }]);
        let story = axis.x_of(f64::lossy_from(25 * YEAR));
        assert_eq!(story, 28. + 184. + BREAK_W);
        assert!((axis.x_of(f64::lossy_from(25 * YEAR + 7 * DAY)) - story - 1400.).abs() < 0.1);
        // In the break, the tick is the end of the stretch before it.
        assert!(axis.tick_at(28. + 184. + 10.) < f64::lossy_from(YEAR));

        // Zoomed out far enough, the gap fits and there is no break.
        let axis = Axis::new(&spans, 500. / f64::lossy_from(25 * YEAR), 28., 184.);
        assert!(axis.stretches.len() == 1);
        assert!(axis.breaks.is_empty());
    }

    #[test]
    fn a_fuzzy_span_reaches_as_far_as_it_lasts() {
        // A year-long event, then one a month into it: no break, it runs
        // through.
        let spans = [(0, YEAR), (YEAR / 2, YEAR / 2)];
        let axis = Axis::new(&spans, 0.001, 0., 184.);
        assert!(axis.breaks.is_empty());
        assert_eq!(axis.node_width(spans[0], 184.), f32::lossy_from(f64::lossy_from(YEAR) * 0.001));
        assert_eq!(axis.node_width((0, 0), 184.), 184.);
    }

    #[test]
    fn fit_and_clamp_keep_the_zoom_in_bounds() {
        // Fitted as if there were no breaks: all of story time in sight.
        let spans = [(0, 0), (10 * DAY, 10 * DAY)];
        let scale = fit(&spans, 1000., 28., 184.);
        let linear = |scale: f64| Axis::breaking_over(&spans, scale, 28., 184., f32::INFINITY);
        assert!(linear(scale).end + 28. <= 1000.);
        assert!(linear(scale * ZOOM_STEP).end + 28. > 1000., "the largest that fits");
        assert!(Axis::new(&spans, scale, 28., 184.).breaks.is_empty());
        // One event: as far in as it goes.
        assert_eq!(fit(&[(0, 0)], 1000., 28., 184.), MAX_SCALE);
        assert_eq!(clamp(&spans, 1., 28., 184.), MAX_SCALE);
        assert_eq!(clamp(&spans, 0., 28., 184.), MIN_SCALE);
        // Too wide at the most zoomed in (two years drawn to scale, as a
        // bar): zoomed out until it fits.
        let long = [(0, 2 * YEAR)];
        let scale = clamp(&long, MAX_SCALE, 28., 184.);
        assert!(scale < MAX_SCALE && Axis::new(&long, scale, 28., 184.).end <= MAX_WIDTH);
    }
}
