//! One horizontal scroll position for the header and every visible row.
//! Scene names, chapter headings and the vertical scrollbar stay in place.

use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Column, OutlineView};

const GUTTERS: f32 = 16.;

impl OutlineView {
    fn base_width(&self, column: Column) -> Pixels {
        let configured = self.widths.get(column.key(&self.manuscript)).copied();
        let width = px(f32::from(configured.unwrap_or_else(|| column.initial_width())));
        if column == Column::Status {
            // Leave room for the selected label and the select's caret.
            width.max(px(120.))
        } else if column == Column::Title {
            // A wide saved title must still leave room in a split.
            let reserve = if self.columns().nth(1).is_some() { px(184.) } else { px(GUTTERS) };
            width.min((self.viewport - reserve).max(px(104.)))
        } else {
            width
        }
    }

    fn share(&self, column: Column) -> f32 {
        if self.widths.contains_key(column.key(&self.manuscript)) {
            return 0.;
        }
        match column {
            Column::Title => 3.,
            Column::Synopsis => 5.,
            Column::Status
            | Column::Goal
            | Column::Pov
            | Column::Threads
            | Column::Words
            | Column::Time
            | Column::Location
            | Column::Author => 0.,
        }
    }

    pub(super) fn content_width(&self) -> Pixels {
        self.columns().fold(px(GUTTERS), |sum, c| sum + self.base_width(c))
    }

    /// Share spare space between the two prose columns unless already sized.
    pub(super) fn width(&self, column: Column) -> Pixels {
        let base = self.base_width(column);
        let share = self.share(column);
        if share == 0. {
            return base;
        }
        let extra = (self.viewport - self.content_width()).max(px(0.));
        let shares: f32 = self.columns().map(|c| self.share(c)).sum();
        base + extra * (share / shares)
    }

    /// Current horizontal scroll offset, clamped to `[-max, 0]` so `render()`
    /// and `list` prepaint always agree even before the tracked scroll element
    /// clamps a fresh wheel event.
    pub(super) fn horizontal_offset(&self) -> Pixels {
        let max = (self.content_width() - self.viewport).max(px(0.));
        self.horizontal.offset().x.clamp(-max, px(0.))
    }

    pub(super) fn reveal_column(&self) {
        if self.viewport <= px(0.) {
            return;
        }
        let max = (self.content_width() - self.viewport).max(px(0.));
        let mut offset = (-self.horizontal_offset()).min(max);
        if self.column == Column::Title {
            offset = px(0.);
        } else {
            let space = self.viewport - px(GUTTERS) - self.width(Column::Title);
            let left =
                self.columns().skip(1).take_while(|c| *c != self.column).fold(px(0.), |sum, c| sum + self.width(c));
            let right = left + self.width(self.column).min(space);
            offset = offset.max(right - space).min(left).min(max);
        }
        self.horizontal.set_offset(point(-offset, px(0.)));
    }

    pub(super) fn measure(&self, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let last = self.viewport;
        canvas(
            move |bounds, _, cx| {
                let width = bounds.size.width;
                if width != last {
                    cx.defer(move |cx| {
                        view.update(cx, |this, cx| {
                            this.viewport = width;
                            this.reveal_column();
                            this.list.remeasure();
                            cx.notify();
                        })
                        .ok(); // Window closed between layout and the next frame.
                    });
                }
            },
            |_, (), _, _| (),
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    /// Clip the moving cells at the right edge of the pinned title.
    pub(super) fn cells<E: IntoElement>(&self, divider: Hsla, mut cell: impl FnMut(Column) -> E) -> Div {
        let offset_x = self.horizontal_offset();
        let title = cell(Column::Title);
        let scrolling = h_flex().flex_none().relative().left(offset_x).children(self.columns().skip(1).map(cell));
        h_flex()
            .w_full()
            .relative()
            .px(px(GUTTERS / 2.))
            .child(title)
            .child(h_flex().min_w_0().flex_1().overflow_hidden().child(scrolling))
            .when(offset_x < px(0.), |row| {
                let edge = px(GUTTERS / 2. - 1.) + self.width(Column::Title);
                row.child(div().absolute().top_0().bottom_0().left(edge).w(px(1.)).bg(divider))
            })
    }
}
