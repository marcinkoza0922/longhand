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

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{
    Editor, EditorState, InlineToken, InlineTokenContext, InputContent, InputEditsEvent, InputEvent, TextDecoration,
    TextDecorationCollection,
};
use gpui_base::input::{InputHistoryEvent, InputTypedEvent};
use gpui_kit::component::theme::Theme;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::format::{self, Edit, Inline};
use longhand_core::markdown::{self, ConcealKind, Concealed, SpanKind};
use longhand_core::text::word_count;

/// The editor's padding on each side of the text (`px_6`).
const TEXT_PADDING: f32 = 24.;
/// Prose of typical letter frequencies, to measure a font's average
/// character width by: the measure counts characters, spaces included.
const MEASURE_SAMPLE: &str = "It was the best of times, it was the worst of times, it was the age of wisdom, \
                              it was the age of foolishness; she said nothing, and the harbour lights went out.";
/// Where the mark gutter ends, from the left of the text column: just short
/// of the text, which starts after the editor's 24 px padding.
const GUTTER_RIGHT: f32 = 20.;

pub mod annotations;
mod autocorrect;
mod diagnostics;
mod focus;
mod links;
pub mod marks;
mod modal;
mod prose_keys;
pub mod revision;
mod spacing;
#[cfg(test)]
mod tests;
mod typewriter;

pub const CONTEXT: &str = "SceneEditor";

pub use diagnostics::NextDiagnostic;

actions!(
    scene_editor,
    [
        ToggleItalic,
        ToggleBold,
        InsertSceneBreak,
        ToggleQuote,
        /// Open the entity whose name is under the cursor.
        GoToEntity,
    ]
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// The text changed.
    Changed,
    /// The selection moved; word counts for the selection may differ.
    SelectionChanged,
    /// The writer asked to open a linked entity (`GoToEntity`, or a click
    /// on a hover card).
    OpenEntity(longhand_core::Slug),
    /// Annotations changed without the text changing (a comment was added,
    /// a suggestion rejected): they need saving.
    AnnotationsChanged,
    /// The writer asked to accept a word as spelled right in this project.
    AddToDictionary(String),
}

/// What the editor needs to link entity names
/// (`docs/design/editor/entity-links.md`).
#[derive(Clone)]
pub struct Links {
    pub linker: std::rc::Rc<longhand_core::mentions::Linker>,
    pub cards: crate::bible::Cards,
    /// An entity not to link: the one whose sheet this editor shows.
    pub exclude: Option<longhand_core::Slug>,
}

pub struct SceneEditor {
    state: Entity<EditorState>,
    /// The one collection `restyle` fills: Markdown, links, annotations and
    /// diagnostics, composed.
    decorations: TextDecorationCollection,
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
    /// The editor's spacers and line heights (`spacing`).
    spacing: std::rc::Rc<spacing::Spacing>,
    /// `[prose] paragraph_spacing` as last applied.
    paragraph_spacing: f32,
    annotations: annotations::AnnotationLayer,
    /// Revision passes: marking edits, drawing marks (`revision`).
    revision: revision::RevisionLayer,
    /// The text an edit the editor made itself ([`Self::apply`]) applies
    /// to: `text` already holds the result when its edit event arrives.
    edit_base: Option<String>,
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
                this.history_replayed(event, cx);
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
            spacing,
            paragraph_spacing: paragraph_spacing(cx),
            annotations: annotations::AnnotationLayer::default(),
            revision: revision::RevisionLayer::default(),
            edit_base: None,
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

    #[cfg(test)]
    pub fn view(&self) -> ViewMode {
        self.view
    }

    pub fn set_view(&mut self, view: ViewMode, cx: &mut Context<Self>) {
        self.view = view;
        self.revealed = None;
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
            let _ = state.set_tokens(InputContent::new(state.value()), cx);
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

    // ---- Derived state --------------------------------------------------

    /// Exact edits, before the `Change` they belong to: move whatever is
    /// anchored to the text. `self.text` is still the text before them.
    ///
    /// Each edit is narrowed to what really changed first: an IME commit
    /// arrives as one whole-text replacement, which would orphan everything.
    /// With a revision pass active, the writer's edits are marked (not undo
    /// and redo: `revision`).
    fn text_edited(&mut self, event: &InputEditsEvent, cx: &mut Context<Self>) {
        let edits = event.edits();
        let base = self.edit_base.take().filter(|base| edits.first().is_some_and(|(edit, after)| fits(base, edit, after)));
        let mut before = base.unwrap_or_else(|| self.text.clone());
        let pass = self.begin_revision_edits(event.is_replay(), cx);
        for (ix, (edit, after)) in edits.iter().enumerate() {
            let (range, new_len) = narrow_edit(&before, edit, after);
            match &pass {
                Some(pass) => {
                    let new_text = after.slice(range.start..range.start + new_len).to_string();
                    self.mark_revision_edit(&before, range.clone(), &new_text, pass);
                }
                None => self.follow_edit(range.clone(), new_len),
            }
            self.diagnostics.edited(range, new_len);
            if ix + 1 < edits.len() {
                before = after.to_string();
            }
        }
        self.end_revision_edits(event.is_replay());
    }

    fn text_changed(&mut self, cx: &mut Context<Self>) {
        self.text = self.text(cx);
        self.words = word_count(&self.text);
        self.concealed = markdown::concealed(&self.text);
        let overrides = self.link_overrides();
        if let Some(links) = &mut self.links {
            links.refresh(&self.text, &overrides);
        }
        self.sync_annotation_marks(cx);
        self.hide_card(cx);
        self.restyle(cx);
        self.update_selection(cx);
        self.sync_tokens(cx);
        self.sync_spacing(cx);
        self.sync_dim(cx);
        self.diagnostics_text_changed(cx);
        cx.emit(SceneEditorEvent::Changed);
    }

    /// Called whenever the state notifies: cursor moves, selection, focus.
    fn state_notified(&mut self, cx: &mut Context<Self>) {
        if self.update_selection(cx) {
            self.hide_card(cx);
            self.modal_selection_changed(cx);
            if self.view == ViewMode::Preview && Some(self.reveal_range()) != self.revealed {
                self.sync_tokens(cx);
            }
            self.sync_dim(cx);
            self.autocorrect_selection_changed();
            self.typewriter_selection_changed(cx);
            cx.emit(SceneEditorEvent::SelectionChanged);
        }
    }

    /// Re-read the selection. Returns whether it changed.
    fn update_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let selection = self.state.read(cx).selected_range();
        if selection == self.selection {
            return false;
        }
        self.selection_words = self.text.get(selection.clone()).map(word_count).unwrap_or(0);
        self.selection = selection;
        true
    }

    /// The whole lines the selection touches.
    fn reveal_range(&self) -> Range<usize> {
        let text = &self.text;
        let start = self.selection.start.min(text.len());
        let end = self.selection.end.min(text.len()).max(start);
        let line_start = text.get(..start).and_then(|t| t.rfind('\n')).map_or(0, |i| i + 1);
        let line_end = text.get(end..).and_then(|t| t.find('\n')).map_or(text.len(), |i| end + i);
        line_start..line_end
    }

    fn restyle(&mut self, cx: &mut Context<Self>) {
        let decorations = self.composed_decorations(cx);
        self.decorations.set(decorations, cx);
    }

    /// The text decorations of every layer, as `restyle` applies them.
    #[cfg(test)]
    pub(crate) fn decorations(&self, cx: &App) -> Vec<TextDecoration> {
        self.composed_decorations(cx)
    }

    fn composed_decorations(&self, cx: &App) -> Vec<TextDecoration> {
        let theme = cx.theme();
        let mut decorations: Vec<_> = markdown::spans(&self.text)
            .into_iter()
            .filter_map(|span| style_for(span.kind, theme).map(|style| TextDecoration::new(span.range, style)))
            .collect();
        if let Some(links) = &self.links {
            decorations.extend(links.decorations(theme));
        }
        decorations.extend(self.annotations.decorations(theme));
        decorations.extend(self.revision_decorations(cx));
        decorations.extend(self.diagnostics.decorations(theme));
        decorations
    }

    /// Paragraph spacing and space around scene breaks in live preview and
    /// rendered (`spacing`).
    fn sync_spacing(&mut self, cx: &mut Context<Self>) {
        self.paragraph_spacing = paragraph_spacing(cx);
        let (spacers, heights) = match self.view {
            ViewMode::Source => (Vec::new(), Vec::new()),
            ViewMode::Preview | ViewMode::Rendered => (
                spacing::spacers(&self.text, &self.concealed),
                spacing::paragraph_heights(&self.text, &self.concealed, self.paragraph_spacing),
            ),
        };
        if self.spacing.set(spacers, heights) {
            self.state.update(cx, |state, cx| state.refresh_spacers(cx));
        }
    }

    /// Hide the markers the current view hides.
    fn sync_tokens(&mut self, cx: &mut Context<Self>) {
        let revealed = match self.view {
            ViewMode::Source => None,
            ViewMode::Preview => Some(self.reveal_range()),
            ViewMode::Rendered => Some(usize::MAX..usize::MAX),
        };
        self.revealed = revealed.clone().filter(|_| self.view == ViewMode::Preview);
        let state_text = self.state.read(cx).value();
        if state_text.as_ref() != self.text {
            return; // A change event is on its way and will call us again.
        }
        let mut content = InputContent::new(state_text);
        self.hidden.clear();
        if let Some(revealed) = revealed {
            let selection = &self.selection;
            let cuts = |r: &Range<usize>, at: usize| r.start < at && at < r.end;
            for concealed in &self.concealed {
                let r = &concealed.range;
                let on_cursor_line = r.start <= revealed.end && revealed.start <= r.end;
                if on_cursor_line || cuts(r, selection.start) || cuts(r, selection.end) {
                    continue;
                }
                let raw = &self.text[r.clone()];
                let token = match &concealed.kind {
                    ConcealKind::Marker => InlineToken::new(TOKEN_MARKER, raw),
                    ConcealKind::Quote => InlineToken::new(TOKEN_QUOTE, raw).with_label("Quote"),
                    ConcealKind::SceneBreak => InlineToken::new(TOKEN_BREAK, raw).with_label("Scene break"),
                    ConcealKind::FootnoteRef(label) => InlineToken::new(TOKEN_FOOTNOTE, raw).with_label(label.as_str()),
                };
                content = match content.clone().with_token(r.clone(), token) {
                    Ok(content) => content,
                    Err(_) => continue,
                };
                self.hidden.push(r.clone());
            }
        }
        self.state.update(cx, |state, cx| {
            // Fails only if a token would split the selection or during IME
            // composition; the markers then stay visible until the next change.
            let _ = state.set_tokens(content, cx);
        });
    }
}

const TOKEN_MARKER: &str = "md-marker";
const TOKEN_QUOTE: &str = "md-quote";
const TOKEN_BREAK: &str = "md-scene-break";
const TOKEN_FOOTNOTE: &str = "md-footnote";

/// How a hidden marker is drawn in place of its text.
fn render_token(token: &InlineTokenContext, _: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    match token.token().id().as_ref() {
        TOKEN_BREAK => div()
            .w(token.available_width())
            .h(token.line_height())
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme.muted_foreground)
            .child("⁂")
            .into_any_element(),
        TOKEN_QUOTE => div()
            .w(px(18.))
            .h(token.line_height())
            .py(px(3.))
            .child(div().h_full().w(px(3.)).rounded(px(1.5)).bg(theme.border))
            .into_any_element(),
        TOKEN_FOOTNOTE => div()
            .px(px(1.))
            .text_xs()
            .text_color(theme.blue)
            .child(token.token().label().clone())
            .into_any_element(),
        // Markers take no space; layout gives every token at least 1 px.
        _ => div().w(px(0.)).into_any_element(),
    }
}

fn style_for(kind: SpanKind, theme: &Theme) -> Option<HighlightStyle> {
    let muted = HighlightStyle { color: Some(theme.muted_foreground), ..Default::default() };
    Some(match kind {
        SpanKind::Emphasis => HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() },
        SpanKind::Strong | SpanKind::Heading => {
            HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() }
        }
        SpanKind::Marker | SpanKind::SceneBreak | SpanKind::FootnoteDef => muted,
        SpanKind::FootnoteRef => HighlightStyle { color: Some(theme.blue), ..Default::default() },
        SpanKind::BlockQuote => return None,
    })
}

/// Whether `before` can be the text `edit` applied to: the lengths agree.
fn fits(before: &str, edit: &gpui_kit::component::input::InputEdit, after: &gpui_kit::component::input::Rope) -> bool {
    before.len() + (edit.new_end_byte - edit.start_byte) == after.len() + (edit.old_end_byte - edit.start_byte)
}

/// An input edit as the range it replaced (bytes, before) and the length of
/// its new text, without the text it left as it was: the common prefix and
/// suffix of the old and new text. `before` is the text the edit applies
/// to; if it doesn't fit the edit (the editor already took the new text),
/// the edit is kept whole.
fn narrow_edit(
    before: &str,
    edit: &gpui_kit::component::input::InputEdit,
    after: &gpui_kit::component::input::Rope,
) -> (Range<usize>, usize) {
    let range = edit.start_byte..edit.old_end_byte;
    let new_len = edit.new_end_byte - edit.start_byte;
    let fits = before.len() + new_len == after.len() + range.len();
    let (Some(old), true) = (before.get(range.clone()), fits) else { return (range, new_len) };
    if old.is_empty() || new_len == 0 {
        return (range, new_len);
    }
    let new = after.slice(edit.start_byte..edit.new_end_byte).to_string();
    let prefix: usize =
        old.chars().zip(new.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    let suffix: usize = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    (range.start + prefix..range.end - suffix, new_len - prefix - suffix)
}

/// Line and UTF-16 column of a byte offset, as the editor's cursor API takes them.
fn longhand_core_position(text: &str, offset: usize) -> gpui_kit::component::input::Position {
    let before = &text[..offset];
    let line = before.matches('\n').count();
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let character = before[line_start..].encode_utf16().count();
    gpui_kit::component::input::Position::new(line as u32, character as u32)
}

/// Rows between paragraphs in live preview and rendered: `[prose]
/// paragraph_spacing`, kept from a tenth of a row to three rows.
fn paragraph_spacing(cx: &App) -> f32 {
    let spacing = cx.try_global::<crate::config::Config>().map_or(0.5, |c| c.prose.paragraph_spacing);
    if spacing.is_finite() { spacing.clamp(0.1, 3.) } else { 0.5 }
}

/// Serif families to try for prose, in order, when `[prose] font` doesn't
/// name one.
const PROSE_FONTS: &[&str] = &["Noto Serif", "Source Serif 4", "Literata", "Libertinus Serif", "Liberation Serif", "DejaVu Serif"];

/// The prose font: `[prose] font`, else `LONGHAND_PROSE_FONT`, else the
/// first installed family from [`PROSE_FONTS`], else the UI font.
pub(crate) fn prose_font(cx: &App) -> SharedString {
    if let Some(font) = cx.global::<crate::config::Config>().prose.font.as_deref().filter(|f| !f.is_empty()) {
        return font.to_owned().into();
    }
    static FONT: std::sync::OnceLock<Option<SharedString>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        if let Some(font) = std::env::var("LONGHAND_PROSE_FONT").ok().filter(|f| !f.is_empty()) {
            return Some(font.into());
        }
        let installed = cx.text_system().all_font_names();
        PROSE_FONTS.iter().find(|f| installed.iter().any(|i| i == *f)).map(|f| SharedString::from(*f))
    })
    .clone()
    .unwrap_or_else(|| cx.theme().font_family.clone())
}

/// `[prose]` size and line height, with sane bounds.
pub(crate) fn prose_size(cx: &App) -> (Pixels, f32) {
    let prose = &cx.global::<crate::config::Config>().prose;
    (px(prose.size.clamp(8., 72.)), prose.line_height.clamp(1., 3.))
}

/// The width of the prose column, padding included: `[prose] measure`
/// characters of the prose font at the prose size. A character's width is
/// the average advance over [`MEASURE_SAMPLE`], as the font draws it;
/// half the size if the font can't be measured.
pub(crate) fn prose_column_width(cx: &App) -> Pixels {
    type Cache = std::collections::HashMap<(SharedString, u32), f32>;
    thread_local!(static AVERAGE: std::cell::RefCell<Cache> = Default::default());
    let (size, _) = prose_size(cx);
    let font = prose_font(cx);
    let key = (font.clone(), f32::from(size).to_bits());
    let average = AVERAGE.with(|cache| {
        *cache.borrow_mut().entry(key).or_insert_with(|| {
            let text_system = cx.text_system();
            let id = text_system.resolve_font(&gpui_kit::font(font.clone()));
            let total: f32 = MEASURE_SAMPLE
                .chars()
                .map(|c| text_system.advance(id, size, c).map_or(0., |a| f32::from(a.width)))
                .sum();
            let average = total / MEASURE_SAMPLE.chars().count() as f32;
            if average > 0. { average } else { f32::from(size) * 0.5 }
        })
    });
    let measure = cx.global::<crate::config::Config>().prose.measure.clamp(20., 200.);
    px((measure * average).round() + 2. * TEXT_PADDING)
}

fn toolbar_button(
    id: &'static str,
    label: &'static str,
    tooltip: &'static str,
    action: impl Action + Clone,
    cx: &App,
) -> Button {
    let dispatch = action.boxed_clone();
    Button::new(id)
        .ghost()
        .xsmall()
        .label(label)
        .tooltip(crate::keys::tooltip(tooltip, &action, cx))
        .on_click(move |_, window, cx| window.dispatch_action(dispatch.boxed_clone(), cx))
}

impl Render for SceneEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_modal(cx);
        if self.paragraph_spacing != paragraph_spacing(cx) {
            self.sync_spacing(cx);
        }
        self.sync_typewriter(window, cx);
        let key_context = self.key_context(cx);
        let theme = cx.theme();
        let toolbar = h_flex()
            .debug_selector(|| "format-toolbar".into())
            .flex_none()
            .justify_center()
            .gap_1()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .child(toolbar_button("fmt-italic", "Italic", "Italic", ToggleItalic, cx))
            .child(toolbar_button("fmt-bold", "Bold", "Bold", ToggleBold, cx))
            .child(toolbar_button("fmt-break", "Scene break", "Insert a scene break", InsertSceneBreak, cx))
            .child(toolbar_button("fmt-quote", "Quote", "Block quote", ToggleQuote, cx));

        let root = v_flex()
            .size_full()
            .key_context(key_context)
            .capture_key_down(cx.listener(Self::on_modal_key_down));
        let root = Self::diagnostic_actions(root, cx);
        let root = Self::prose_key_actions(root, cx);
        let root = Self::revision_actions(root, cx);
        Self::annotation_actions(Self::modal_actions(root, cx), cx)
            .on_action(cx.listener(Self::on_toggle_italic))
            .on_action(cx.listener(Self::on_toggle_bold))
            .on_action(cx.listener(Self::on_scene_break))
            .on_action(cx.listener(Self::on_toggle_quote))
            .on_action(cx.listener(Self::on_go_to_entity))
            .capture_action(cx.listener(Self::on_backspace))
            .when(self.view == ViewMode::Rendered && !self.focus_mode, |this| this.child(toolbar))
            .child(
                div()
                    .id("scene-text")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .justify_center()
                    .on_mouse_move(cx.listener(Self::on_pointer_move))
                    .on_hover(cx.listener(Self::on_text_hover))
                    .capture_any_mouse_down(cx.listener(Self::on_ruler_mouse_down))
                    .capture_any_mouse_down(cx.listener(Self::on_typewriter_mouse_down))
                    .capture_any_mouse_up(cx.listener(Self::on_typewriter_mouse_up))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_typewriter_mouse_up))
                    .child(
                    div().relative().h_full().w_full().max_w(prose_column_width(cx)).child(
                        Editor::new(&self.state)
                            .appearance(false)
                            .bordered(false)
                            .h_full()
                            .px(px(TEXT_PADDING))
                            .py_4()
                            .font_family(prose_font(cx))
                            .text_size(prose_size(cx).0)
                            .line_height(relative(prose_size(cx).1)),
                    )
                    // After the editor, so it lays out from this frame's text.
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(GUTTER_RIGHT - marks::GUTTER_WIDTH))
                            .w(px(marks::GUTTER_WIDTH))
                            .child(self.render_gutter(cx)),
                    )
                    // Empty revision marks, over the text.
                    .child(div().absolute().top_0().bottom_0().left_0().right_0().child(self.render_caret_marks(cx))),
                ),
            )
            .children(self.render_card(window, cx))
    }
}
