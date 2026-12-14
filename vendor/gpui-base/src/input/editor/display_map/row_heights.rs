/// longhand: RowHeights, the heights of the display rows (rows of different
/// heights; see `LONGHAND.md`).
///
/// Every display row is one line height tall unless a [`LineHeight`] says
/// otherwise for the line it shows. The rows that are not are kept as sorted
/// runs, each with the top of its first row, so the top of a row and the row
/// at a height are binary searches over the runs, not sums over the rows:
/// O(log runs), with nothing stored for the rows in between.
///
/// Heights and tops are in line heights; the element multiplies them by the
/// line height it lays out with.
///
/// [`LineHeight`]: crate::input::LineHeight
use std::{ops::Range, rc::Rc};

/// Display rows that are all `height` line heights tall.
#[derive(Debug, Clone, PartialEq)]
struct HeightRun {
    rows: Range<usize>,
    height: f32,
    /// The top of the first row, in line heights.
    top: f64,
}

impl HeightRun {
    /// The top of the row after the run.
    fn end_top(&self) -> f64 {
        self.top + self.rows.len() as f64 * f64::from(self.height)
    }
}

/// The heights of the display rows. Cheap to clone: the element keeps a copy
/// with each layout, so it maps rows to y as they were laid out.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RowHeights {
    runs: Rc<[HeightRun]>,
}

impl RowHeights {
    /// Build from runs of display rows and their heights, in line heights:
    /// sorted, disjoint, and each height positive. Runs one line height tall
    /// are left out.
    pub(super) fn new(runs: impl IntoIterator<Item = (Range<usize>, f32)>) -> Self {
        let mut shortfall = 0.0;
        let runs = runs
            .into_iter()
            .filter(|(rows, height)| !rows.is_empty() && *height != 1.0)
            .map(|(rows, height)| {
                let run = HeightRun {
                    top: rows.start as f64 - shortfall,
                    rows,
                    height,
                };
                shortfall += run.rows.len() as f64 * (1.0 - f64::from(height));
                run
            })
            .collect();
        Self { runs }
    }

    /// Whether every row is one line height tall.
    pub(crate) fn is_uniform(&self) -> bool {
        self.runs.is_empty()
    }

    /// The run that holds `row` or ends last before it.
    fn run_at_or_before(&self, row: usize) -> Option<&HeightRun> {
        let ix = self.runs.partition_point(|run| run.rows.start <= row);
        ix.checked_sub(1).map(|ix| &self.runs[ix])
    }

    /// The top of a display row, in line heights. A row past the last is
    /// where it would start: `top(row_count)` is the height of all rows.
    pub(crate) fn top(&self, row: usize) -> f64 {
        match self.run_at_or_before(row) {
            None => row as f64,
            Some(run) if row < run.rows.end => {
                run.top + (row - run.rows.start) as f64 * f64::from(run.height)
            }
            Some(run) => run.end_top() + (row - run.rows.end) as f64,
        }
    }

    /// The height of a display row, in line heights.
    pub(crate) fn height(&self, row: usize) -> f32 {
        match self.run_at_or_before(row) {
            Some(run) if row < run.rows.end => run.height,
            _ => 1.0,
        }
    }

    /// The display row at `y`, in line heights from the top of the first row:
    /// the one whose top is at or above `y` and whose bottom is below it. Not
    /// clamped to the rows there are.
    pub(crate) fn row_at(&self, y: f64) -> usize {
        let y = y.max(0.0);
        let ix = self.runs.partition_point(|run| run.top <= y);
        let Some(run) = ix.checked_sub(1).map(|ix| &self.runs[ix]) else {
            return y.floor() as usize;
        };
        let end_top = run.end_top();
        if y < end_top {
            let within = ((y - run.top) / f64::from(run.height)).floor() as usize;
            (run.rows.start + within).min(run.rows.end - 1)
        } else {
            run.rows.end + (y - end_top).floor() as usize
        }
    }

    /// The first display row whose top is at or below `y`: the row after the
    /// one at `y`, unless `y` is a row's top.
    pub(crate) fn row_at_or_after(&self, y: f64) -> usize {
        let row = self.row_at(y);
        if self.top(row) < y { row + 1 } else { row }
    }
}
