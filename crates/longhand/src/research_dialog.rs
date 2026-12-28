//! The image dialog (`docs/design/version-control/milestone-9.md#adding-images`):
//! two separate questions, the format and the resolution, for the images
//! being added to `research/` (or one held-back image being shrunk), with
//! each image's size before and after.
//!
//! The sizes after are exact: each image is converted in the background
//! with the current choices, and its line says "…" until that is done. The
//! conversions are kept, so adding uses them rather than converting again.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom;
use longhand_core::research::{self, Choice, Converted, Format, ImageInfo, ImageSettings};

/// The format answers, in the order shown.
const FORMATS: [(Format, &str); 3] =
    [(Format::Keep, "Keep as is"), (Format::Webp, "WebP (smaller, keeps transparency)"), (Format::Jpeg, "JPEG")];

/// The resolution answers, in the order shown: `None` keeps it.
const SIZES: [Option<u32>; 4] = [None, Some(2560), Some(1920), Some(1280)];

/// One image in the dialog.
struct ImageRow {
    path: PathBuf,
    name: String,
    /// `None` while reading it.
    info: Option<Result<ImageInfo, String>>,
    /// The conversion for `choice` when it was made.
    converted: Option<(Choice, Result<Arc<Converted>, String>)>,
    _task: Option<Task<()>>,
}

/// What the dialog's OK hands back.
pub struct ImageChoice {
    pub choice: Choice,
    pub quality: u8,
    /// Each image, with its conversion if one was made for `choice`.
    pub images: Vec<(PathBuf, Option<Arc<Converted>>)>,
    /// Save this answer as the default: the format, the resolution.
    pub remember_format: bool,
    pub remember_size: bool,
}

pub struct ResearchDialog {
    rows: Vec<ImageRow>,
    format: Format,
    max_edge: Option<u32>,
    quality: u8,
    /// The questions asked: settings that answer one leave only the other.
    ask_format: bool,
    ask_size: bool,
    remember_format: bool,
    remember_size: bool,
    /// Shrinking a file already in the project rather than adding.
    shrink: bool,
    focus: FocusHandle,
}

impl ResearchDialog {
    pub fn new(paths: Vec<PathBuf>, settings: &ImageSettings, shrink: bool, cx: &mut Context<Self>) -> Self {
        let rows = paths
            .into_iter()
            .map(|path| {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ImageRow { path, name, info: None, converted: None, _task: None }
            })
            .collect();
        let format = settings.convert.answer();
        let size = settings.downscale.answer();
        // Shrinking asks both, whatever the defaults: that's the point.
        let mut this = Self {
            rows,
            format: format.unwrap_or(if shrink { Format::Webp } else { Format::Keep }),
            max_edge: size.unwrap_or(if shrink { Some(1920) } else { None }),
            quality: settings.quality,
            ask_format: shrink || format.is_none(),
            ask_size: shrink || size.is_none(),
            remember_format: false,
            remember_size: false,
            shrink,
            focus: cx.focus_handle(),
        };
        this.convert_all(cx);
        this
    }

    fn choice(&self) -> Choice {
        Choice { format: self.format, max_edge: self.max_edge }
    }

    /// Convert every image with the current choices, in the background.
    fn convert_all(&mut self, cx: &mut Context<Self>) {
        let choice = self.choice();
        let quality = self.quality;
        for ix in 0..self.rows.len() {
            let Some(row) = self.rows.get_mut(ix) else { continue };
            if row.converted.as_ref().is_some_and(|(c, _)| *c == choice) {
                continue;
            }
            row.converted = None;
            let path = row.path.clone();
            let read_info = row.info.is_none();
            let task = cx.background_spawn(async move {
                let info = read_info.then(|| research::probe(&path).map_err(|e| e.to_string()));
                let converted = research::convert(&path, &choice, quality).map(Arc::new).map_err(|e| e.to_string());
                (info, converted)
            });
            row._task = Some(cx.spawn(async move |this, cx| {
                let (info, converted) = task.await;
                this.update(cx, |this, cx| {
                    if let Some(row) = this.rows.get_mut(ix) {
                        if let Some(info) = info {
                            row.info = Some(info);
                        }
                        if this.format == choice.format && this.max_edge == choice.max_edge {
                            row.converted = Some((choice, converted));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }));
        }
    }

    fn set_choice(&mut self, format: Format, max_edge: Option<u32>, cx: &mut Context<Self>) {
        if (format, max_edge) != (self.format, self.max_edge) {
            self.format = format;
            self.max_edge = max_edge;
            self.convert_all(cx);
            cx.notify();
        }
    }

    pub fn result(&self) -> ImageChoice {
        let choice = self.choice();
        let images = self
            .rows
            .iter()
            .map(|row| {
                let converted = match &row.converted {
                    Some((c, Ok(converted))) if *c == choice => Some(converted.clone()),
                    Some(_) | None => None,
                };
                (row.path.clone(), converted)
            })
            .collect();
        ImageChoice {
            choice,
            quality: self.quality,
            images,
            remember_format: self.ask_format && self.remember_format && !self.shrink,
            remember_size: self.ask_size && self.remember_size && !self.shrink,
        }
    }

    fn render_row(&self, row: &ImageRow, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let (muted, warning, danger) = (theme.muted_foreground, theme.warning, theme.danger);
        let before = match &row.info {
            None => "…".to_owned(),
            Some(Err(e)) => return div().text_sm().text_color(danger).child(format!("{}: {e}", row.name)).into_any_element(),
            Some(Ok(info)) => format!("{}×{}, {}", info.width, info.height, size_label(info.bytes)),
        };
        let after = match &row.converted {
            None => "…".to_owned(),
            Some((_, Err(e))) => format!("can't convert: {e}"),
            Some((_, Ok(c))) => {
                let format = match self.format {
                    Format::Keep => String::new(),
                    Format::Webp | Format::Jpeg => format!("{} ", c.extension.to_uppercase()),
                };
                format!("{format}{}×{}, {}", c.width, c.height, size_label(u64::lossy_from(c.bytes.len())))
            }
        };
        let note = match &row.info {
            Some(Ok(info)) if info.animated => Some("Animated: kept as it is.".to_owned()),
            Some(Ok(info)) if info.has_alpha && self.format == Format::Jpeg => {
                Some("Has transparency: JPEG fills it with white. WebP keeps it.".to_owned())
            }
            Some(_) | None => None,
        };
        v_flex()
            .child(
                h_flex()
                    .gap_1()
                    .text_sm()
                    .child(div().font_family(theme.mono_font_family.clone()).child(row.name.clone()))
                    .child(div().text_color(muted).child(format!("{before} → {after}"))),
            )
            .children(note.map(|n| div().text_xs().text_color(warning).child(n)))
            .into_any_element()
    }
}

/// `24 MB`, `380 KB`, `912 bytes`.
pub fn size_label(bytes: u64) -> String {
    let kb = f64::lossy_from(bytes) / 1024.;
    if kb < 1. {
        format!("{bytes} bytes")
    } else if kb < 1024. {
        format!("{kb:.0} KB")
    } else {
        format!("{:.1} MB", kb / 1024.)
    }
}

impl Focusable for ResearchDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ResearchDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let heading = |text: &'static str| div().text_xs().font_semibold().text_color(muted).child(text.to_uppercase());
        let max_edge = self.max_edge;
        let format_question = self.ask_format.then(|| {
            let selected = FORMATS.iter().position(|(f, _)| *f == self.format);
            v_flex()
                .gap_1p5()
                .child(heading("Format"))
                .child(
                    RadioGroup::vertical("image-format")
                        .selected_index(selected)
                        .children(FORMATS.iter().map(|(f, label)| Radio::new(SharedString::from(format!("format-{f:?}"))).label(*label)))
                        .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                            if let Some((format, _)) = FORMATS.get(*ix) {
                                this.set_choice(*format, max_edge, cx);
                            }
                        })),
                )
                .when(!self.shrink, |this| {
                    this.child(Checkbox::new("remember-format").label("Don't ask again").checked(self.remember_format).on_click(
                        cx.listener(|this, checked: &bool, _, cx| {
                            this.remember_format = *checked;
                            cx.notify();
                        }),
                    ))
                })
        });
        let format = self.format;
        let size_question = self.ask_size.then(|| {
            let selected = SIZES.iter().position(|s| *s == self.max_edge);
            v_flex()
                .gap_1p5()
                .child(heading("Resolution"))
                .child(
                    RadioGroup::vertical("image-size")
                        .selected_index(selected)
                        .children(SIZES.iter().map(|size| {
                            let label = match size {
                                None => "Keep as is".to_owned(),
                                Some(px) => format!("At most {px} px on the long edge"),
                            };
                            Radio::new(SharedString::from(format!("size-{}", size.unwrap_or(0)))).label(label)
                        }))
                        .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                            if let Some(size) = SIZES.get(*ix) {
                                this.set_choice(format, *size, cx);
                            }
                        })),
                )
                .when(!self.shrink, |this| {
                    this.child(Checkbox::new("remember-size").label("Don't ask again").checked(self.remember_size).on_click(
                        cx.listener(|this, checked: &bool, _, cx| {
                            this.remember_size = *checked;
                            cx.notify();
                        }),
                    ))
                })
        });
        let rows: Vec<AnyElement> = self.rows.iter().map(|row| self.render_row(row, cx)).collect();
        let note = if self.shrink {
            "The project's copy is replaced by the smaller one. Images are never made larger."
        } else {
            "Only the project's copy is changed; the original stays as it is. Images are never made larger."
        };
        v_flex()
            .id("research-dialog")
            .track_focus(&self.focus)
            .gap_4()
            .child(h_flex().items_start().gap_6().children(format_question).children(size_question))
            .child(v_flex().gap_1().children(rows))
            .child(div().text_xs().text_color(muted).child(note))
    }
}
