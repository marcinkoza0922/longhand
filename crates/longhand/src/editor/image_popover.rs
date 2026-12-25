//! Popover state and save/replace logic for editing a manuscript image or
//! spread's role, alt text, caption, dimensions, fit, bleed, placement, spine
//! mode, and paired sides.

mod render;

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::markdown::images::{ImageSpan, ImageSpanKind, replace_image_edit};
use longhand_core::manuscript::{
    Block, Figure, FitMode, ImageAlign, Inline, InlineImage, Placement, PlateImage,
    SpreadSide, SpreadSpine,
};
use longhand_core::media;

use super::SceneEditor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Inline,
    Figure,
    Plate,
    PanoramicSpread,
    PairedSpread,
}

impl Role {
    fn from_kind(kind: &ImageSpanKind) -> Self {
        match kind {
            ImageSpanKind::Inline(_) => Self::Inline,
            ImageSpanKind::Figure(Figure::Block { .. }) => Self::Figure,
            ImageSpanKind::Figure(Figure::Plate { .. }) => Self::Plate,
            ImageSpanKind::Figure(Figure::PanoramicSpread { .. }) => Self::PanoramicSpread,
            ImageSpanKind::Figure(Figure::PairedSpread { .. }) => Self::PairedSpread,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Inline => "Inline",
            Self::Figure => "Figure",
            Self::Plate => "Plate",
            Self::PanoramicSpread => "Spread",
            Self::PairedSpread => "Paired",
        }
    }
}

pub(crate) struct ImagePopover {
    pub(super) range: std::ops::Range<usize>,
    was_block: bool,
    pub(super) role: Role,
    pub(super) path: String,
    pub(super) alt: Entity<InputState>,
    pub(super) caption: Entity<InputState>,
    pub(super) height_em: f32,
    pub(super) width_pct: u8,
    pub(super) align: ImageAlign,
    pub(super) fit: FitMode,
    pub(super) bleed: bool,
    pub(super) placement: Placement,
    pub(super) facing_opening: bool,
    pub(super) spine: SpreadSpine,
    pub(super) verso: SpreadSide,
    pub(super) recto: SpreadSide,
    pub(super) dimensions: Option<(u32, u32)>,
}

impl ImagePopover {
    pub(super) fn new(
        span: ImageSpan,
        root: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<SceneEditor>,
    ) -> Self {
        let was_block = span.kind.is_block();
        let role = Role::from_kind(&span.kind);
        let mut path = String::new();
        let mut alt_val = String::new();
        let mut cap_val = String::new();
        let mut height_em = 1.0f32;
        let mut width_pct = 100u8;
        let mut align = ImageAlign::Center;
        let mut fit = FitMode::Contain;
        let mut bleed = false;
        let mut placement = Placement::Float;
        let mut facing_opening = false;
        let mut spine = SpreadSpine::Edition;
        let mut verso = SpreadSide::Text(vec![Block::Paragraph(vec![Inline::Text(String::new())])]);
        let mut recto = SpreadSide::Text(vec![Block::Paragraph(vec![Inline::Text(String::new())])]);

        match span.kind {
            ImageSpanKind::Inline(img) => {
                path = img.path;
                alt_val = img.alt;
                height_em = img.height_em;
            }
            ImageSpanKind::Figure(Figure::Block {
                path: p,
                alt,
                caption,
                width_pct: w,
                align: a,
            }) => {
                path = p;
                alt_val = alt;
                cap_val = caption.unwrap_or_default();
                width_pct = w;
                align = a;
            }
            ImageSpanKind::Figure(Figure::Plate { image, placement: pl, facing_opening: fo }) => {
                path = image.path;
                alt_val = image.alt;
                cap_val = image.caption.unwrap_or_default();
                fit = image.fit;
                bleed = image.bleed;
                placement = pl;
                facing_opening = fo;
            }
            ImageSpanKind::Figure(Figure::PanoramicSpread { image, placement: pl, spine: sp }) => {
                path = image.path;
                alt_val = image.alt;
                cap_val = image.caption.unwrap_or_default();
                fit = image.fit;
                bleed = image.bleed;
                placement = pl;
                spine = sp;
            }
            ImageSpanKind::Figure(Figure::PairedSpread { verso: v, recto: r, placement: pl }) => {
                if let SpreadSide::Image(img) = &v {
                    path = img.path.clone();
                    alt_val = img.alt.clone();
                    cap_val = img.caption.clone().unwrap_or_default();
                    fit = img.fit;
                    bleed = img.bleed;
                } else if let SpreadSide::Image(img) = &r {
                    path = img.path.clone();
                    alt_val = img.alt.clone();
                    cap_val = img.caption.clone().unwrap_or_default();
                    fit = img.fit;
                    bleed = img.bleed;
                }
                verso = v;
                recto = r;
                placement = pl;
            }
        }

        let dimensions = root
            .as_deref()
            .and_then(|r| media::file_path(r, &path).ok())
            .and_then(|f| media::probe(&f).ok())
            .map(|m| (m.width, m.height));

        let alt = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Describe the image for readers")
                .default_value(alt_val)
        });
        let caption = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("None")
                .default_value(cap_val)
        });

        Self {
            range: span.range,
            was_block,
            role,
            path,
            alt,
            caption,
            height_em,
            width_pct,
            align,
            fit,
            bleed,
            placement,
            facing_opening,
            spine,
            verso,
            recto,
            dimensions,
        }
    }

    fn build_kind(&self, cx: &App) -> ImageSpanKind {
        let alt = self.alt.read(cx).value().trim().to_owned();
        let caption = Some(self.caption.read(cx).value().trim().to_owned()).filter(|c| !c.is_empty());
        let plate_image = || PlateImage {
            path: self.path.clone(),
            alt: alt.clone(),
            caption: caption.clone(),
            fit: self.fit,
            bleed: self.bleed,
        };
        match self.role {
            Role::Inline => ImageSpanKind::Inline(InlineImage {
                path: self.path.clone(),
                alt,
                height_em: self.height_em,
            }),
            Role::Figure => ImageSpanKind::Figure(Figure::Block {
                path: self.path.clone(),
                alt,
                caption,
                width_pct: self.width_pct,
                align: self.align,
            }),
            Role::Plate => ImageSpanKind::Figure(Figure::Plate {
                image: plate_image(),
                placement: self.placement,
                facing_opening: self.facing_opening,
            }),
            Role::PanoramicSpread => ImageSpanKind::Figure(Figure::PanoramicSpread {
                image: plate_image(),
                placement: self.placement,
                spine: self.spine,
            }),
            Role::PairedSpread => {
                let verso = match &self.verso {
                    SpreadSide::Image(_) => SpreadSide::Image(plate_image()),
                    SpreadSide::Text(b) => SpreadSide::Text(b.clone()),
                };
                let recto = match (&self.verso, &self.recto) {
                    (SpreadSide::Text(_), SpreadSide::Image(_)) => SpreadSide::Image(plate_image()),
                    (_, other) => other.clone(),
                };
                ImageSpanKind::Figure(Figure::PairedSpread {
                    verso,
                    recto,
                    placement: self.placement,
                })
            }
        }
    }

    pub(super) fn switch_role(&mut self, next: Role, cx: &App) {
        if self.role == next {
            return;
        }
        if next == Role::PairedSpread && !matches!(self.verso, SpreadSide::Image(_)) {
            let alt = self.alt.read(cx).value().trim().to_owned();
            let caption = Some(self.caption.read(cx).value().trim().to_owned()).filter(|c| !c.is_empty());
            self.verso = SpreadSide::Image(PlateImage {
                path: self.path.clone(),
                alt,
                caption,
                fit: self.fit,
                bleed: self.bleed,
            });
            if matches!(self.recto, SpreadSide::Text(ref b) if b.is_empty()) {
                self.recto = SpreadSide::Text(vec![Block::Paragraph(vec![Inline::Text(String::new())])]);
            }
        }
        self.role = next;
    }
}

pub(super) fn seg_btn(
    id: impl Into<SharedString>,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&mut SceneEditor, &mut Context<SceneEditor>) + 'static,
    cx: &mut Context<SceneEditor>,
) -> Button {
    Button::new(id.into())
        .xsmall()
        .when(active, |b| b.primary())
        .when(!active, |b| b.ghost())
        .selected(active)
        .label(label)
        .on_click(cx.listener(move |ed, _, _, cx| {
            on_click(ed, cx);
            cx.notify();
        }))
}

impl SceneEditor {
    /// Save the active image popover's edits as one atomic undo step and close it.
    pub(crate) fn save_image_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pop) = self.images.popover.take() else { return };
        let new_kind = pop.build_kind(cx);
        let edit = replace_image_edit(&self.text, pop.range, pop.was_block, &new_kind);
        self.apply(edit, window, cx);
    }

    pub(crate) fn close_image_popover(&mut self, cx: &mut Context<Self>) {
        if self.images.popover.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn replace_popover_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.images.root.clone() else { return };
        let rx = cx.prompt_for_paths(PathPromptOptions {
            directory: None,
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Replace image".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(src) = paths.into_iter().next() else { return };
            if !media::is_media(&src) {
                return;
            }
            let Ok(rel) = media::add_file(&root, &src) else { return };
            let dims = media::file_path(&root, &rel)
                .ok()
                .and_then(|f| media::probe(&f).ok())
                .map(|m| (m.width, m.height));
            cx.update(|_, cx| {
                this.update(cx, |ed, cx| {
                    if let Some(pop) = &mut ed.images.popover {
                        pop.path = rel.clone();
                        pop.dimensions = dims;
                    }
                    ed.images.invalidate(&rel);
                    ed.ensure_images_loaded(cx);
                    cx.notify();
                })
                .ok();
            })
            .ok();
        })
        .detach();
    }
}
