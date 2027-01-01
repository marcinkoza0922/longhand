//! Reading copies and named print editions share the page template.
//! Controls produce only lengths, booleans, fixed keywords and quoted text.

use longhand_core::manuscript::{Block, Figure, Inline, Item, PlateImage};
use longhand_core::project::edition::{Edition, Folios, Matter, Restart};
use unicode_segmentation::UnicodeSegmentation as _;

use super::images::PageGeometry;
use super::{Writer, lit};
use crate::Trim;

impl Writer<'_> {
    pub(super) fn face<'a>(&mut self, requested: &'a str) -> &'a str {
        if crate::world::available(requested) {
            requested
        } else {
            self.missing.insert(requested.to_owned());
            "Libertinus Serif"
        }
    }

    pub(super) fn book_layout(&mut self, e: &Edition, trim: Option<Trim>) {
        self.drop_cap = e.drop_cap;
        let (trim_w, trim_h) = match trim {
            Some(Trim::A5) => (148.0 / 25.4, 210.0 / 25.4),
            Some(Trim::Digest) | None => (e.width, e.height),
        };
        let bleed = e.bleed.clamp(0.0, 0.5);
        self.edition_name = e.name.clone();
        self.geo = PageGeometry {
            trim_w,
            trim_h,
            bleed,
            gutter: e.gutter,
            inside: e.inside,
            outside: e.outside,
            top: e.top,
            bottom: e.bottom,
            facing: e.facing,
            recto: e.recto,
            spread_spine: e.spread_spine,
        };
        self.line("// Longhand: book layout");
        let face = self.face(e.font.trim());
        self.common(face, &format!("{}pt", e.points), true);
        let size = match trim {
            Some(Trim::A5) if bleed == 0.0 => "paper: \"a5\"".into(),
            _ => format!("width: {}in, height: {}in", trim_w + bleed, trim_h + 2.0 * bleed),
        };
        let (inner, outer) = if e.facing { ("inside", "outside") } else { ("left", "right") };
        self.line(&format!(
            "#set page({size}, margin: ({inner}: {}in, {outer}: {}in, top: {}in, bottom: {}in), \
             header-ascent: 40%, footer-descent: 40%)",
            e.inside + e.gutter,
            e.outside + bleed,
            e.top + bleed,
            e.bottom + bleed
        ));
        self.line(&format!(
            "#set par(justify: true, leading: {}em, spacing: {}em, first-line-indent: (amount: 1.3em, all: {}))",
            e.leading, e.leading, e.indent_first
        ));
        let cost = |prevent| if prevent { 100 } else { 0 };
        self.line(&format!(
            "#set text(costs: (widow: {}%, orphan: {}%))",
            cost(e.prevent_widows),
            cost(e.prevent_orphans)
        ));
        self.line(&format!("#let lh-sink = {}in", e.sink));
        self.line(&format!("#let lh-bleed = {bleed}in"));
        self.line(&format!("#let lh-trim-w = {trim_w}in"));
        self.line(&format!("#let lh-trim-h = {trim_h}in"));
        self.line(&format!("#let lh-gutter = {}in", e.gutter));
        self.line(&format!("#let lh-inside = {}in", e.inside));
        self.line(&format!("#let lh-outside = {}in", e.outside));
        self.line(&format!("#let lh-top = {}in", e.top));
        self.line(&format!("#let lh-bottom = {}in", e.bottom));
        self.line(&format!("#let lh-facing = {}", e.facing));
        let folio = match e.folios {
            Folios::Center => "center",
            Folios::Outside => "outside",
            Folios::None => "none",
        };
        self.line(&format!("#let lh-folios = \"{folio}\""));
        for (name, head) in [("even", &e.verso_head), ("odd", &e.recto_head)] {
            let text = match head.as_str() {
                "{title}" => "lh-title".into(),
                "{byline}" => "lh-byline".into(),
                _ => lit(head),
            };
            self.line(&format!("#let lh-{name} = {text}"));
        }
        self.line(include_str!("book.typ"));
        self.matter(&e.front);
        let mut first_chapter = true;
        for (ch_idx, (_, item)) in self.book.contents().into_iter().enumerate() {
            use longhand_core::structure::Opening;
            let id = match item { Item::Division(d) => &d.id, Item::Chapter(c) => &c.id };
            let opening = self.book.navigation.heading(id);
            let recto = opening == Opening::Recto || opening == Opening::Edition && e.recto;
            let opening_plate = if recto && let Item::Chapter(chapter) = item {
                chapter.written_scenes().next().and_then(|s| s.blocks.first()).and_then(|b| match b {
                    Block::Image(Figure::Plate { image, facing_opening: true, .. }) => Some(image),
                    Block::Paragraph(_)
                    | Block::Heading { .. }
                    | Block::Quote(_)
                    | Block::VisibleBreak | Block::SceneBreak
                    | Block::Centered(_)
                    | Block::Image(_)
                    | Block::Raw(_) => None,
                })
            } else {
                None
            };
            if let Some(plate) = opening_plate {
                self.emit_facing_opening_plate(plate);
            }
            if opening == Opening::RevealAfterPageTurn {
                self.reveal(self.book.navigation.heading_source(id).unwrap_or(id));
            } else if opening != Opening::Continue {
                self.line(if recto { "\n#pagebreak(to: \"odd\", weak: true)" } else { "\n#pagebreak(weak: true)" });
            }
            if !self.book.navigation.visible(id) {
                self.line("#set heading(outlined: false, bookmarked: false)");
            }
            if (ch_idx == 0 && e.restart == Restart::Body)
                || (first_chapter && matches!(item, Item::Chapter(_)) && e.restart == Restart::Chapter)
            {
                self.line("#counter(page).update(1)");
            }
            match item {
                Item::Division(d) => self.line(&format!("#lh-part({}, {})", d.level, lit(&d.title))),
                Item::Chapter(chapter) => {
                    first_chapter = false;
                    self.line("#metadata(none) <lh-opening>");
                    self.chapter(ch_idx, chapter, opening_plate.is_some());
                }
            }
            self.line("\n#metadata(none) <lh-end>");
            if !self.book.navigation.visible(id) {
                self.line("#set heading(outlined: true, bookmarked: true)");
            }
        }
        self.matter(&e.back);
    }

    fn matter(&mut self, items: &[Matter]) {
        for item in items {
            match item {
                Matter::Plate { path, alt, caption, fit, bleed } => {
                    let image = PlateImage {
                        path: path.clone(),
                        alt: alt.clone(),
                        caption: (!caption.trim().is_empty()).then(|| caption.clone()),
                        fit: *fit,
                        bleed: *bleed,
                    };
                    self.emit_plate(&image, true);
                    continue;
                }
                Matter::Spread { path, alt, caption, spine, fit, bleed } => {
                    let image = PlateImage {
                        path: path.clone(),
                        alt: alt.clone(),
                        caption: (!caption.trim().is_empty()).then(|| caption.clone()),
                        fit: *fit,
                        bleed: *bleed,
                    };
                    self.emit_panoramic_spread(&image, *spine);
                    continue;
                }
                Matter::Title | Matter::Contents | Matter::Text { .. } | Matter::Blank => {}
            }
            self.line("\n#page(header: none, footer: none)[");
            self.line("#set par(first-line-indent: 0pt, justify: false)");
            match item {
                Matter::Title => self.line(
                    "#align(center + horizon, stack(spacing: 2em, text(size: 22pt, lh-title), text(size: 13pt, smallcaps(lh-byline))))"
                ),
                Matter::Contents => {
                    let labels: String = self.book.navigation_contents().iter().map(|(depth, item)| {
                        let name = match item {
                            Item::Division(d) => d.title.as_str(),
                            Item::Chapter(c) => c.navigation(),
                        };
                        format!("({depth}, {}),", lit(name))
                    }).collect();
                    self.line(&format!("#lh-contents(({labels}))"));
                }
                Matter::Text { title, body } => {
                    if !title.is_empty() {
                        self.line(&format!("#align(center, text(size: 17pt, {}))\n#v(1em)", lit(title)));
                    }
                    for line in body.lines() {
                        if line.is_empty() {
                            self.line("#v(1em)");
                        } else {
                            self.line(&format!("#par({})", lit(line)));
                        }
                    }
                }
                Matter::Blank | Matter::Plate { .. } | Matter::Spread { .. } => {}
            }
            self.line("#metadata(none) <lh-end>\n]");
        }
    }

    pub(super) fn initial(&mut self, content: &[Inline]) -> bool {
        let mut rest = content.to_vec();
        let Some(cap) = take_cap(&mut rest) else { return false };
        self.out.push_str(&format!("\n#lh-cap({})[", lit(&cap)));
        self.block(&Block::Paragraph(rest));
        self.line("]");
        true
    }
}

/// Take one grapheme and any opening punctuation, leaving notes and
/// formatting on the rest of the paragraph untouched.
fn take_cap(items: &mut [Inline]) -> Option<String> {
    let first = items.iter_mut().find(|i| !matches!(i, Inline::Styled(true, ..)))?;
    match first {
        Inline::Text(s) => {
            let (start, cluster) = s.grapheme_indices(true).find(|(_, c)| c.contains(char::is_alphanumeric))?;
            if start > 12 {
                return None;
            }
            Some(s.drain(..start + cluster.len()).collect())
        }
        Inline::Strong(inner) | Inline::Emphasis(inner) | Inline::SmallCaps(inner) | Inline::Styled(_, _, inner) => {
            take_cap(inner)
        }
        Inline::Image(_) | Inline::Note(_) | Inline::LineBreak | Inline::Raw(_) => None,
    }
}
