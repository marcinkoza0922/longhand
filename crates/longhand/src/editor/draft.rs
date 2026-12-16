//! Scene-only formatting commands, typography and personal display choices.

use super::{SceneEditor, ViewMode, prose_font, prose_size};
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
        ThemeColors,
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

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Screen {
    pub theme: bool,
    pub fonts: Vec<String>,
    pub colors: Vec<String>,
}
impl Global for Screen {}

impl Screen {
    pub fn current(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }

    pub fn remember(p: &Properties, cx: &mut App) {
        let mut screen = Self::current(cx);
        for key in ["font", "color", "highlight"] {
            let Some(v) = p.get(key).filter(|v| *v != "auto") else { continue };
            let recent = if key == "font" { &mut screen.fonts } else { &mut screen.colors };
            recent.retain(|s| s != v);
            recent.insert(0, v.into());
            recent.truncate(5);
        }
        cx.set_global(screen);
    }
}

pub fn face(p: &Properties, cx: &App) -> (SharedString, bool) {
    let Some(font) = p.get("font") else { return (prose_font(cx), false) };
    if font == crate::assets::BOOK_FONT || cx.text_system().all_font_names().iter().any(|f| f == font) {
        (font.to_string().into(), false)
    } else {
        (crate::assets::BOOK_FONT.into(), true)
    }
}

pub fn color(v: &str) -> Option<Hsla> {
    u32::from_str_radix(v.strip_prefix('#')?, 16).ok().map(|v| rgb(v).into())
}

pub fn highlight(p: &Properties, cx: &App) -> HighlightStyle {
    let theme = cx.try_global::<Screen>().is_some_and(|s| s.theme);
    let ink = |k| if theme { None } else { p.ink(k).and_then(color) };
    HighlightStyle {
        color: ink("color"),
        background_color: ink("highlight"),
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

impl SceneEditor {
    pub fn record_style_edit(&mut self, edit: StyleEdit, cx: &mut Context<Self>) {
        let step = self.state.update(cx, |state, _| state.push_undo_marker());
        self.style_history.insert(step, edit);
    }

    pub fn set_styles(&mut self, styles: &Styles, cx: &mut Context<Self>) {
        self.styles.clone_from(styles);
        self.restyle(cx);
        self.sync_spacing(cx);
        cx.notify();
    }

    pub fn samples(&self, cx: &App) -> Vec<Run> {
        edit::sample(&self.text, self.state.read(cx).selected_range(), &self.styles)
    }

    pub fn format_draft(&mut self, change: &Change, window: &mut Window, cx: &mut Context<Self>) {
        let plan = edit::plan(&self.text, self.state.read(cx).selected_range(), change);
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
        self.revealed = None;
        self.text_changed(cx);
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
        if self.title.is_none() {
            return root;
        }
        root.on_action(cx.listener(|this, _: &DraftFormat, w, cx| this.draft_action("font", w, cx)))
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
            .on_action(cx.listener(|this, _: &ThemeColors, w, cx| this.draft_action("theme", w, cx)))
            .on_action(cx.listener(|this, _: &PastePlain, w, cx| this.draft_action("paste", w, cx)))
    }

    pub(super) fn draft_runs(&self) -> Vec<Run> {
        if self.view == ViewMode::Source || (self.styles.is_empty() && !self.text.contains("]{.")) {
            return Vec::new();
        }
        edit::runs(&self.text, &self.styles).into_iter().filter(|r| !r.effective.is_empty()).collect()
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
