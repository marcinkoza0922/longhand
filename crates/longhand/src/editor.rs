//! The formatted prose editor. HTML scenes use a reversible Markdown buffer
//! internally. Plain text notes keep literal punctuation.
//! See `docs/design/editor/README.md`.
//! Hidden markers are *inline tokens*: atomic ranges drawn by our own (empty)
//! element, which the cursor steps over in one keypress and backspace
//! deletes whole (tokens in the code editor are a vendored change,
//! `vendor/gpui-base/LONGHAND.md`). The code
//! editor adds what the textarea lacks: the overview ruler and spacers
//! (`marks`, `spacing`). See `docs/spikes/prose-editor/README.md`.

use std::ops::Range;

use gpui_kit::component::input::{EditorState, InputEditsEvent, InputEvent, TextDecorationCollection};
use gpui_base::input::{InputHistoryEvent, InputTypedEvent};
use gpui_kit::*;

use longhand_core::markdown::Concealed;

/// The editor's padding on each side of the text (`px_6`).
pub(crate) const TEXT_PADDING: f32 = 24.;
/// Where the mark gutter ends, from the left of the text column: just short
/// of the text, and clear of the sheet's edge.
const GUTTER_RIGHT: f32 = 28.;

pub mod annotations;
pub(crate) mod arrival;
mod autocorrect;
mod clipboard;
mod context_menu;
mod web;
pub(crate) mod cuts;
pub(crate) use clipboard::copied;
mod derived;
pub(crate) mod diagnostics;
pub(crate) mod draft;
pub mod findings;
mod focus;
mod formatting;
pub(crate) mod highlight;
mod image_popover;
mod images;
mod lacks;
mod links;
pub mod marks;
mod modal;
mod prose_keys;
mod render;
mod navigation;
mod search;
mod selection;
pub(crate) use selection::ProseSelection;
mod feedback_history;
mod spacing;
mod style;
pub(crate) mod suggesting;
pub mod to_codex;
#[cfg(test)]
mod tests;
pub(crate) mod typewriter;
mod title;
mod toolbar;
mod visibility;
mod wrap;

pub use visibility::MarkSettings;

pub const CONTEXT: &str = "SceneEditor";

use derived::longhand_core_position;
pub(crate) use style::{paragraph_spacing, prose_column_width, prose_font, prose_size, style_for};

actions!(
    scene_editor,
    [
        ToggleItalic,
        ToggleBold,
        InsertSceneBreak,
        InsertImage,
        ToggleQuote,
        /// Open the entity whose name is under the cursor.
        GoToEntity,
        /// Open the entry named at the cursor in the other pane.
        GoToEntityToSide,
    ]
);

/// Fixed by the document type. Only .txt notes use plain text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProseKind {
    PlainText,
    Formatted,
}

#[derive(Clone,Debug,PartialEq)]
pub enum ReviewMark {
    Annotation(String),
    Issue(longhand_core::Slug),
    Check(longhand_core::language::Diagnostic),
}

pub enum SceneEditorEvent {
    Review(ReviewMark),
    /// A change in the separate title field at the top of a scene.
    TitleChanged(String),
    /// The text changed.
    Changed,
    /// The selection moved; word counts for the selection may differ.
    SelectionChanged,
    /// The writer asked to open a linked entity (`GoToEntity`, or a click
    /// on a hover card), here or in the other pane.
    OpenEntity { id: longhand_core::Slug, to_side: bool },
    /// Annotations changed without the text changing (a comment was added,
    /// a suggestion rejected): they need saving.
    AnnotationsChanged,
    DiagnosticsChanged,
    /// The writer asked to add a name to the Codex.
    Create(crate::create::Create),
    /// The writer asked to make a name in the text another name of an entry.
    AddAlias(longhand_core::Slug, String),
    /// The writer acted on a finding's card.
    Finding(findings::FindingRequest),
    /// The writer asked to accept a word as spelled right in this project.
    AddToDictionary(String),
    /// The writer asked to add a word to a Language entry's lexicon.
    AddToLanguageLexicon(String),
    /// The writer asked to ignore a specific grammar or style issue in this project.
    IgnoreDiagnostic { rule: String, text: String },
    IgnoreHere { issue: longhand_core::language::Diagnostic, quote: String, revision: String },
    /// The editor received keyboard focus (used by inline parent views).
    Focused,
    /// An inline editor's wrapped content height changed.
    HeightChanged,
    /// In an inline editor, the writer pressed Up at the start or Down at the end.
    BoundaryUp,
    BoundaryDown,
}

impl SceneEditorEvent {
    /// The writer asked for something, so they are in this editor: not a
    /// change, which can also come from outside it.
    pub fn is_request(&self) -> bool {
        match self {
            Self::Changed | Self::SelectionChanged | Self::AnnotationsChanged | Self::DiagnosticsChanged | Self::Focused
            | Self::HeightChanged | Self::BoundaryUp | Self::BoundaryDown => false,
            Self::Review(_) | Self::TitleChanged(_) | Self::OpenEntity { .. } | Self::Create(_) | Self::AddAlias(..)
            | Self::Finding(_) | Self::AddToDictionary(_) | Self::AddToLanguageLexicon(_)
            | Self::IgnoreHere { .. }
            | Self::IgnoreDiagnostic { .. } => true,
        }
    }
}
/// What the editor needs to link entity names
/// (`docs/design/editor/entity-links.md`).
#[derive(Clone)]
pub struct Links {
    pub linker: std::rc::Rc<longhand_core::mentions::Linker>,
    pub cards: crate::codex::Cards,
    /// An entity not to link: the one whose sheet this editor shows.
    pub exclude: Option<longhand_core::Slug>,
}
pub struct SceneEditor {
    state: Entity<EditorState>,
    suggesting: Option<suggesting::Mode>,
    /// The one collection `restyle` fills: Markdown, links, annotations and
    /// diagnostics, composed.
    decorations: TextDecorationCollection,
    /// Color-coded box frames drawn around TODO and provisional passages.
    frames: component::input::RangeDecorationCollection,
    styles: longhand_core::draft::Styles,
    palette: Option<Entity<crate::color_picker::Palette>>,
    quick_color: Option<Entity<crate::color_picker::Picker>>,
    style_history: std::collections::BTreeMap<u64, draft::StyleEdit>,
    resolved_runs: std::cell::OnceCell<Vec<longhand_core::draft::edit::Run>>,
    pub(crate) toolbar_motion: toolbar::ToolbarMotion,
    toolbar_state: Option<draft::Current>,
    pending_style: draft::PendingStyle,
    font_picker: Option<toolbar::ToolbarFontPicker>,
    size_input: Option<toolbar::ToolbarFontSize>,
    draft_size: (Pixels, u32, SharedString),
    kind: ProseKind,
    /// The text as of the last change, and what was derived from it.
    text: SharedString,
    spans: Vec<longhand_core::markdown::Span>,
    concealed: Vec<Concealed>,
    /// True while [`Self::new_with`] is configuring initial state before the
    /// first unified sync pass.
    defer_sync: bool,
    words: usize,
    selection: Range<usize>,
    selection_words: usize,
    /// The ranges hidden as tokens, which motions skip.
    hidden: Vec<Range<usize>>,
    modal: modal::Modal,
    /// Entity links, when set (`set_links`).
    web: Option<Vec<web::Link>>,
    links: Option<links::LinkState>,
    hover: links::Hover,
    /// Gutter and overview-ruler marks, by layer.
    marks: marks::Marks,
    visibility: MarkSettings,
    /// The editor's spacers and line heights (`spacing`).
    spacing: std::rc::Rc<spacing::Spacing>,
    images: images::ImageLayer,
    title: Option<title::Title>,
    title_rows: usize,
    /// `[prose] paragraph_spacing` as last applied.
    paragraph_spacing: f32,
    annotations: annotations::AnnotationLayer,
    cuts: cuts::CutHistory,
    /// The findings' passages in the scene (`findings`).
    findings: findings::FindingLayer,
    /// Restores feedback locations and proofreading decisions on undo.
    feedback_history: feedback_history::FeedbackHistory,
    /// The text an edit the editor made itself ([`Self::apply`]) applies
    /// to: `text` already holds the result when its edit event arrives.
    edit_base: Option<SharedString>,
    formatting: bool,
    diagnostics: diagnostics::DiagnosticLayer,
    /// When embedded inside a document that draws its own sheet backdrop and
    /// top formatting toolbar (e.g. an entity sheet), skip drawing them here.
    embedded: bool,
    sheet_offset: Pixels,
    toolbar_width_hint: Option<Pixels>,
    /// When stacked inline inside a parent combined view:
    /// auto-sizes to its wrapped content height so the outer page scrolls.
    inline: bool,
    /// A bookmark card caps the inline editor at the remaining pane height.
    bounded_inline: bool,
    /// Whether Up/Down at the first/last line in inline mode emit boundary
    /// events instead of staying inside the editor (used by `ReadingView`).
    inline_boundaries: bool,
    /// When true, prose is displayed read-only (e.g. Codex View mode).
    read_only: bool,
    highlighter: highlight::Tool,
    /// Last measured height in inline mode, to notify the parent when it grows.
    inline_height: f32,
    /// Last `scroll_beyond_last_line` value applied to `state`.
    applied_beyond: Option<Option<usize>>,
    /// Focus mode (`focus`): the toolbar is hidden and text away from the
    /// cursor dimmed, by its own decoration collection.
    focus_mode: bool,
    arrival: TextDecorationCollection,
    review_hover: TextDecorationCollection,
    review_selection: TextDecorationCollection,
    arrival_active: bool,
    arrival_task: Option<Task<()>>,
    dim: TextDecorationCollection,
    /// The lit range and text length the dimming was last set for.
    lit: Option<(Range<usize>, usize)>,
    /// Typewriter scrolling (`typewriter`): whether the engine is set to
    /// center the cursor, and click/delay state.
    typewriter: typewriter::State,
    /// Typographic autocorrect's last correction and undo steps.
    autocorrect: autocorrect::Autocorrect,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SceneEditorEvent> for SceneEditor {}
impl SceneEditor {
    pub fn new(prose: &str, kind: ProseKind, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new_with(prose, kind, window, cx, |_, _, _| {})
    }

    /// Create an editor and apply initial configuration (`styles`, `links`,
    /// `annotations`, `findings`, `feedback_history`, `title`, `checker`) before
    /// running the initial derived-state, decoration, token and spacing pass
    /// once.
    pub fn new_with(
        prose: &str,
        kind: ProseKind,
        window: &mut Window,
        cx: &mut Context<Self>,
        configure: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>),
    ) -> Self {
        let prose_owned: SharedString = prose.to_owned().into();
        let editor = cx.weak_entity();
        let state = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .line_number(false)
                .folding(false)
                .indent_guides(false)
                .auto_close(false)
                .smart_indent(false)
                .active_line(false)
                .soft_wrap(true)
                .searchable(false)
                .default_value(prose_owned.clone());
            state.set_token_renderer(Some(images::render_token_with_images(editor.clone())));
            state.set_scrollbar_renderer(Some(marks::scrollbar(editor)));
            state
        });
        let spacing = std::rc::Rc::new(spacing::Spacing::default());
        state.update(cx, |state, cx| state.set_spacer_provider(Some(spacing.clone()), cx));
        // The first collection wins overlapping backgrounds, including comments.
        let (review_selection, review_hover) = state.update(cx, |state, cx| {
            (state.create_decorations_collection(Vec::new(), cx), state.create_decorations_collection(Vec::new(), cx))
        });
        let decorations = state.update(cx, |state, cx| state.create_decorations_collection(Vec::new(), cx));
        let frames = state.update(cx, |state, cx| state.create_range_decorations_collection(Vec::new(), cx));
        let marks = marks::Marks::new(&state, cx);
        // Brief jump arrival pulse sits above syntax/links, below focus dimming.
        let arrival = state.update(cx, |state, cx| state.create_decorations_collection(Vec::new(), cx));
        // After the styling, which wins where both set a property; dimming
        // only fades.
        let dim = state.update(cx, |state, cx| state.create_decorations_collection(Vec::new(), cx));
        let subscriptions = vec![
            cx.observe_global::<crate::theme::document::Page>(|this, cx| this.restyle(cx)),
            // Emitted before the `Change` that follows it.
            cx.subscribe(&state, |this, _, event: &InputEditsEvent, cx| this.text_edited(event, cx)),
            cx.subscribe_in(&state, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => { this.text_changed(cx); this.apply_pending_style(window, cx); }
                InputEvent::Focus => cx.emit(SceneEditorEvent::Focused),
                InputEvent::Blur | InputEvent::PressEnter { .. } => {}
            }),
            cx.subscribe_in(&state, window, |this, _, event: &gpui_base::input::InputPreEdit, window, cx| {
                this.suggest_input(event, window, cx);
            }),
            cx.observe(&state, |this, _, cx| this.state_notified(cx)),
            // After the change it replayed.
            cx.subscribe(&state, |this, _, event: &InputHistoryEvent, cx| {
                if let Some(edit) = this.style_history.get(&event.step) {
                    cx.emit(edit.replay(event.undo));
                }
                this.history_replayed(event, cx);
                this.cut_replayed(event, cx);
                this.feedback_history_replayed(event, cx);
                this.autocorrect_replayed(event, cx);
            }),
            // After the change the typing made.
            cx.subscribe_in(&state, window, |this, _, event: &InputTypedEvent, window, cx| {
                this.on_typed(event, window, cx)
            }),
        ];
        let mut this = Self {
            state,
            suggesting: None,
            decorations,
            frames,
            styles: Default::default(),
            palette: None,
            quick_color: None,
            style_history: Default::default(),
            resolved_runs: Default::default(),
            toolbar_motion: Default::default(),
            toolbar_state: None,
            pending_style: draft::PendingStyle::default(),
            font_picker: None,
            size_input: None,
            draft_size: Default::default(),
            kind,
            text: prose_owned,
            spans: Vec::new(),
            concealed: Vec::new(),
            defer_sync: true,
            words: 0,
            selection: 0..0,
            selection_words: 0,
            hidden: Vec::new(),
            modal: modal::Modal::new(Self::initial_mode(cx)),
            web: None,
            links: None,
            hover: links::Hover::default(),
            marks,
            visibility: MarkSettings::default(),
            spacing,
            images: images::ImageLayer::default(),
            title: None,
            title_rows: 0,
            paragraph_spacing: paragraph_spacing(cx),
            annotations: annotations::AnnotationLayer::default(),
            cuts: cuts::CutHistory::default(),
            findings: findings::FindingLayer::default(),
            feedback_history: Default::default(),
            edit_base: None,
            formatting: false,
            diagnostics: diagnostics::DiagnosticLayer::default(),
            embedded: false,
            sheet_offset: px(0.),
            toolbar_width_hint: None,
            inline: false,
            bounded_inline: false,
            inline_boundaries: false,
            read_only: false,
            highlighter: highlight::Tool::new(cx),
            inline_height: 0.,
            applied_beyond: None,
            focus_mode: false,
            arrival,
            review_hover,
            review_selection,
            arrival_active: false,
            arrival_task: None,
            dim,
            lit: None,
            typewriter: typewriter::State::default(),
            autocorrect: autocorrect::Autocorrect::default(),
            _subscriptions: subscriptions,
        };
        configure(&mut this, window, cx);
        let beyond = this.inline.then_some(0);
        this.applied_beyond = Some(beyond);
        this.state.update(cx, |state, cx| {
            state.set_scroll_beyond_last_line(beyond, window, cx);
        });
        this.defer_sync = false;
        this.text_changed_inner(false, cx);
        this.sync_cursor_shape(cx);
        this
    }

    /// Placeholder text shown when the prose buffer is empty.
    pub fn set_placeholder(&mut self, text: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.into();
        self.state.update(cx, |state, cx| state.set_placeholder(text, window, cx));
    }

    pub fn text(&self, cx: &App) -> String {
        self.state.read(cx).text().to_string()
    }

    /// Borrow the editor's current text without allocating a copy from the rope.
    pub fn text_str(&self) -> &str {
        &self.text
    }

    pub fn words(&self) -> usize {
        self.words
    }

    /// Words in the selection; zero without one.
    pub fn selection_words(&self) -> usize {
        self.selection_words
    }

    /// Show the editor again after another document took its place: as the
    /// writer left it, but with no hover card, and in the mode a document
    /// opens in. Draws everything anew, since the theme may have changed.
    pub fn resume(&mut self, cx: &mut Context<Self>) {
        if self.suggesting() && self.typed_change(true, cx).is_none() {
            self.set_suggesting(None, cx);
        }
        self.clear_mark_hover(cx);
        self.hide_card(cx);
        self.set_mode(Self::initial_mode(cx), cx);
        self.restyle(cx);
        self.sync_tokens(cx);
        self.sync_spacing(cx);
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.focus(window, cx));
    }

    /// Whether the keyboard is in this editor.
    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.state.read(cx).focus_handle(cx).contains_focused(window, cx) || self.draft_focused(window, cx)
    }

    /// The cursor, as a byte offset into the Markdown source.
    pub fn cursor(&self, cx: &App) -> usize {
        self.state.read(cx).cursor()
    }

    /// Current vertical scroll offset in pixels (`<= 0.0`).
    pub fn scroll_y(&self, cx: &App) -> f64 {
        self.state.read(cx).scroll_y_f64()
    }

    /// Restore a saved vertical scroll offset (`<= 0.0`).
    pub fn set_scroll_y(&self, y: f64, cx: &mut Context<Self>) {
        if y.is_finite() && y <= 0. {
            self.state.update(cx, |state, cx| state.set_scroll_y_f64(y, cx));
        }
    }

    pub(crate) fn go_to_beginning(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_cursor(0, window, cx);
        self.typewriter.recenter_task = None;
        self.typewriter.manual_position = Some(0..0);
        self.state.update(cx, |state, cx| state.set_scroll_offset(point(px(0.), px(0.)), cx));
    }

    /// Put the cursor at a byte offset (clamped to the text) and scroll to it.
    pub fn set_cursor(&self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let text = state.text();
            let mut offset = offset.min(text.len());
            let position = if text.len() == self.text.len() {
                offset = self.text.floor_char_boundary(offset);
                longhand_core_position(&self.text, offset)
            } else {
                let source = text.to_string();
                offset = source.floor_char_boundary(offset);
                longhand_core_position(&source, offset)
            };
            state.set_cursor_position(position, window, cx);
        });
    }
}
