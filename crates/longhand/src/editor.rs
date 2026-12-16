//! The scene editor: one Markdown buffer shown three ways
//! (`docs/design/editor/README.md`).
//!
//! - **Source**: raw Markdown, formatting markers in a muted color.
//! - **Live preview**: markers hidden, except in the paragraph with the cursor.
//! - **Rendered**: markers always hidden, with a formatting toolbar.
//!
//! All three use one GPUI Kit `EditorState` (the code-editor mode, set up for
//! prose: soft wrap, a serif font, no line numbers, folding, indent guides,
//! auto-closing or active-line band, and word-processor keys, `prose_keys`),
//! so switching views keeps the text, the selection and the undo history.
//! Hidden markers are *inline tokens*: atomic ranges drawn by our own (empty)
//! element, which the cursor steps over in one keypress and backspace
//! deletes whole (tokens in the code editor are a vendored change,
//! `vendor/gpui-base/LONGHAND.md`). The code
//! editor adds what the textarea lacks: the overview ruler and spacers
//! (`marks`, `spacing`). See `docs/spikes/prose-editor/README.md`.

use std::ops::Range;

use gpui_kit::component::input::{EditorState, InputContent, InputEditsEvent, InputEvent, TextDecorationCollection};
use gpui_base::input::{InputHistoryEvent, InputTypedEvent};
use gpui_kit::*;
use longhand_core::format::{self, Edit, Inline};
use longhand_core::markdown::Concealed;

/// The editor's padding on each side of the text (`px_6`).
pub(crate) const TEXT_PADDING: f32 = 24.;
/// Where the mark gutter ends, from the left of the text column: just short
/// of the text, and clear of the sheet's edge.
const GUTTER_RIGHT: f32 = 28.;

pub mod annotations;
mod autocorrect;
mod clipboard;
mod context_menu;
pub(crate) mod cuts;
pub(crate) use clipboard::copied;
mod derived;
mod diagnostics;
pub(crate) mod draft;
pub mod findings;
mod focus;
mod lacks;
mod links;
pub mod marks;
mod modal;
mod prose_keys;
mod render;
mod search;
mod selection;
pub(crate) use selection::ProseSelection;
pub mod revision;
mod spacing;
mod style;
pub mod to_codex;
#[cfg(test)]
mod tests;
mod typewriter;
mod title;
mod visibility;

pub use visibility::MarkSettings;

pub const CONTEXT: &str = "SceneEditor";

use derived::longhand_core_position;
pub use diagnostics::NextDiagnostic;
use style::render_token;
pub(crate) use style::{paragraph_spacing, prose_column_width, prose_font, prose_size, style_for};

actions!(
    scene_editor,
    [
        ToggleItalic,
        ToggleBold,
        InsertSceneBreak,
        ToggleQuote,
        /// Open the entity whose name is under the cursor.
        GoToEntity,
        /// Open the entry named at the cursor in the other pane.
        GoToEntityToSide,
    ]
);

/// How the prose shows its Markdown. `[editor] view` names one in lowercase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    Source,
    Preview,
    Rendered,
}

impl ViewMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Source => "Source",
            Self::Preview => "Live preview",
            Self::Rendered => "Rendered",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Source => Self::Preview,
            Self::Preview => Self::Rendered,
            Self::Rendered => Self::Source,
        }
    }

    /// Stable name for the UI state file.
    pub fn key(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Preview => "preview",
            Self::Rendered => "rendered",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Source, Self::Preview, Self::Rendered].into_iter().find(|v| v.key() == key)
    }
}

pub enum SceneEditorEvent {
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
    /// The writer asked to add a name to the Codex.
    Create(crate::create::Create),
    /// The writer asked to make a name in the text another name of an entry.
    AddAlias(longhand_core::Slug, String),
    /// The writer acted on a finding's card.
    Finding(findings::FindingRequest),
    /// The writer asked to accept a word as spelled right in this project.
    AddToDictionary(String),
}

impl SceneEditorEvent {
    /// The writer asked for something, so they are in this editor: not a
    /// change, which can also come from outside it.
    pub fn is_request(&self) -> bool {
        match self {
            Self::Changed | Self::SelectionChanged | Self::AnnotationsChanged => false,
            Self::TitleChanged(_) | Self::OpenEntity { .. }
            | Self::Create(_)
            | Self::AddAlias(..)
            | Self::Finding(_)
            | Self::AddToDictionary(_) => true,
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
    /// The one collection `restyle` fills: Markdown, links, annotations and
    /// diagnostics, composed.
    decorations: TextDecorationCollection,
    styles: longhand_core::draft::Styles,
    style_history: std::collections::BTreeMap<u64, draft::StyleEdit>,
    draft_size: (Pixels, u32, SharedString),
    view: ViewMode,
    /// The text as of the last change, and what was derived from it.
    text: String,
    concealed: Vec<Concealed>,
    words: usize,
    selection: Range<usize>,
    selection_words: usize,
    /// In live preview: the lines whose markers are shown, as last applied.
    revealed: Option<Range<usize>>,
    /// The ranges hidden as tokens, which motions skip.
    hidden: Vec<Range<usize>>,
    modal: modal::Modal,
    /// Entity links, when set (`set_links`).
    links: Option<links::LinkState>,
    hover: links::Hover,
    /// Gutter and overview-ruler marks, by layer.
    marks: marks::Marks,
    visibility: MarkSettings,
    /// The editor's spacers and line heights (`spacing`).
    spacing: std::rc::Rc<spacing::Spacing>,
    title: Option<title::Title>,
    title_rows: usize,
    /// `[prose] paragraph_spacing` as last applied.
    paragraph_spacing: f32,
    annotations: annotations::AnnotationLayer,
    cuts: cuts::CutHistory,
    /// The findings' passages in the scene (`findings`).
    findings: findings::FindingLayer,
    /// Revision passes: marking edits, drawing marks (`revision`).
    revision: revision::RevisionLayer,
    /// The text an edit the editor made itself ([`Self::apply`]) applies
    /// to: `text` already holds the result when its edit event arrives.
    edit_base: Option<String>,
    formatting: bool,
    diagnostics: diagnostics::DiagnosticLayer,
    /// Focus mode (`focus`): the toolbar is hidden and text away from the
    /// cursor dimmed, by its own decoration collection.
    focus_mode: bool,
    dim: TextDecorationCollection,
    /// The lit range and text length the dimming was last set for.
    lit: Option<(Range<usize>, usize)>,
    /// Typewriter scrolling (`typewriter`): whether the engine is set to
    /// center the cursor, and whether the left button is down in the text.
    centered: bool,
    pointer_down: bool,
    /// Typographic autocorrect's last correction and undo steps.
    autocorrect: autocorrect::Autocorrect,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SceneEditorEvent> for SceneEditor {}

impl SceneEditor {
    pub fn new(prose: &str, view: ViewMode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prose = prose.to_owned();
        let state = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .line_number(false)
                .folding(false)
                .indent_guides(false)
                .auto_close(false)
                .smart_indent(false)
                .active_line(false)
                .soft_wrap(true)
                .searchable(true)
                .default_value(prose);
            state.set_token_renderer(Some(render_token));
            state
        });
        let spacing = std::rc::Rc::new(spacing::Spacing::default());
        state.update(cx, |state, cx| state.set_spacer_provider(Some(spacing.clone()), cx));
        let decorations = state.update(cx, |state, cx| state.create_decorations_collection(Vec::new(), cx));
        // After the styling, which wins where both set a property; dimming
        // only fades.
        let dim = state.update(cx, |state, cx| state.create_decorations_collection(Vec::new(), cx));
        let subscriptions = vec![
            // Emitted before the `Change` that follows it.
            cx.subscribe(&state, |this, _, event: &InputEditsEvent, cx| this.text_edited(event, cx)),
            cx.subscribe_in(&state, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.text_changed(cx);
                }
            }),
            cx.observe(&state, |this, _, cx| this.state_notified(cx)),
            // After the change it replayed.
            cx.subscribe(&state, |this, _, event: &InputHistoryEvent, cx| {
                if let Some(edit) = this.style_history.get(&event.step) {
                    cx.emit(edit.replay(event.undo));
                }
                this.history_replayed(event, cx);
                this.cut_replayed(event, cx);
                this.revision_history_replayed(event, cx);
                this.autocorrect_replayed(event, cx);
            }),
            // After the change the typing made.
            cx.subscribe_in(&state, window, |this, _, event: &InputTypedEvent, window, cx| {
                this.on_typed(event, window, cx)
            }),
        ];
        let mut this = Self {
            state,
            decorations,
            styles: Default::default(),
            style_history: Default::default(),
            draft_size: Default::default(),
            view,
            text: String::new(),
            concealed: Vec::new(),
            words: 0,
            selection: 0..0,
            selection_words: 0,
            revealed: None,
            hidden: Vec::new(),
            modal: modal::Modal::new(Self::initial_mode(cx)),
            links: None,
            hover: links::Hover::default(),
            marks: marks::Marks::default(),
            visibility: MarkSettings::default(),
            spacing,
            title: None,
            title_rows: 0,
            paragraph_spacing: paragraph_spacing(cx),
            annotations: annotations::AnnotationLayer::default(),
            cuts: cuts::CutHistory::default(),
            findings: findings::FindingLayer::default(),
            revision: revision::RevisionLayer::default(),
            edit_base: None,
            formatting: false,
            diagnostics: diagnostics::DiagnosticLayer::default(),
            focus_mode: false,
            dim,
            lit: None,
            centered: false,
            pointer_down: false,
            autocorrect: autocorrect::Autocorrect::default(),
            _subscriptions: subscriptions,
        };
        this.text_changed(cx);
        this.sync_cursor_shape(cx);
        this
    }

    pub fn text(&self, cx: &App) -> String {
        self.state.read(cx).text().to_string()
    }

    pub fn words(&self) -> usize {
        self.words
    }

    /// Words in the selection; zero without one.
    pub fn selection_words(&self) -> usize {
        self.selection_words
    }

    pub fn view(&self) -> ViewMode {
        self.view
    }

    pub fn set_view(&mut self, view: ViewMode, cx: &mut Context<Self>) {
        self.view = view;
        self.sync_prose_edits(cx);
        self.revealed = None;
        self.restyle(cx);
        self.sync_tokens(cx);
        self.sync_spacing(cx);
        cx.notify();
    }

    /// Show the editor again after another document took its place: as the
    /// writer left it, but with no hover card, and in the mode a document
    /// opens in. Draws everything anew, since the theme may have changed.
    pub fn resume(&mut self, view: ViewMode, cx: &mut Context<Self>) {
        self.hide_card(cx);
        self.set_mode(Self::initial_mode(cx), cx);
        self.set_view(view, cx);
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.focus(window, cx));
    }

    /// Whether the keyboard is in this editor.
    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.state.read(cx).focus_handle(cx).contains_focused(window, cx)
    }

    /// The cursor, as a byte offset into the Markdown source.
    pub fn cursor(&self, cx: &App) -> usize {
        self.state.read(cx).cursor()
    }

    /// Put the cursor at a byte offset (clamped to the text) and scroll to it.
    pub fn set_cursor(&self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let text = state.text();
            let mut offset = offset.min(text.len());
            let source = text.to_string();
            while !source.is_char_boundary(offset) {
                offset -= 1;
            }
            let position = longhand_core_position(&source, offset);
            state.set_cursor_position(position, window, cx);
        });
    }

    #[cfg(test)]
    pub fn state(&self) -> &Entity<EditorState> {
        &self.state
    }

    // ---- Formatting -----------------------------------------------------

    fn apply(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_base = Some(self.text.clone());
        self.state.update(cx, |state, cx| {
            // Tokens must not cut through the range being replaced; they are
            // recomputed from the new text right after.
            state.set_tokens(InputContent::new(state.value()), cx).ok();
            state.set_selected_range(edit.range.clone(), cx);
            state.replace(edit.text.clone(), window, cx);
            state.set_selected_range(edit.selection.clone(), cx);
        });
        self.revealed = None;
        self.text_changed(cx);
    }

    fn toggle_inline(&mut self, style: Inline, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.state.read(cx).selected_range();
        let edit = format::toggle_inline(&self.text, selection, style);
        self.apply(edit, window, cx);
    }

    fn on_toggle_italic(&mut self, _: &ToggleItalic, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_inline(Inline::Emphasis, window, cx);
    }

    fn on_toggle_bold(&mut self, _: &ToggleBold, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_inline(Inline::Strong, window, cx);
    }

    fn on_scene_break(&mut self, _: &InsertSceneBreak, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.state.read(cx).selected_range().end;
        let edit = format::insert_scene_break(&self.text, cursor);
        self.apply(edit, window, cx);
    }

    fn on_toggle_quote(&mut self, _: &ToggleQuote, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.state.read(cx).selected_range();
        let edit = format::toggle_quote(&self.text, selection);
        self.apply(edit, window, cx);
    }
}
