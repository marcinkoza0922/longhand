//! Navigation, page furniture and spread diagnostics from the laid-out
//! document. Markers in the Typst template have no size and add no visible
//! PDF text.
use std::collections::BTreeMap;

use typst::foundations::Value;
use typst::introspection::MetadataElem;
use typst::layout::{Frame, FrameItem};
use typst_layout::PagedDocument;

#[derive(Debug)]
pub struct PageInfo {
    pub width_pt: f64,
    pub height_pt: f64,
    pub blank: bool,
    pub header: bool,
    pub folio: Option<u64>,
}

fn has_text(frame: &Frame) -> bool {
    frame.items().any(|(_, item)| match item {
        FrameItem::Group(g) => has_text(&g.frame),
        FrameItem::Text(t) => !t.text.trim().is_empty(),
        FrameItem::Shape(..) | FrameItem::Image(..) => true,
        FrameItem::Link(..) | FrameItem::Tag(..) => false,
    })
}

fn metadata_str(item: &typst::foundations::Content) -> Option<String> {
    let elem = item.to_packed::<MetadataElem>()?;
    if let Value::Str(s) = &elem.value { Some(s.to_string()) } else { None }
}

pub(super) fn describe(document: &PagedDocument) -> (Vec<PageInfo>, Vec<usize>, Vec<String>) {
    let mut pages: Vec<_> = document
        .pages()
        .iter()
        .map(|p| PageInfo {
            width_pt: p.frame.width().to_pt(),
            height_pt: p.frame.height().to_pt(),
            blank: !has_text(&p.frame),
            header: false,
            folio: None,
        })
        .collect();
    let mut chapters = vec![];
    let mut setups = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut paired_starts: BTreeMap<String, usize> = BTreeMap::new();
    let mut paired_mids: BTreeMap<String, usize> = BTreeMap::new();
    let mut paired_ends: BTreeMap<String, usize> = BTreeMap::new();
    let inspector = document.introspector();
    for item in inspector.elements().query_labelled() {
        let Some(label) = item.label() else { continue };
        let Some(pos) = item.location().and_then(|l| inspector.position(l)) else { continue };
        let index = pos.page.get() - 1;
        let Some(info) = pages.get_mut(index) else { continue };
        match label.resolve().as_str() {
            "lh-setup" => {
                if let Some(id) = metadata_str(&item) {
                    setups.insert(id, pos.page.get());
                }
            }
            "lh-reveal" => {
                if let Some(id) = metadata_str(&item)
                    && let Some(setup) = setups.get(&id)
                    && pos.page.get() / 2 <= setup / 2
                {
                    warnings.push(format!("“{id}” opens on the same spread as the preceding text. Check its opening and image placement."));
                }
            }
            "lh-opening" => chapters.push(index),
            "lh-head" => info.header = true,
            "lh-folio" => info.folio = document.pages().get(index).map(|p| p.number),
            "lh-paired-start" => {
                if let Some(id) = metadata_str(&item) {
                    paired_starts.insert(id, pos.page.get());
                }
            }
            "lh-paired-mid" => {
                if let Some(id) = metadata_str(&item) {
                    paired_mids.insert(id, pos.page.get());
                }
            }
            "lh-paired-end" => {
                if let Some(id) = metadata_str(&item) {
                    paired_ends.insert(id, pos.page.get());
                }
            }
            _ => {}
        }
    }
    for (id, start) in &paired_starts {
        let mid = paired_mids.get(id).copied();
        let end = paired_ends.get(id).copied();
        if let Some(m) = mid
            && m != start + 1
        {
            warnings.push("Left side of paired spread overflows one page.".to_owned());
        }
        if let (Some(m), Some(e)) = (mid, end)
            && e != m
        {
            warnings.push("Right side of paired spread overflows one page.".to_owned());
        }
    }
    (pages, chapters, warnings)
}
