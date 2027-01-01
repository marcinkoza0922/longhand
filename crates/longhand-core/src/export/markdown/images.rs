//! Pandoc-compatible Markdown formatting for inline images, block figures,
//! full-page plates, panoramic spreads and paired spreads, plus copying
//! referenced `media/` assets beside an exported `.md` file.

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;

use crate::manuscript::parse::images::{escape_alt, format_attr_value};
use crate::manuscript::{
    Block, Book, Figure, FitMode, ImageAlign, InlineImage, Placement, PlateImage, SpineMode, SpreadSide, SpreadSpine,
};
use crate::{Error, Result};

fn push_attr_block(out: &mut String, attrs: &[String]) {
    if !attrs.is_empty() {
        out.push('{');
        out.push_str(&attrs.join(" "));
        out.push('}');
    }
}

fn push_plate_attrs(attrs: &mut Vec<String>, img: &PlateImage) {
    if img.fit == FitMode::Cover {
        attrs.push("fit=cover".to_owned());
    }
    if img.bleed {
        attrs.push("bleed=yes".to_owned());
    }
    if let Some(cap) = img.caption.as_deref().filter(|c| !c.is_empty()) {
        attrs.push(format!("caption={}", format_attr_value(cap)));
    }
}

fn format_em(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_owned()
}

pub(super) fn inline_image(img: &InlineImage) -> String {
    let mut out = format!("![{}]({})", escape_alt(&img.alt), img.path);
    if (img.height_em - 1.0).abs() > f32::EPSILON {
        write!(out, "{{height={}em}}", format_em(img.height_em.clamp(0.5, 4.0))).ok();
    }
    out
}

pub(super) fn figure(fig: &Figure, render_blocks: impl Fn(&[Block]) -> String) -> String {
    match fig {
        Figure::Block { path, alt, caption, width_pct, align } => {
            let mut out = format!("![{}]({})", escape_alt(alt), path);
            let mut attrs = Vec::new();
            let w = (*width_pct).clamp(10, 100);
            if w != 100 {
                attrs.push(format!("width={w}%"));
            }
            match align {
                ImageAlign::Left => attrs.push("align=left".to_owned()),
                ImageAlign::Center => {}
                ImageAlign::Right => attrs.push("align=right".to_owned()),
            }
            if let Some(cap) = caption.as_deref().filter(|c| !c.is_empty()) {
                attrs.push(format!("caption={}", format_attr_value(cap)));
            }
            push_attr_block(&mut out, &attrs);
            out
        }
        Figure::Plate { image, placement, facing_opening } => {
            let mut out = format!("![{}]({})", escape_alt(&image.alt), image.path);
            let mut attrs = vec![".plate".to_owned()];
            push_plate_attrs(&mut attrs, image);
            if *placement == Placement::Break {
                attrs.push("placement=break".to_owned());
            }
            if *facing_opening {
                attrs.push("facing=opening".to_owned());
            }
            push_attr_block(&mut out, &attrs);
            out
        }
        Figure::PanoramicSpread { image, placement, spine } => {
            let mut out = format!("![{}]({})", escape_alt(&image.alt), image.path);
            let mut attrs = vec![".spread".to_owned()];
            push_plate_attrs(&mut attrs, image);
            if *placement == Placement::Break {
                attrs.push("placement=break".to_owned());
            }
            match spine {
                SpreadSpine::Edition => {}
                SpreadSpine::Override(SpineMode::Continuous) => attrs.push("spine=continuous".to_owned()),
                SpreadSpine::Override(SpineMode::Gutter) => attrs.push("spine=gutter".to_owned()),
                SpreadSpine::Override(SpineMode::Overlap) => attrs.push("spine=overlap".to_owned()),
            }
            push_attr_block(&mut out, &attrs);
            out
        }
        Figure::PairedSpread { verso, recto, placement } => {
            let mut out = String::from("::: spread");
            if *placement == Placement::Break {
                out.push_str(" {placement=break}");
            }
            out.push('\n');
            out.push_str(&format_side(verso, "left", &render_blocks));
            out.push_str("\n\n");
            out.push_str(&format_side(recto, "right", &render_blocks));
            out.push_str("\n:::");
            out
        }
    }
}

fn format_side(side: &SpreadSide, label: &str, render_blocks: impl Fn(&[Block]) -> String) -> String {
    match side {
        SpreadSide::Image(img) => {
            let mut out = format!("![{}]({})", escape_alt(&img.alt), img.path);
            let mut attrs = Vec::new();
            push_plate_attrs(&mut attrs, img);
            push_attr_block(&mut out, &attrs);
            out
        }
        // One side can hold several blocks (docs/spec/interchange.md#io-018).
        SpreadSide::Text(blocks) => format!("::: {label}\n{}\n:::", render_blocks(blocks)),
    }
}

/// The save dialog covers only the Markdown file. Reuse identical images
/// (including the project's originals), never replace other files and stage
/// every new image before publishing any (docs/spec/interchange.md#io-021).
pub(crate) fn copy_media_beside(book: &Book, target_md: &Path) -> Result<()> {
    if let Some(path) = book.missing_assets.first() {
        return Err(Error::Invalid(format!("Restore the missing or unreadable image “{path}” before exporting.")));
    }
    if book.assets.is_empty() {
        return Ok(());
    }
    let parent = target_md.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let mut pending = Vec::new();
    for (rel, asset) in &book.assets {
        if !crate::media::valid_path(rel) {
            return Err(Error::Invalid(format!("Invalid image path “{rel}”.")));
        }
        let dest = crate::fsutil::optional_path(parent, rel)?;
        match fs::read(&dest) {
            Ok(bytes) if bytes == asset.bytes => continue,
            Ok(_) => return Err(Error::Invalid(format!(
                "A different file already exists at “{rel}”. Choose another folder for the export."
            ))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(&dest, e)),
        }
        let dir = dest.parent().expect("a validated media path has a parent");
        fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        let mut staged = tempfile::NamedTempFile::new_in(dir).map_err(|e| Error::io(dir, e))?;
        staged.write_all(&asset.bytes).and_then(|()| staged.as_file().sync_all()).map_err(|e| Error::io(&dest, e))?;
        pending.push((staged, dest));
    }
    for (staged, dest) in pending {
        staged.persist_noclobber(&dest).map_err(|e| Error::io(dest, e.error))?;
    }
    Ok(())
}
