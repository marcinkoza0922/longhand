//! Empty revision marks (where text was deleted), drawn over the text as
//! thin bars: an element laid out after the editor's, from its text
//! positions in the same frame.

use gpui_kit::*;
use gpui_kit::component::ActiveTheme as _;

use super::super::SceneEditor;

/// An empty mark's bar.
const CARET_WIDTH: f32 = 2.;

impl SceneEditor {
    /// The empty marks' bars, drawn over the text.
    pub(in crate::editor) fn render_caret_marks(&self, cx: &App) -> CaretMarks {
        let points = if !self.visibility.revisions() {
            Vec::new()
        } else {
            (self.annotations.annotations.iter())
                .filter(|(a, _)| a.is_revision())
                .filter_map(|(_, r)| r.filter(|r| r.is_empty()).map(|r| (r.start, cx.theme().muted_foreground)))
                .collect()
        };
        CaretMarks { state: self.state.clone(), points }
    }
}

/// Empty marks, drawn over the text as thin bars where text was deleted,
/// with a short foot so they don't read as the cursor. Laid out in
/// prepaint, after the editor's, from its text positions in the same frame.
pub(in crate::editor) struct CaretMarks {
    state: Entity<component::input::EditorState>,
    /// Offsets, with their colors.
    pub(super) points: Vec<(usize, Hsla)>,
}

impl Element for CaretMarks {
    type RequestLayoutState = ();
    type PrepaintState = Vec<(Bounds<Pixels>, Hsla)>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let state = self.state.read(cx);
        (self.points.iter()).filter_map(|(at, color)| Some((state.range_to_bounds(&(*at..*at))?, *color))).collect()
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        carets: &mut Self::PrepaintState,
        window: &mut Window,
        _: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for (at, color) in carets.iter() {
                let height = at.size.height;
                let bar = Bounds::new(
                    point(at.left() - px(CARET_WIDTH / 2.), at.top() + height * 0.12),
                    size(px(CARET_WIDTH), height * 0.76),
                );
                let foot = Bounds::new(
                    point(at.left() - px(3.), bar.bottom() - px(CARET_WIDTH)),
                    size(px(6.), px(CARET_WIDTH)),
                );
                window.paint_quad(fill(bar, *color));
                window.paint_quad(fill(foot, *color));
            }
        });
    }
}
