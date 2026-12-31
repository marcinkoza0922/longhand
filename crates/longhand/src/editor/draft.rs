//! Scene-only formatting commands, typography and personal display choices.

mod screen;
pub use screen::Screen;

use super::{SceneEditor, ProseKind, prose_font, prose_size};
use gpui_base::input::{LineHeight, ParagraphLayout, RichRun};
use gpui_kit::component::input::{InputContent, TextDecoration};
use gpui_kit::*;
use longhand_core::draft::{
    Properties, Styles,
    edit::{self, Change, Run},
};

actions!(
    scene_editor,
    [
        DraftFormat,
        ChooseStyle,
        FontFamily,
        FontSize,
        TextColor,
        HighlightColor,
        ParagraphIndents,
        LineSpacing,
        ParagraphSpacing,
        CreateStyle,
        ToggleUnderline,
        ToggleStrike,
        ToggleSmallCaps,
        AlignLeft,
        AlignCenter,
        AlignRight,
        Justify,
        BodyStyle,
        ClearFormatting,
        PastePlain
    ]
);

#[derive(Clone)]
pub struct StyleEdit {
    pub id: String,
    pub before: Option<longhand_core::draft::Style>,
    pub after: Option<longhand_core::draft::Style>,
}

impl StyleEdit {
    pub(super) fn replay(&self, undo: bool) -> Self {
        let mut edit = self.clone();
        if undo {
            std::mem::swap(&mut edit.before, &mut edit.after);
        }
        edit
    }
}
impl EventEmitter<StyleEdit> for SceneEditor {}

pub struct Request(pub &'static str);
impl EventEmitter<Request> for SceneEditor {}

pub fn face(p: &Properties, cx: &App) -> (SharedString, bool) {
    let Some(font) = p.get("font") else { return (prose_font(cx), false) };
    if font == crate::assets::BOOK_FONT {
        return (font.to_string().into(), false);
    }
    static FONTS: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
    let known = FONTS.get_or_init(|| cx.text_system().all_font_names().into_iter().collect());
    if known.contains(font) {
        (font.to_string().into(), false)
    } else {
        (crate::assets::BOOK_FONT.into(), true)
    }
}

pub fn color(v: &str, background: bool, cx: &App) -> Option<Hsla> {
    crate::theme::document::resolve(v, background, cx).map(crate::theme::hsla)
}

pub fn highlight(p: &Properties, cx: &App) -> HighlightStyle {
    use crate::theme::{document, hsla};
    let fill = p.get("highlight").unwrap_or_default();
    let background = document::resolve(fill, true, cx);
    let ink = p.get("color").and_then(|v| document::resolve(v, false, cx)).or_else(|| {
        longhand_core::color_palette::Slot::parse(fill)?;
        Some(document::automatic(document::current(cx).foreground, background?))
    });
    HighlightStyle {
        color: ink.map(hsla),
        background_color: background.map(hsla),
        font_style: p.on("italic").then_some(FontStyle::Italic),
        font_weight: p.on("bold").then_some(FontWeight::BOLD),
        underline: p.on("underline").then_some(UnderlineStyle { thickness: px(1.), color: None, wavy: false }),
        strikethrough: p.on("strike").then_some(StrikethroughStyle { thickness: px(1.), color: None }),
        ..Default::default()
    }
}

pub fn point(cx: &App) -> f32 {
    4. / 3. * crate::zoom::Zoom::get(cx).factor()
}

/// Character formatting chosen at an empty caret, held in memory until text
/// is inserted so empty `[]{.run ...}` markers don't split words or pollute
/// the file.
#[derive(Default)]
pub(super) struct PendingStyle {
    waiting: Option<(usize, Properties)>,
    apply: Option<(std::ops::Range<usize>, Properties)>,
}

impl SceneEditor {
    pub fn record_style_edit(&mut self, edit: StyleEdit, cx: &mut Context<Self>) {
        let step = self.state.update(cx, |state, _| state.push_undo_marker());
        self.style_history.insert(step, edit);
    }

    pub(crate) fn share_palette(&mut self, palette: Entity<crate::color_picker::Palette>, cx: &mut Context<Self>) {
        if self.palette.as_ref() != Some(&palette) {
            cx.observe(&palette, |_, _, cx| cx.notify()).detach();
            self.palette = Some(palette);
        }
    }

    pub fn set_styles(&mut self, styles: &Styles, cx: &mut Context<Self>) {
        if self.styles == *styles {
            return;
        }
        self.styles.clone_from(styles);
        self.resolved_runs.take();
        self.toolbar_state = None;
        if self.defer_sync {
            return;
        }
        self.restyle(cx);
        self.sync_spacing(cx);
        cx.notify();
    }

    fn runs(&self) -> &[Run] {
        self.resolved_runs.get_or_init(|| edit::runs_from_spans(&self.text, &self.styles, &self.spans, &self.concealed))
    }

    fn pending_at(&self, selection: &std::ops::Range<usize>) -> Option<&Properties> {
        let (at, props) = self.pending_style.waiting.as_ref()?;
        (selection.is_empty() && selection.start == *at).then_some(props)
    }

    fn samples(&self, cx: &App) -> std::borrow::Cow<'_, [Run]> {
        let selection = self.passage_range(cx);
        let base = edit::sample_runs(&self.text, selection.clone(), &self.styles, self.runs());
        let Some(pending) = self.pending_at(&selection) else { return base };
        let mut runs = base.into_owned();
        for r in &mut runs {
            r.direct.overlay(pending);
            if let Some(id) = pending.get("style")
                && let Some(style) = self.styles.get(id)
                && !style.paragraph
            {
                r.effective.overlay(&style.properties);
            }
            r.effective.overlay(pending);
            r.effective.remove("style");
        }
        std::borrow::Cow::Owned(runs)
    }

    fn defer_pending(
        &mut self,
        selection: &std::ops::Range<usize>,
        add: &Properties,
        cx: &mut Context<Self>,
    ) -> bool {
        if !selection.is_empty() || add.is_empty() {
            return false;
        }
        let inside_empty = longhand_core::draft::spans(&self.text).iter().any(|s| !s.paragraph && s.inner == *selection);
        if inside_empty {
            return false;
        }
        match &mut self.pending_style.waiting {
            Some((at, existing)) if *at == selection.start => existing.overlay(add),
            slot => *slot = Some((selection.start, add.clone())),
        }
        self.toolbar_state = None;
        Screen::remember(add, cx);
        cx.notify();
        true
    }

    pub(super) fn pending_style_edited(
        &mut self,
        range: &std::ops::Range<usize>,
        new_len: usize,
        inserted: &str,
        replay: bool,
    ) {
        let Some((at, props)) = self.pending_style.waiting.take() else { return };
        if !replay && range.is_empty() && range.start == at && new_len > 0 && !inserted.contains('\n') {
            self.pending_style.apply = Some((range.start..range.start + new_len, props));
        }
    }

    pub(super) fn has_pending_style(&self) -> bool {
        self.pending_style.waiting.is_some()
    }

    pub(super) fn pending_style_selection_changed(&mut self, text_unchanged: bool) {
        if !text_unchanged {
            return;
        }
        if let Some((at, _)) = &self.pending_style.waiting
            && (!self.selection.is_empty() || self.selection.start != *at)
        {
            self.pending_style.waiting = None;
        }
    }

    pub(super) fn apply_pending_style(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((range, props)) = self.pending_style.apply.take() else { return };
        let plan = edit::plan(&self.text, range, &Change::Character(props));
        if plan.edits.is_empty() {
            return;
        }
        self.edit_base = Some(self.text.clone());
        self.formatting = true;
        let end = plan.selection.end;
        self.state.update(cx, |state, cx| {
            state.set_tokens(InputContent::new(state.value()), cx).ok();
            state.replace_ranges(&plan.edits, window, cx);
            state.set_selected_range(end..end, cx);
        });
        self.text_changed(cx);
    }

    pub fn format_draft(&mut self, change: &Change, window: &mut Window, cx: &mut Context<Self>) {
        if self.block_suggesting(cx) { return; }
        let selection = self.passage_range(cx);
        if selection.is_empty() {
            match change {
                Change::Character(add) => {
                    if self.defer_pending(&selection, add, cx) {
                        return;
                    }
                }
                Change::Create { id, style } if !style.paragraph => {
                    let mut reference = Properties::default();
                    if reference.set("style", id) && self.defer_pending(&selection, &reference, cx) {
                        return;
                    }
                }
                Change::Both(add, para) => {
                    if para.is_empty() {
                        if self.defer_pending(&selection, add, cx) {
                            return;
                        }
                    } else if self.defer_pending(&selection, add, cx) {
                        self.apply_format_plan(&Change::Paragraph(para.clone()), window, cx);
                        if let Some((at, _)) = &mut self.pending_style.waiting {
                            *at = self.state.read(cx).selected_range().start;
                        }
                        return;
                    }
                }
                Change::Clear => {
                    if self.pending_style.waiting.take().is_some() {
                        self.toolbar_state = None;
                        cx.notify();
                    }
                }
                Change::Paragraph(_) | Change::Body | Change::Create { .. } => {}
            }
        } else {
            self.pending_style.waiting = None;
        }
        self.apply_format_plan(change, window, cx);
    }

    fn apply_format_plan(&mut self, change: &Change, window: &mut Window, cx: &mut Context<Self>) {
        let direction = self.formatting_direction(cx);
        let plan = edit::plan(&self.text, self.passage_range(cx), change);
        if plan.edits.is_empty() {
            return;
        }
        self.edit_base = Some(self.text.clone());
        self.formatting = true;
        self.state.update(cx, |state, cx| {
            // Empty content of the same length always accepts zero tokens.
            state.set_tokens(InputContent::new(state.value()), cx).ok();
            state.replace_ranges(&plan.edits, window, cx);
            state.set_selected_range(plan.selection, cx);
        });
        self.text_changed(cx);
        self.restore_formatting_direction(direction, cx);
        if let Change::Character(p) | Change::Both(p, _) = change {
            Screen::remember(p, cx);
        }
    }

    fn draft_action(&mut self, key: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let mut props = Properties::default();
        let change = match key {
            "clear" => Change::Clear,
            "body" => Change::Body,
            "left" | "center" | "right" | "justify" => {
                props.set("align", key);
                Change::Paragraph(props)
            }
            "underline" | "caps" | "strike" => {
                let set = self.samples(cx).iter().all(|r| r.effective.on(key));
                props.set(key, if set { "no" } else { "yes" });
                Change::Character(props)
            }
            "paste" => return self.paste_plain(window, cx),
            _ => return cx.emit(Request(key)),
        };
        self.format_draft(&change, window, cx);
    }

    pub(super) fn draft_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        if self.title.is_none() && !self.inline_boundaries {
            return root;
        }
        root.on_action(cx.listener(|this, _: &DraftFormat, w, cx| this.draft_action("character", w, cx)))
            .on_action(cx.listener(|this, _: &ChooseStyle, w, cx| this.draft_action("style", w, cx)))
            .on_action(cx.listener(|this, _: &FontFamily, w, cx| this.draft_action("font", w, cx)))
            .on_action(cx.listener(|this, _: &FontSize, w, cx| this.draft_action("size", w, cx)))
            .on_action(cx.listener(|this, _: &TextColor, w, cx| this.draft_action("color", w, cx)))
            .on_action(cx.listener(|this, _: &HighlightColor, w, cx| this.draft_action("highlight", w, cx)))
            .on_action(cx.listener(|this, _: &ParagraphIndents, w, cx| this.draft_action("first", w, cx)))
            .on_action(cx.listener(|this, _: &LineSpacing, w, cx| this.draft_action("line", w, cx)))
            .on_action(cx.listener(|this, _: &ParagraphSpacing, w, cx| this.draft_action("above", w, cx)))
            .on_action(cx.listener(|this, _: &CreateStyle, w, cx| this.draft_action("name", w, cx)))
            .on_action(cx.listener(|this, _: &ToggleUnderline, w, cx| this.draft_action("underline", w, cx)))
            .on_action(cx.listener(|this, _: &ToggleStrike, w, cx| this.draft_action("strike", w, cx)))
            .on_action(cx.listener(|this, _: &ToggleSmallCaps, w, cx| this.draft_action("caps", w, cx)))
            .on_action(cx.listener(|this, _: &AlignLeft, w, cx| this.draft_action("left", w, cx)))
            .on_action(cx.listener(|this, _: &AlignCenter, w, cx| this.draft_action("center", w, cx)))
            .on_action(cx.listener(|this, _: &AlignRight, w, cx| this.draft_action("right", w, cx)))
            .on_action(cx.listener(|this, _: &Justify, w, cx| this.draft_action("justify", w, cx)))
            .on_action(cx.listener(|this, _: &BodyStyle, w, cx| this.draft_action("body", w, cx)))
            .on_action(cx.listener(|this, _: &ClearFormatting, w, cx| this.draft_action("clear", w, cx)))
            .on_action(cx.listener(|this, _: &PastePlain, w, cx| this.draft_action("paste", w, cx)))
    }

    pub(super) fn draft_runs(&self) -> Vec<&Run> {
        if self.kind == ProseKind::PlainText || (self.styles.is_empty() && !self.text.contains("]{.")) {
            return Vec::new();
        }
        self.runs().iter().filter(|r| !r.effective.is_empty()).collect()
    }

    pub(super) fn draft_decorations(&self, cx: &App) -> Vec<TextDecoration> {
        self.draft_runs().iter().map(|r| TextDecoration::new(r.range.clone(), highlight(&r.effective, cx))).collect()
    }

    pub(super) fn typography(&mut self, heights: &mut Vec<LineHeight>, cx: &mut Context<Self>) {
        let mut rich = Vec::new();
        let (base, spacing) = prose_size(cx);
        self.draft_size = (base, spacing.to_bits(), prose_font(cx));
        let runs = self.draft_runs();
        if !runs.is_empty() {
            let mut faces = std::collections::BTreeMap::new();
            let mut offset = 0;
            let mut gaps = std::collections::BTreeMap::<usize, f32>::new();
            let leading = f32::from(base) * spacing;
            for (line, text) in self.text.split_inclusive('\n').enumerate() {
                let start = offset;
                offset += text.len();
                let mut height = 0_f32;
                let first = runs.partition_point(|r| r.range.end <= start);
                for (i, r) in runs.iter().skip(first).take_while(|r| r.range.start < offset).enumerate() {
                    if i == 0 {
                        for (at, key) in [(line.checked_sub(1), "above"), (Some(line + 1), "below")] {
                            if let (Some(at), Some(n)) = (at, r.effective.number(key)) {
                                *gaps.entry(at).or_default() += n * point(cx) / leading;
                            }
                        }
                    }
                    let p = &r.effective;
                    let pt = |key| px(p.number(key).unwrap_or_default() * point(cx));
                    let size = p.number("size").map_or(base, |v| px(v * point(cx)));
                    height = height.max(
                        f32::from(size.max(base)) * p.number("line").unwrap_or(spacing) / (f32::from(base) * spacing),
                    );
                    let family = faces.entry(p.get("font")).or_insert_with(|| face(p, cx).0);
                    let mut font = font(family.clone());
                    if p.on("bold") {
                        font.weight = FontWeight::BOLD;
                    }
                    if p.on("italic") {
                        font.style = FontStyle::Italic;
                    }
                    if p.on("caps") {
                        font.features = FontFeatures(std::sync::Arc::new(vec![("smcp".into(), 1)]));
                    }
                    let para = ParagraphLayout {
                        left: pt("left"),
                        right: pt("right"),
                        first: pt("first"),
                        align: p.get("align").unwrap_or("left").to_owned().into(),
                    };
                    rich.push(RichRun {
                        range: r.range.start.max(start)..r.range.end.min(offset),
                        font,
                        size,
                        paragraph: para,
                    });
                }
                if height > 0. {
                    heights.push(LineHeight::new(line, height));
                }
            }
            // Only blank separator rows receive paragraph spacing.
            for (line, text) in self.text.split('\n').enumerate() {
                if !text.trim().is_empty() {
                    continue;
                }
                let Some(&extra) = gaps.get(&line) else { continue };
                if let Some(h) = heights.iter_mut().find(|h| h.line() == line) {
                    *h = LineHeight::new(line, h.height() + extra);
                } else {
                    heights.push(LineHeight::new(line, 1. + extra));
                }
            }
            heights.sort_by_key(LineHeight::line);
        }
        self.state.update(cx, |state, cx| state.set_rich_runs(rich, cx));
    }
}

/// The same selection summary drives the toolbar and the custom value dialogs.
#[derive(Default)]
pub(crate) struct Current {
    pub values: std::collections::BTreeMap<&'static str, String>,
    pub style: String,
    pub paragraph: Option<String>,
    pub character: Option<String>,
}

impl Current {
    pub fn value(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or_default()
    }
}

impl SceneEditor {
    pub(crate) fn first_colors(&self, cx: &App) -> (Option<longhand_theme::Color>, Option<longhand_theme::Color>) {
        let samples = self.samples(cx);
        let color = |key| crate::theme::document::resolve(samples.first()?.effective.get(key)?, key == "highlight", cx);
        (color("color"), color("highlight"))
    }

    pub fn current_format(&self, cx: &App) -> Current {
        use longhand_core::draft::{CHARACTER, PARAGRAPH};
        let samples = self.samples(cx);
        let Some(first) = samples.first() else { return Current::default() };
        let mut current = Current::default();
        for &key in CHARACTER.iter().chain(PARAGRAPH) {
            let value = first.effective.get(key);
            let mixed = samples.iter().any(|r| r.effective.get(key) != value);
            current.values.insert(key, if mixed { "Mixed".into() } else { value.unwrap_or("").to_owned() });
        }
        fn paragraph(r: &Run) -> &str { r.paragraph.get("style").unwrap_or("body") }
        let id = paragraph(first);
        let character = first.direct.get("style");
        let same_para = samples.iter().all(|r| paragraph(r) == id);
        let same_run = samples.iter().all(|r| r.direct.get("style") == character);
        current.style = if same_para && same_run {
            let mut name = self.styles.get(id).map_or_else(|| "Body".into(), |s| s.name.clone());
            if let Some(style) = character.and_then(|id| self.styles.get(id)) {
                name.push_str(&format!(" · {}", style.name));
            }
            name
        } else {
            "Mixed styles".into()
        };
        current.paragraph = same_para.then(|| id.to_owned());
        current.character = character.filter(|_| same_run).map(str::to_owned);
        current
    }
}

pub fn style_change(id: &str, paragraph: bool) -> Change {
    let mut props = Properties::default();
    props.set("style", id);
    if id == "body" {
        Change::Body
    } else if paragraph {
        Change::Paragraph(props)
    } else {
        Change::Character(props)
    }
}
