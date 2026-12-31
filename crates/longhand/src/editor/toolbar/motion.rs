//! Keep the document edge continuous when the editorial controls wrap.

use std::{cell::Cell, rc::Rc};

use crate::{disclosure::Disclosure, ui_state::Toolbars};
use gpui_kit::*;

#[derive(Default)]
pub(crate) struct ToolbarMotion {
    format: Disclosure,
    stack_height: Rc<Cell<Pixels>>,
    editorial_height: Rc<Cell<Pixels>>,
    start_height: Pixels,
    settings: Toolbars,
}

impl ToolbarMotion {
    pub(crate) fn toggle(&mut self, editing: bool, window: &mut Window, cx: &mut App) {
        self.start_height = self.stack_height.get();
        self.format.toolbar_toggle(editing, window, cx);
    }

    pub(super) fn sample(&mut self, window: &mut Window, cx: &mut App) {
        self.format.sample(window, cx);
    }

    pub(super) fn appearance(&self) -> f32 {
        self.format.appearance()
    }

    pub(crate) fn inline_opacity(&self) -> f32 {
        // Notes keeps its compact controls in both modes.
        let t = self.appearance();
        1. - 1.6 * t * (1. - t)
    }

    pub(super) fn formatting(&self, content: Option<AnyElement>) -> Option<AnyElement> {
        let row = self.format.body(content, "format-reveal".into(), false);
        if !self.animating_stack() {
            return row;
        }
        // Keep live controls fully visible when the editorial row wraps.
        // Only the space above it is available for the formatting tools.
        Some(div().flex_1().min_h_0().overflow_hidden().children(row).into_any_element())
    }

    fn animating_stack(&self) -> bool {
        self.format.running() && self.start_height > Pixels::ZERO && !self.settings.hide_editorial
    }

    pub(super) fn editorial(&self, row: Div) -> Div {
        row.relative().child(measure(self.editorial_height.clone()))
    }

    pub(super) fn prepare(&mut self, settings: Toolbars) {
        if self.settings != settings {
            self.settings = settings;
            self.format = Disclosure::default();
        }
    }

    pub(super) fn stack(&self, bars: Div, suggesting: bool) -> Div {
        let settings = self.settings;
        let bars = bars
            .debug_selector(|| "toolbar-stack".into())
            .child(measure(self.stack_height.clone()));
        if !self.animating_stack() {
            return bars;
        }
        // The format row already reveals its own height. Account for the
        // editorial row's change in height too, including a new line of tools.
        let format = if suggesting || settings.hide_formatting {
            Pixels::ZERO
        } else {
            self.format.captured_height()
        };
        let target = self.editorial_height.get() + format;
        let height = self.start_height + (target - self.start_height) * self.appearance();
        bars.h(height).overflow_hidden()
    }
}

fn measure(height: Rc<Cell<Pixels>>) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if height.replace(bounds.size.height) != bounds.size.height {
                window.request_animation_frame();
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}
