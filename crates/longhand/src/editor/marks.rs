//! Marks: ranges of the text that the editor flags beside the text, with a
//! gutter icon on the line where each starts and a tick on the overview
//! ruler (`docs/design/editor/README.md#gutter-overview-ruler-and-spacing`).
//!
//! Marks come in layers, each set whole by its owner (annotations,
//! findings, diagnostics) whenever it changes; the owner keeps them in step with
//! edits. Clicking a gutter icon or a ruler tick puts the cursor at the
//! mark's start.
//!
//! - **Gutter.** A narrow column left of the text, outside the measure, so
//!   prose doesn't move when marks come and go. It is our own element
//!   ([`MarkGutter`]), not the editor's gutter: the editor's gutter icons
//!   are per buffer line, and a buffer line here is a whole paragraph. The
//!   gutter places an icon beside the *visual* row where a mark starts, from
//!   the editor's `range_to_bounds` in the same frame (it prepaints after
//!   the editor). Marks starting on one row collapse into one icon of the
//!   most important kind, with a count.
//! - **Overview ruler.** The editor's own (an overview-ruler decoration
//!   collection, drawn on the scrollbar track): annotations and
//!   findings in the left lane, diagnostics in the right. Clicks on a tick are caught before the
//!   scrollbar sees them, through the vendored `overview_ruler_mark_at`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{EditorState, OverviewRulerDecoration, OverviewRulerDecorationCollection, OverviewRulerLane};
use gpui_kit::component::theme::Theme;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use longhand_core::finding::FindingKind;

use super::SceneEditor;
use crate::story::colors::finding_icon;

/// Width of the gutter column, from its left edge to the text.
pub(super) const GUTTER_WIDTH: f32 = 22.;
const ICON_BOX: f32 = 18.;
const ICON_SIZE: f32 = 14.;
/// How far above and below a ruler tick a click still counts.
const RULER_SLOP: f32 = 3.;

/// Who set a group of marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkLayer {
    Annotations,
    Findings,
    Diagnostics,
}

/// What a mark flags; the gutter shows each kind with its own icon and
/// color, never color alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKind {
    Comment,
    Suggestion,
    /// A passage of an open finding, by its kind, in the findings' color
    /// (`docs/design/ui/views/findings.md`).
    Finding(FindingKind, Hsla),
    /// A comment or suggestion that's resolved, applied or rejected.
    Closed,
    Spelling,
    Grammar,
    /// A revision mark, in its pass's color (`docs/design/revision-tools.md`).
    Revision(Hsla),
}

impl MarkKind {
    /// Which kind a row's one icon shows when several marks start there:
    /// the highest. Open annotations first (someone wrote them for the
    /// writer), then findings, then the checker's issues, then closed
    /// annotations. Revision marks, which a pass leaves many of, come after
    /// the checker's issues.
    pub fn importance(self) -> u8 {
        match self {
            Self::Comment => 7,
            Self::Suggestion => 6,
            Self::Finding(..) => 5,
            Self::Grammar => 4,
            Self::Spelling => 3,
            Self::Revision(_) => 2,
            Self::Closed => 1,
        }
    }

    /// Where a kind is counted in a row ([`Self::ALL`]'s order).
    fn slot(self) -> usize {
        match self {
            Self::Comment => 0,
            Self::Suggestion => 1,
            Self::Grammar => 2,
            Self::Spelling => 3,
            Self::Revision(_) => 4,
            Self::Closed => 5,
            Self::Finding(..) => 6,
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Comment => IconName::MessageSquareText,
            Self::Suggestion => IconName::PencilLine,
            Self::Finding(kind, _) => finding_icon(kind),
            Self::Closed => IconName::CircleCheck,
            Self::Spelling => IconName::SpellCheck2,
            Self::Grammar => IconName::WholeWord,
            Self::Revision(_) => IconName::Highlighter,
        }
    }

    fn color(self, theme: &Theme) -> Hsla {
        match self {
            Self::Comment => theme.blue,
            Self::Suggestion => theme.success,
            Self::Finding(_, color) => color,
            Self::Closed => theme.muted_foreground,
            Self::Spelling => theme.danger,
            Self::Grammar => theme.warning,
            Self::Revision(color) => color,
        }
    }

    fn noun(self, count: usize) -> &'static str {
        match (self, count == 1) {
            (Self::Comment, true) => "comment",
            (Self::Comment, false) => "comments",
            (Self::Suggestion, true) => "suggestion",
            (Self::Suggestion, false) => "suggestions",
            (Self::Finding(..), true) => "finding",
            (Self::Finding(..), false) => "findings",
            (Self::Closed, true) => "closed annotation",
            (Self::Closed, false) => "closed annotations",
            (Self::Spelling, true) => "spelling mistake",
            (Self::Spelling, false) => "spelling mistakes",
            (Self::Grammar, true) => "grammar issue",
            (Self::Grammar, false) => "grammar issues",
            (Self::Revision(_), true) => "revision mark",
            (Self::Revision(_), false) => "revision marks",
        }
    }

    /// Every kind, in [`Self::slot`]'s order; a revision mark's color and a
    /// finding's kind and color are placeholders (a row keeps its first
    /// one's).
    const ALL: [Self; 7] = [
        Self::Comment,
        Self::Suggestion,
        Self::Grammar,
        Self::Spelling,
        Self::Revision(Hsla { h: 0., s: 0., l: 0., a: 0. }),
        Self::Closed,
        Self::Finding(FindingKind::Other, Hsla { h: 0., s: 0., l: 0., a: 0. }),
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// Byte range in the Markdown source.
    pub range: Range<usize>,
    pub kind: MarkKind,
}

#[derive(Default)]
pub(super) struct Marks {
    pub(super) layers: BTreeMap<MarkLayer, Vec<Mark>>,
    /// The editor's overview-ruler collection for the marks.
    pub(super) ruler: Option<OverviewRulerDecorationCollection>,
    /// The gutter icons as last painted: where, and the offset a click goes
    /// to. For tests and for anything that wants to point at them.
    pub(super) painted: Painted,
}

impl Marks {
    /// Every mark, sorted by start.
    pub(super) fn all(&self) -> Vec<&Mark> {
        let mut all: Vec<&Mark> = self.layers.values().flatten().collect();
        all.sort_by_key(|m| (m.range.start, m.range.end));
        all
    }

    fn ruler_decorations(&self, theme: &Theme) -> Vec<OverviewRulerDecoration> {
        let mut ticks = Vec::new();
        for (layer, marks) in &self.layers {
            let lane = match layer {
                MarkLayer::Annotations | MarkLayer::Findings => OverviewRulerLane::Left,
                MarkLayer::Diagnostics => OverviewRulerLane::Right,
            };
            ticks.extend(marks.iter().map(|m| {
                OverviewRulerDecoration::new(m.range.start..m.range.start)
                    .with_lane(lane)
                    .with_color(m.kind.color(theme))
            }));
        }
        ticks
    }
}

impl SceneEditor {
    /// Replace one layer of marks.
    pub fn set_marks(&mut self, layer: MarkLayer, marks: Vec<Mark>, cx: &mut Context<Self>) {
        if self.marks.layers.get(&layer) == Some(&marks) {
            return;
        }
        self.marks.layers.insert(layer, marks);
        self.sync_ruler(cx);
        cx.notify();
    }

    #[cfg(test)]
    pub fn marks(&self) -> Vec<Mark> {
        self.marks.all().into_iter().cloned().collect()
    }

    /// The gutter icons as last painted, in window coordinates, each with
    /// the offset a click on it moves the cursor to.
    #[cfg(test)]
    pub fn painted_marks(&self) -> Vec<(Bounds<Pixels>, usize)> {
        self.marks.painted.borrow().clone()
    }

    /// Put the cursor at a mark's start and give the editor focus: what a
    /// click on a gutter icon or a ruler tick does.
    pub fn go_to_mark(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.set_cursor(offset, window, cx);
        self.focus(window, cx);
    }

    pub(super) fn sync_ruler(&mut self, cx: &mut Context<Self>) {
        if self.marks.ruler.is_none() {
            let ruler = self.state.update(cx, |state, cx| state.create_overview_ruler_decorations_collection(Vec::new(), cx));
            self.marks.ruler = Some(ruler);
        }
        let ticks = self.marks.ruler_decorations(cx.theme());
        if let Some(ruler) = self.marks.ruler.clone() {
            ruler.set(ticks, cx);
        }
    }

    /// A click on the overview ruler, caught before the scrollbar: on a
    /// tick, go to its mark instead of scrolling.
    pub(super) fn on_ruler_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left || self.marks.layers.values().all(Vec::is_empty) {
            return;
        }
        let Some(offset) = self.state.read(cx).overview_ruler_mark_at(event.position, px(RULER_SLOP)) else {
            return;
        };
        cx.stop_propagation();
        window.prevent_default();
        self.go_to_mark(offset, window, cx);
    }

    /// The gutter: an element that fills its parent, to the left of the text.
    pub(super) fn render_gutter(&self, cx: &mut Context<Self>) -> MarkGutter {
        MarkGutter {
            editor: cx.weak_entity(),
            state: self.state.clone(),
            marks: self.marks.all().into_iter().cloned().collect(),
            painted: self.marks.painted.clone(),
        }
    }
}

/// The marks that start on one visual row.
struct Row {
    bounds: Bounds<Pixels>,
    /// Where a click goes: the first mark's start.
    offset: usize,
    counts: [usize; MarkKind::ALL.len()],
    /// The color of the row's first revision mark.
    revision: Option<Hsla>,
    /// The row's first finding.
    finding: Option<MarkKind>,
}

impl Row {
    fn kind(&self) -> MarkKind {
        let kind = (MarkKind::ALL.into_iter().zip(self.counts))
            .filter(|(_, n)| *n > 0)
            .max_by_key(|(k, _)| k.importance())
            .map_or(MarkKind::Closed, |(k, _)| k);
        match (kind, self.revision, self.finding) {
            (MarkKind::Revision(_), Some(color), _) => MarkKind::Revision(color),
            (MarkKind::Finding(..), _, Some(finding)) => finding,
            _ => kind,
        }
    }

    fn add(&mut self, kind: MarkKind) {
        if let Some(count) = self.counts.get_mut(kind.slot()) {
            *count += 1;
        }
        if let MarkKind::Revision(color) = kind {
            self.revision.get_or_insert(color);
        }
        if let MarkKind::Finding(..) = kind {
            self.finding.get_or_insert(kind);
        }
    }

    fn total(&self) -> usize {
        self.counts.iter().sum()
    }

    fn tooltip(&self) -> String {
        let parts: Vec<String> = (MarkKind::ALL.into_iter().zip(self.counts))
            .filter(|(_, n)| *n > 0)
            .map(|(kind, n)| format!("{n} {}", kind.noun(n)))
            .collect();
        format!("{}. Click to go there.", capitalize(&parts.join(", ")))
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// The gutter column. It lays its icons out in prepaint, after the editor's
/// own prepaint in the same frame, so the icons never lag the text.
/// Gutter icons as painted: where each is, and the offset a click goes to.
pub(super) type Painted = Rc<RefCell<Vec<(Bounds<Pixels>, usize)>>>;

pub(super) struct MarkGutter {
    editor: WeakEntity<SceneEditor>,
    state: Entity<EditorState>,
    /// Sorted by start.
    marks: Vec<Mark>,
    painted: Painted,
}

impl Element for MarkGutter {
    type RequestLayoutState = ();
    type PrepaintState = Vec<AnyElement>;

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
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let rows = self.rows(bounds, cx);
        let mut painted = Vec::with_capacity(rows.len());
        let mut elements = Vec::with_capacity(rows.len());
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for row in rows {
                let mut element = self.icon(&row, cx);
                let size = element.layout_as_root(AvailableSpace::min_size(), window, cx);
                // Room on the right for the count badge.
                let origin = point(
                    bounds.right() - size.width - px(4.),
                    row.bounds.top() + (row.bounds.size.height - size.height) / 2.,
                );
                element.prepaint_at(origin, window, cx);
                painted.push((Bounds::new(origin, size), row.offset));
                elements.push(element);
            }
        });
        *self.painted.borrow_mut() = painted;
        elements
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        elements: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for element in elements {
                element.paint(window, cx);
            }
        });
    }
}

impl MarkGutter {
    /// The visible rows with marks, top to bottom.
    fn rows(&self, bounds: Bounds<Pixels>, cx: &App) -> Vec<Row> {
        let state = self.state.read(cx);
        let mut rows: Vec<Row> = Vec::new();
        for mark in &self.marks {
            let start = mark.range.start;
            let Some(at) = state.range_to_bounds(&(start..start)) else {
                continue;
            };
            if at.bottom() <= bounds.top() || at.top() >= bounds.bottom() {
                continue;
            }
            match rows.iter_mut().find(|r| (r.bounds.top() - at.top()).abs() < px(1.)) {
                Some(row) => row.add(mark.kind),
                None => {
                    let mut row = Row { bounds: at, offset: start, counts: [0; MarkKind::ALL.len()], revision: None, finding: None };
                    row.add(mark.kind);
                    rows.push(row);
                }
            }
        }
        rows
    }

    fn icon(&self, row: &Row, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let kind = row.kind();
        let total = row.total();
        let offset = row.offset;
        let editor = self.editor.clone();
        let tooltip: SharedString = row.tooltip().into();
        div()
            .id(("mark", offset))
            .debug_selector(move || format!("mark-{offset}"))
            .relative()
            .size(px(ICON_BOX))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(3.))
            .cursor_pointer()
            .hover(|s| s.bg(theme.accent))
            .child(Icon::new(kind.icon()).size(px(ICON_SIZE)).text_color(kind.color(theme)))
            .when(total > 1, |this| {
                this.child(
                    div()
                        .absolute()
                        .right(px(-4.))
                        .bottom(px(-3.))
                        .min_w(px(11.))
                        .h(px(11.))
                        .px(px(2.))
                        .rounded(px(5.5))
                        .bg(kind.color(theme))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(8.))
                        .line_height(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.background)
                        .child(if total > 9 { "9+".to_string() } else { total.to_string() }),
                )
            })
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(move |_, window, cx| {
                editor.update(cx, |editor, cx| editor.go_to_mark(offset, window, cx)).ok();
            })
            .into_any_element()
    }
}
