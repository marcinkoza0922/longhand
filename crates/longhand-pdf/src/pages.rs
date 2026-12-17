//! Navigation and page furniture from the laid-out document. Markers
//! in the Typst template have no size and add no visible PDF text.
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

pub(super) fn describe(document: &PagedDocument) -> (Vec<PageInfo>, Vec<usize>) {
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
    let inspector = document.introspector();
    for item in inspector.elements().query_labelled() {
        let Some(label) = item.label() else { continue };
        let Some(pos) = item.location().and_then(|l| inspector.position(l)) else { continue };
        let index = pos.page.get() - 1;
        let Some(info) = pages.get_mut(index) else { continue };
        match label.resolve().as_str() {
            "lh-opening" => chapters.push(index),
            "lh-head" => info.header = true,
            "lh-folio" => info.folio = document.pages().get(index).map(|p| p.number),
            _ => {}
        }
    }
    (pages, chapters)
}
