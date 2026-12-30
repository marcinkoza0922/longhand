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
//! - **Overview ruler.** The scrollbar renderer places ticks on the track
//!   using the same display rows. Each target keeps all its marks for the
//!   preview and shares its hover highlight with the gutter.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{EditorState, RangeDecorationCollection};
use gpui_kit::component::theme::Theme;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use longhand_core::issue::IssueKind;

use super::SceneEditor;
use crate::story::colors::finding_icon;

mod preview;
mod ruler;
use preview::{Hover, hover_listener};
pub(super) use ruler::scrollbar;

/// Width of the gutter column, from its left edge to the text.
pub(super) const GUTTER_WIDTH: f32 = 22.;
const ICON_BOX: f32 = 18.;
const ICON_SIZE: f32 = 14.;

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
    Reminder,
    Todo,
    Provisional,
    Comment,
    Suggestion,
    /// A passage of an open finding, by its kind, in the findings' color
    /// (`docs/design/ui/views/findings.md`).
    Finding(IssueKind, Hsla),
    /// A comment or suggestion that's resolved, applied or rejected.
    Closed,
    Spelling,
    Grammar,
    /// A previous edit, in its pass's color (`docs/design/revision-tools.md`).
    Revision(Hsla),
}

impl MarkKind {
    /// Which kind a row's one icon shows when several marks start there:
    /// the highest. TODO and provisional passages lead (unfinished draft
    /// text), then open annotations, then findings, then the checker's
    /// issues, then closed annotations. Revision marks come after the
    /// checker's issues.
    pub fn importance(self) -> u8 {
        match self {
            Self::Reminder => 10,
            Self::Todo => 9,
            Self::Provisional => 8,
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
            Self::Todo => 0,
            Self::Provisional => 1,
            Self::Comment => 2,
            Self::Suggestion => 3,
            Self::Grammar => 4,
            Self::Spelling => 5,
            Self::Revision(_) => 6,
            Self::Closed => 7,
            Self::Finding(..) => 8,
            Self::Reminder => 9,
        }
    }

    pub(super) fn icon(self) -> IconName {
        match self {
            Self::Reminder => IconName::Bell,
            Self::Todo => IconName::TriangleAlert,
            Self::Provisional => IconName::CircleDashed,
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
            Self::Reminder => theme.magenta,
            Self::Todo => theme.warning,
            Self::Provisional => theme.cyan,
            Self::Comment => theme.yellow,
            Self::Suggestion => theme.success,
            Self::Finding(_, color) => color,
            Self::Closed => theme.muted_foreground,
            Self::Spelling => theme.danger,
            Self::Grammar => theme.blue,
            Self::Revision(color) => color,
        }
    }

    fn noun(self, count: usize) -> &'static str {
        match (self, count == 1) {
            (Self::Reminder, true) => "reminder",
            (Self::Reminder, false) => "reminders",
            (Self::Todo, true) => "TODO",
            (Self::Todo, false) => "TODOs",
            (Self::Provisional, true) => "provisional passage",
            (Self::Provisional, false) => "provisional passages",
            (Self::Comment, true) => "comment",
            (Self::Comment, false) => "comments",
            (Self::Suggestion, true) => "suggestion",
            (Self::Suggestion, false) => "suggestions",
            (Self::Finding(..), true) => "issue",
            (Self::Finding(..), false) => "issues",
            (Self::Closed, true) => "closed annotation",
            (Self::Closed, false) => "closed annotations",
            (Self::Spelling, true) => "spelling mistake",
            (Self::Spelling, false) => "spelling mistakes",
            (Self::Grammar, true) => "grammar issue",
            (Self::Grammar, false) => "grammar issues",
            (Self::Revision(_), true) => "previous edit",
            (Self::Revision(_), false) => "previous edits",
        }
    }

    /// Every kind, in [`Self::slot`]'s order; a previous edit's color and a
    /// finding's kind and color are placeholders (a row keeps its first
    /// one's).
    const ALL: [Self; 10] = [
        Self::Todo,
        Self::Provisional,
        Self::Comment,
        Self::Suggestion,
        Self::Grammar,
        Self::Spelling,
        Self::Revision(Hsla {
            h: 0.,
            s: 0.,
            l: 0.,
            a: 0.,
        }),
        Self::Closed,
        Self::Finding(
            IssueKind::Other,
            Hsla {
                h: 0.,
                s: 0.,
                l: 0.,
                a: 0.,
            },
        ),
        Self::Reminder,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// Byte range in the Markdown source.
    pub range: Range<usize>,
    pub kind: MarkKind,
}

pub(super) struct Marks {
    layers: BTreeMap<MarkLayer, Vec<Mark>>,
    /// One immutable ordering for both margins. Each group is a slice of it.
    ordered: Rc<[Mark]>,
    hovered: Option<Hover>,
    highlight: RangeDecorationCollection,
    /// The gutter icons as last painted: where, and the offset a click goes
    /// to. For tests and for anything that wants to point at them.
    pub(super) painted: Painted,
}

impl Marks {
    pub(super) fn new(state: &Entity<EditorState>, cx: &mut App) -> Self {
        Self {
            layers: BTreeMap::new(),
            ordered: Rc::default(),
            hovered: None,
            highlight: state.update(cx, |s, cx| s.create_range_decorations_collection(Vec::new(), cx)),
            painted: Painted::default(),
        }
    }
}

impl SceneEditor {
    /// Replace one layer of marks.
    pub fn set_marks(&mut self, layer: MarkLayer, marks: Vec<Mark>, cx: &mut Context<Self>) {
        if self.marks.layers.get(&layer) == Some(&marks) {
            return;
        }
        self.clear_mark_hover(cx);
        self.marks.layers.insert(layer, marks);
        let mut all: Vec<Mark> = self.marks.layers.values().flatten().cloned().collect();
        all.sort_by_key(|m| (m.range.start, m.range.end));
        self.marks.ordered = all.into();
        cx.notify();
    }

    #[cfg(test)]
    pub fn marks(&self) -> Vec<Mark> {
        self.marks.ordered.to_vec()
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
        use super::ReviewMark;
        let mark=leading_mark(self.marks.ordered.iter().filter(|m|m.range.start==offset));
        let review=mark.and_then(|mark|match mark.kind{
            MarkKind::Spelling|MarkKind::Grammar=>self.diagnostics().iter().find(|d|d.range==mark.range).cloned().map(ReviewMark::Check),
            MarkKind::Finding(..)=>self.finding_passages().iter().find(|p|p.range.as_ref()==Some(&mark.range)).map(|p|ReviewMark::Issue(p.finding.clone())),
            MarkKind::Comment|MarkKind::Suggestion|MarkKind::Closed|MarkKind::Revision(_)|MarkKind::Todo|MarkKind::Provisional=>self.mark_annotation(mark).map(|a|ReviewMark::Annotation(a.id.clone())),
            MarkKind::Reminder=>None,
        });
        self.clear_mark_hover(cx);
        self.hide_card(cx);
        if self.selection(cx).is_empty() || review.is_none(){
            self.set_cursor(offset, window, cx);
        }
        if let Some(mark)=review{cx.emit(super::SceneEditorEvent::Review(mark));}
        self.focus(window, cx);
    }

    /// The gutter: an element that fills its parent, to the left of the text.
    pub(super) fn render_gutter(&self, cx: &mut Context<Self>) -> MarkGutter {
        MarkGutter {
            editor: cx.weak_entity(),
            state: self.state.clone(),
            marks: self.marks.ordered.clone(),
            hovered: self.marks.hovered.clone(),
            painted: self.marks.painted.clone(),
        }
    }
}

/// The marks that start on one visual row.
struct Row {
    bounds: Bounds<Pixels>,
    /// Where a click goes: the first mark's start.
    offset: usize,
    group: Range<usize>,
}

/// The gutter and each side of the ruler show the first mark of the most
/// important kind, including its own finding icon or previous edit color.
fn leading_mark<'a>(marks: impl DoubleEndedIterator<Item = &'a Mark>) -> Option<&'a Mark> {
    marks.rev().max_by_key(|mark| mark.kind.importance())
}

fn summary(marks: &[Mark]) -> String {
    let mut counts = [0; MarkKind::ALL.len()];
    for mark in marks {
        if let Some(count) = counts.get_mut(mark.kind.slot()) {
            *count += 1;
        }
    }
    MarkKind::ALL
        .into_iter()
        .zip(counts)
        .filter(|(_, n)| *n > 0)
        .map(|(kind, n)| format!("{n} {}", kind.noun(n)))
        .collect::<Vec<_>>()
        .join(" · ")
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The gutter column. It lays its icons out in prepaint, after the editor's
/// own prepaint in the same frame, so the icons never lag the text.
/// Gutter icons as painted: where each is, and the offset a click goes to.
pub(super) type Painted = Rc<RefCell<Vec<(Bounds<Pixels>, usize)>>>;

pub(super) struct MarkGutter {
    editor: WeakEntity<SceneEditor>,
    state: Entity<EditorState>,
    /// Sorted by start.
    marks: Rc<[Mark]>,
    hovered: Option<Hover>,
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
                let (mut element, jump) = self.icon(&row, cx);
                let size = element.layout_as_root(AvailableSpace::min_size(), window, cx);
                // Room on the right for the count badge.
                let origin = point(
                    bounds.right() - size.width - px(4.),
                    row.bounds.top() + (row.bounds.size.height - size.height) / 2.,
                );
                element.prepaint_at(origin, window, cx);
                painted.push((Bounds::new(origin, size), jump));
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
        for (ix, mark) in self.marks.iter().enumerate() {
            let start = mark.range.start;
            let Some(at) = state.range_to_bounds(&(start..start)) else {
                continue;
            };
            if at.bottom() <= bounds.top() || at.top() >= bounds.bottom() {
                continue;
            }
            match rows.last_mut().filter(|r| (r.bounds.top() - at.top()).abs() < px(1.)) {
                Some(row) => row.group.end = ix + 1,
                None => rows.push(Row {
                    bounds: at,
                    offset: start,
                    group: ix..ix + 1,
                }),
            }
        }
        rows
    }

    fn icon(&self, row: &Row, cx: &App) -> (AnyElement, usize) {
        let theme = crate::theme::document::theme(cx);
        let marks = self.marks.get(row.group.clone()).expect("row was grouped from these marks");
        let kind = leading_mark(marks.iter())
            .expect("each gutter row has at least one mark")
            .kind;
        let total = marks.len();
        let offset = row.offset;
        let editor = self.editor.clone();
        let mut matching = marks.iter().enumerate().filter(|(_, mark)| mark.kind == kind);
        let single = matching.next().filter(|_| matching.next().is_none());
        let highlighted = single.map_or_else(|| row.group.clone(), |(index, _)| {
            let start = row.group.start + index;
            start..start + 1
        });
        let jump = single.map_or(offset, |(_, mark)| mark.range.start);
        let target = Hover::Gutter(highlighted);
        let preview_editor = editor.clone();
        let active = self.hovered.as_ref().is_some_and(|h| h.overlaps(&row.group));
        let icon = div()
            .id(("mark", offset))
            .debug_selector(move || format!("mark-{offset}"))
            .relative()
            .size(px(ICON_BOX))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(3.))
            .cursor_pointer()
            .when(active, |s| s.bg(kind.color(theme).opacity(0.22)))
            .on_hover(hover_listener(editor.clone(), target.clone()))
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
            .when(single.is_none() || kind == MarkKind::Closed, |this| {
                this.tooltip(move |window, cx| target.tooltip(&preview_editor, window, cx))
            })
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(move |_, window, cx| {
                editor.update(cx, |editor, cx| editor.go_to_mark(jump, window, cx)).ok();
            })
            .into_any_element();
        (icon, jump)
    }
}
