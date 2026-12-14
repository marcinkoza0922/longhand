//! The scene editor: GPUI Kit's `Editor` set up for prose.
//!
//! This is the milestone 0 spike (see `docs/spikes/prose-editor.md`): soft
//! wrapping, a proportional font in a centered column, and Markdown styling
//! through text decorations.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{Editor, EditorState, InputEvent, TextDecoration, TextDecorationCollection};
use gpui_kit::component::theme::Theme;
use gpui_kit::*;
use longhand_core::markdown::{self, SpanKind};
use longhand_core::text::word_count;

/// Width of the text column. Roughly 70–80 characters at the prose size,
/// a comfortable measure for long reading.
const MEASURE: f32 = 720.;
const PROSE_SIZE: f32 = 17.;
const PROSE_LINE_HEIGHT: f32 = 1.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    /// Raw Markdown; formatting markers shown in a muted color.
    Source,
    /// Formatting markers faded out. True hiding needs editor support; see
    /// the spike notes.
    Preview,
}

impl ViewMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Source => "Source",
            Self::Preview => "Preview",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Source => Self::Preview,
            Self::Preview => Self::Source,
        }
    }
}

pub enum SceneEditorEvent {
    /// The text changed.
    Changed,
}

pub struct SceneEditor {
    state: Entity<EditorState>,
    decorations: TextDecorationCollection,
    view: ViewMode,
    words: usize,
    _subscription: Subscription,
}

impl EventEmitter<SceneEditorEvent> for SceneEditor {}

impl SceneEditor {
    pub fn new(prose: &str, view: ViewMode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let prose = prose.to_owned();
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .soft_wrap(true)
                .searchable(true)
                .default_value(prose)
        });
        let decorations = state.update(cx, |state, cx| state.create_decorations_collection(Vec::new(), cx));
        let subscription = cx.subscribe_in(&state, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.refresh(cx);
                cx.emit(SceneEditorEvent::Changed);
            }
        });
        let mut this = Self { state, decorations, view, words: 0, _subscription: subscription };
        this.refresh(cx);
        this
    }

    pub fn text(&self, cx: &App) -> String {
        self.state.read(cx).text().to_string()
    }

    pub fn words(&self) -> usize {
        self.words
    }

    pub fn set_view(&mut self, view: ViewMode, cx: &mut Context<Self>) {
        self.view = view;
        self.refresh(cx);
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.focus(window, cx));
    }

    /// Recompute word count and Markdown styling from the current text.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        self.words = word_count(&text);
        let theme = cx.theme();
        let decorations = markdown::spans(&text)
            .into_iter()
            .filter_map(|span| style_for(span.kind, self.view, theme).map(|style| TextDecoration::new(span.range, style)))
            .collect();
        self.decorations.set(decorations, cx);
    }
}

fn style_for(kind: SpanKind, view: ViewMode, theme: &Theme) -> Option<HighlightStyle> {
    let muted = HighlightStyle { color: Some(theme.muted_foreground), ..Default::default() };
    Some(match kind {
        SpanKind::Emphasis => HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() },
        SpanKind::Strong | SpanKind::Heading => {
            HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() }
        }
        SpanKind::Marker => match view {
            ViewMode::Source => muted,
            ViewMode::Preview => HighlightStyle { fade_out: Some(0.75), ..muted },
        },
        SpanKind::SceneBreak | SpanKind::FootnoteDef => muted,
        SpanKind::FootnoteRef => HighlightStyle { color: Some(theme.blue), ..Default::default() },
        SpanKind::BlockQuote => return None,
    })
}

/// Serif families to try for prose, in order. A setting replaces this in
/// milestone 7; `LONGHAND_PROSE_FONT` overrides it until then.
const PROSE_FONTS: &[&str] = &["Noto Serif", "Source Serif 4", "Literata", "Libertinus Serif", "Liberation Serif", "DejaVu Serif"];

/// The prose font: the first installed family from [`PROSE_FONTS`], else the UI font.
fn prose_font(cx: &App) -> SharedString {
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

impl Render for SceneEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().justify_center().child(
            div().h_full().w_full().max_w(px(MEASURE)).child(
                Editor::new(&self.state)
                    .appearance(false)
                    .bordered(false)
                    .h_full()
                    .px_6()
                    .py_4()
                    .font_family(prose_font(cx))
                    .text_size(px(PROSE_SIZE))
                    .line_height(relative(PROSE_LINE_HEIGHT)),
            ),
        )
    }
}
