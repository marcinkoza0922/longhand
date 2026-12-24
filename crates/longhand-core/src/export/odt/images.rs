//! Embedding manuscript images into ODT `Pictures/` entries and emitting
//! `<draw:frame><draw:image/>` markup.

use std::collections::BTreeMap;
use std::path::Path;

use crate::export::smf;
use crate::manuscript::Book;
use crate::media::{self, Target};

/// One prepared image stored under `Pictures/` inside the ODT zip.
pub(super) struct Picture {
    /// Archive path, e.g. `Pictures/img-1.png`.
    pub(super) href: String,
    pub(super) media_type: &'static str,
    pub(super) bytes: Vec<u8>,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) name: String,
}

/// Collect and transcode every referenced asset in `book` when embedding images.
pub(super) fn bundle(book: &Book) -> (Vec<Picture>, BTreeMap<String, usize>) {
    let mut pictures = Vec::new();
    let mut by_path = BTreeMap::new();
    for (path, asset) in &book.assets {
        let Ok(transcoded) =
            media::for_target(Path::new(path), &asset.bytes, asset.metrics.kind, Target::DocxOdt, None)
        else {
            continue;
        };
        let Ok(metrics) = media::probe_bytes(Path::new(path), &transcoded.bytes, Some(transcoded.kind)) else {
            continue;
        };
        let idx = pictures.len();
        let n = idx + 1;
        pictures.push(Picture {
            href: format!("Pictures/img-{n}.{}", transcoded.kind.extension()),
            media_type: transcoded.kind.mime(),
            bytes: transcoded.bytes,
            width: metrics.width,
            height: metrics.height,
            name: format!("img-{n}"),
        });
        by_path.insert(path.clone(), idx);
    }
    (pictures, by_path)
}

/// Build an ODF `<draw:frame>` element with width and height in inches.
pub(super) fn draw_frame(pic: &Picture, width_twips: i32, height_twips: i32, alt: &str) -> String {
    let w = smf::inches(width_twips);
    let h = smf::inches(height_twips);
    let mut out = format!(
        r#"<draw:frame draw:name="{}" text:anchor-type="as-char" svg:width="{w}" svg:height="{h}"><draw:image xlink:href="{}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/>"#,
        smf::escape(&pic.name),
        smf::escape(&pic.href),
    );
    if !alt.trim().is_empty() {
        out.push_str("<svg:title>");
        out.push_str(&smf::escape(alt.trim()));
        out.push_str("</svg:title>");
    }
    out.push_str("</draw:frame>");
    out
}
