//! Reading copies and named print editions share the page template.
//! Controls produce only lengths, booleans, fixed keywords and quoted text.

use longhand_core::manuscript::{Block, Inline, Item};
use longhand_core::project::edition::{Edition, Folios, Matter, Restart};
use unicode_segmentation::UnicodeSegmentation as _;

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
        self.line("// Longhand: book layout");
        let face = self.face(e.font.trim());
        self.common(face, &format!("{}pt", e.points), true);
        let size = match trim {
            Some(Trim::A5) => "paper: \"a5\"".into(),
            Some(Trim::Digest) | None => format!("width: {}in, height: {}in", e.width, e.height),
        };
        let (inner, outer) = if e.facing { ("inside", "outside") } else { ("left", "right") };
        self.line(&format!(
            "#set page({size}, margin: ({inner}: {}in, {outer}: {}in, top: {}in, bottom: {}in), \
             header-ascent: 40%, footer-descent: 40%)",
            e.inside + e.gutter,
            e.outside,
            e.top,
            e.bottom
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
        for (i, (_, item)) in self.book.contents().into_iter().enumerate() {
            self.line(if e.recto { "\n#pagebreak(to: \"odd\", weak: true)" } else { "\n#pagebreak(weak: true)" });
            if (i == 0 && e.restart == Restart::Body)
                || (first_chapter && matches!(item, Item::Chapter(_)) && e.restart == Restart::Chapter)
            {
                self.line("#counter(page).update(1)");
            }
            match item {
                Item::Division(d) => self.line(&format!("#lh-part({}, {})", d.level, lit(&d.title))),
                Item::Chapter(chapter) => {
                    first_chapter = false;
                    self.line("#metadata(none) <lh-opening>");
                    self.chapter(chapter);
                }
            }
            self.line("\n#metadata(none) <lh-end>");
        }
        self.matter(&e.back);
    }

    fn matter(&mut self, items: &[Matter]) {
        for item in items {
            self.line("\n#page(header: none, footer: none)[");
            self.line("#set par(first-line-indent: 0pt, justify: false)");
            match item {
                Matter::Title => self.line(
                    "#align(center + horizon, stack(spacing: 2em, text(size: 22pt, lh-title), text(size: 13pt, smallcaps(lh-byline))))"
                ),
                Matter::Contents => {
                    let labels: String = self.book.contents().iter().map(|(_, item)| {
                        let name = match item {
                            Item::Division(d) => d.title.as_str(),
                            Item::Chapter(c) => c.navigation(),
                        };
                        format!("{},", lit(name))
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
                Matter::Blank => {}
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
