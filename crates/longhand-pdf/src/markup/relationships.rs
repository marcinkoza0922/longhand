//! Paragraph constraints and physical spread boundaries.

use longhand_core::draft::{Properties, output::paragraph};
use longhand_core::manuscript::{Block, Inline};
use longhand_core::structure::Opening;
use super::Writer;

pub(super) fn properties(block: &Block) -> Option<&Properties> {
    let Block::Paragraph(items) = block else { return None };
    paragraph(items)
}

pub(super) fn marked(items: &[Inline]) -> bool {
    paragraph(items).is_some_and(|p| p.on("shape") || p.on("reveal") || p.get("keep").is_some())
}

impl Writer<'_> {
    pub(super) fn relationships(&mut self, width: f64, height: f64) {
        self.line(&format!("#let lh-body-w = {width}in\n#let lh-body-h = {height}in"));
        self.line(include_str!("relationships.typ"));
    }

    // docs/spec/interchange.md#io-030. A physical verso starts a fresh spread.
    pub(super) fn reveal(&mut self, id: &longhand_core::Slug, index: usize, opening: Opening) {
        if opening == Opening::Recto && self.geo.facing {
            self.warnings.push(format!("{id} · {} needs a blank verso to satisfy Recto and Reveal after page turn.", index + 1));
            self.line("\n#pagebreak(to: \"even\", weak: true)\n#pagebreak(to: \"odd\")");
        } else if self.geo.facing {
            self.line("\n#pagebreak(to: \"even\", weak: true)");
        } else {
            self.line("\n#pagebreak(weak: true)");
        }
    }
}
