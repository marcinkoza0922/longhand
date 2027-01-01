//! A [`Book`] as Typst markup.
//!
//! Every piece of the writer's text goes through a Typst string literal
//! ([`lit`]), as `#"…";` in markup or as an argument to one of the helper
//! functions the preamble defines, so nothing the writer typed is ever read
//! as markup or code: no `*`, `#`, `$`, `<`, `@`, `=`, list markers or smart
//! quotes. The markup itself is only ours.

mod book;
mod images;

use std::collections::{BTreeMap, BTreeSet, HashSet};

use longhand_core::export::{Format, ManuscriptOptions, PageSize, approximate_words};
use longhand_core::manuscript::{Block, Book, Figure, Inline, Item};

use crate::Layout;
use crate::float::{BlockKey, FloatPlan};
pub(crate) use images::is_floating_spread;
pub(crate) use images::PageGeometry;
#[cfg(test)]
pub(crate) use images::spread_clip_params;

/// Output of rendering a [`Book`] to Typst markup.
pub(super) struct Rendered {
    pub source: String,
    pub substitutions: Vec<String>,
    pub warnings: Vec<String>,
}

/// The markup for `book` in `layout`.
pub(crate) fn source(book: &Book, layout: &Layout) -> String {
    render_with_plan(book, layout, &FloatPlan::default()).source
}

pub(super) fn render_with_plan(book: &Book, layout: &Layout, float_plan: &FloatPlan) -> Rendered {
    let mut deferred: BTreeMap<BlockKey, Vec<&Figure>> = BTreeMap::new();
    if !float_plan.probe && !float_plan.placements.is_empty() {
        for (ch_idx, (_, item)) in book.contents().into_iter().enumerate() {
            let Item::Chapter(chapter) = item else { continue };
            for (sc_idx, scene) in chapter.written_scenes().enumerate() {
                for (b_idx, block) in scene.blocks.iter().enumerate() {
                    let key = (ch_idx, sc_idx, b_idx);
                    if let Some(&slot) = float_plan.placements.get(&key)
                        && let Block::Image(fig) = block
                        && is_floating_spread(fig)
                    {
                        deferred.entry(slot).or_default().push(fig);
                    }
                }
            }
        }
    }
    let (manuscript, include_images) = match layout {
        Layout::Manuscript(options) => (!options.draft, options.include_images),
        Layout::Book { .. } | Layout::Edition(_) => (false, true),
    };
    let mut w = Writer {
        out: String::new(),
        book,
        manuscript,
        include_images,
        notes: HashSet::new(),
        missing: BTreeSet::new(),
        missing_assets: BTreeSet::new(),
        warnings: Vec::new(),
        drop_cap: false,
        geo: PageGeometry::default(),
        edition_name: "Book".to_owned(),
        paired_count: 0,
        float_plan,
        deferred,
    };
    match layout {
        Layout::Book { trim } => w.book_layout(&Default::default(), Some(*trim)),
        Layout::Edition(edition) => w.book_layout(edition, None),
        Layout::Manuscript(options) => w.manuscript_layout(options),
    }
    let mut warnings = w.warnings;
    for path in w.missing_assets {
        warnings.push(format!("Missing image file: {path}"));
    }
    Rendered {
        source: w.out,
        substitutions: w.missing.into_iter().collect(),
        warnings,
    }
}

/// `s` as a Typst string literal. Line breaks become spaces (a hard break
/// is [`Inline::LineBreak`]); other control characters are dropped.
pub(crate) fn lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Typst's `lang` and `region` from a BCP 47 tag (`en-US`): the language
/// subtag if it is two or three letters (else `en`), the region if two.
fn lang_region(tag: &str) -> (String, Option<String>) {
    let mut parts = tag.split(['-', '_']);
    let lang = parts.next().unwrap_or("");
    let lang = if (2..=3).contains(&lang.len()) && lang.chars().all(|c| c.is_ascii_alphabetic()) {
        lang.to_ascii_lowercase()
    } else {
        "en".to_owned()
    };
    let region =
        parts.find(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic())).map(|p| p.to_ascii_uppercase());
    (lang, region)
}

/// `84000` as `84,000`.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

struct Writer<'a> {
    out: String,
    book: &'a Book,
    manuscript: bool,
    include_images: bool,
    /// Footnotes already placed: a second reference points at the first.
    notes: HashSet<usize>,
    missing: BTreeSet<String>,
    missing_assets: BTreeSet<String>,
    warnings: Vec<String>,
    drop_cap: bool,
    geo: PageGeometry,
    edition_name: String,
    paired_count: usize,
    float_plan: &'a FloatPlan,
    deferred: BTreeMap<BlockKey, Vec<&'a Figure>>,
}

impl Writer<'_> {
    fn line(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push('\n');
    }

    /// `set document` and `set text`, shared by both layouts.
    fn common(&mut self, font: &str, size: &str, hyphenate: bool) {
        let book = self.book;
        let title = if book.title.trim().is_empty() { "none".to_owned() } else { lit(&book.title) };
        let author = if !book.author.trim().is_empty() { &book.author } else { &book.byline };
        let author = if author.trim().is_empty() { "()".to_owned() } else { format!("({},)", lit(author)) };
        self.line(&format!("#set document(title: {title}, author: {author})"));
        let (lang, region) = lang_region(&book.language);
        let region = region.map(|r| format!(", region: {}", lit(&r))).unwrap_or_default();
        self.line(&format!(
            "#set text(font: {}, size: {size}, lang: {}{region}, hyphenate: {hyphenate}, fallback: true)",
            lit(font),
            lit(&lang)
        ));
        self.line(&format!("#let lh-title = {}", lit(&book.title)));
        self.line(&format!("#let lh-byline = {}", lit(&book.byline)));
        // The headings of parts, if there are any, are above the chapters'.
        self.line(&format!("#let lh-level = {}", book.chapter_level()));
    }

    // ---- Manuscript layout ----

    fn manuscript_layout(&mut self, options: &ManuscriptOptions) {
        self.geo.facing = false;
        let book = self.book;
        self.line("// Longhand: standard manuscript format");
        self.common(options.font.family(Format::Pdf), "12pt", false);
        let (paper, height) = match options.page {
            PageSize::Letter => ("us-letter", 11.0),
            PageSize::A4 => ("a4", 297.0 / 25.4),
        };
        self.line(&format!("#set page(paper: {}, margin: 1in)", lit(paper)));
        let running = format!("{} / {} / ", options.surname(book), book.title.to_uppercase());
        self.line(&format!("#let lh-running = {}", lit(&running)));
        // A third of the way down the page, less the top margin.
        self.line(&format!("#let lh-sink = {:.2}in", height / 3.0 - 1.0));
        self.out.push_str(MANUSCRIPT_PREAMBLE);

        // The cover: contact block top left, word count top right, title
        // and byline centered halfway down. No header.
        let contact: Vec<String> = std::iter::once(&options.contact.legal_name)
            .chain(&options.contact.lines)
            .filter(|l| !l.trim().is_empty())
            .map(|l| lit(l))
            .collect();
        let words = format!("about {} words", thousands(approximate_words(book.word_count())));
        self.line("#page(header: none)[");
        self.line(&format!(
            "  #grid(columns: (1fr, auto), lh-single({}), lh-single(({},)))",
            if contact.is_empty() { "()".to_owned() } else { format!("({},)", contact.join(", ")) },
            lit(&words)
        ));
        let byline = if book.byline.trim().is_empty() { "" } else { ", \"by \" + lh-byline" };
        self.line(&format!("  #place(center + horizon, stack(spacing: 2em, lh-title{byline}))"));
        self.line("]");
        self.line("#counter(page).update(1)");
        for (ch_idx, (_, item)) in book.contents().into_iter().enumerate() {
            self.out.push('\n');
            let chapter = match item {
                Item::Division(division) => {
                    self.line(&format!("#lh-part({}, {})", division.level, lit(&division.title)));
                    continue;
                }
                Item::Chapter(chapter) => chapter,
            };
            self.chapter(ch_idx, chapter, false);
        }
        self.line("\n#lh-end");
    }

    // ---- Blocks and inlines, shared ----

    fn chapter(&mut self, ch_idx: usize, chapter: &longhand_core::manuscript::Chapter, skip_first_plate: bool) {
        if !self.manuscript && let Some(opening) = &chapter.opening {
            if chapter.heading().is_empty() {
                // The heading still has a location and a PDF outline entry.
                self.line(&format!("#{{ show heading: it => none; lh-chapter({}) }}", lit(chapter.navigation())));
            } else {
                self.out.push_str("#lh-chapter[");
                if let Some(p) = opening.style() && let Some(align @ ("left" | "center" | "right")) = p.get("align") {
                    self.line(&format!("#set align({align})"));
                }
                self.inlines(&opening.inlines);
                self.line("]");
            }
        } else {
            self.line(&format!("#lh-chapter({})", lit(&chapter.title)));
        }
        let mut skipped = false;
        for (sc_idx, scene) in chapter.written_scenes().enumerate() {
            if sc_idx > 0 {
                let mark = if self.manuscript { "#" } else { scene.marker.as_deref().unwrap_or(&self.book.scene_break) };
                self.line(&format!("\n#lh-break({})", lit(if mark.is_empty() { "\u{a0}" } else { mark })));
            }
            if self.drop_cap && sc_idx == 0 && let [Block::Paragraph(first), rest @ ..] = scene.blocks.as_slice()
                && self.book.navigation.block(&scene.id, 0).is_default()
                && self.initial(first) {
                self.chapter_blocks(ch_idx, sc_idx, &scene.id, rest, 1, false);
            } else {
                let skip_first = skip_first_plate && !skipped && sc_idx == 0;
                if skip_first {
                    skipped = true;
                }
                self.chapter_blocks(ch_idx, sc_idx, &scene.id, &scene.blocks, 0, skip_first);
            }
        }
    }

    fn chapter_blocks(&mut self, ch_idx: usize, sc_idx: usize, id: &longhand_core::Slug, blocks: &[Block], start_idx: usize, skip_first: bool) {
        let emit_markers = self.float_plan.probe;
        for (offset, block) in blocks.iter().enumerate() {
            let b_idx = start_idx + offset;
            match self.book.navigation.block(id, b_idx) {
                longhand_core::structure::Opening::NewPage => self.line("\n#pagebreak(weak: true)"),
                longhand_core::structure::Opening::Recto => self.line("\n#pagebreak(to: \"odd\", weak: true)"),
                longhand_core::structure::Opening::RevealAfterPageTurn => {
                    self.reveal(self.book.navigation.block_source(id, b_idx).unwrap_or(id));
                }
                longhand_core::structure::Opening::Edition | longhand_core::structure::Opening::Continue => {}
            }
            if skip_first && offset == 0 {
                continue;
            }
            let key = (ch_idx, sc_idx, b_idx);
            if let Block::Image(fig) = block && is_floating_spread(fig) {
                if self.float_plan.probe {
                    self.line(&format!("#metadata({}) <lh-float-anchor>", lit(&format!("a:{ch_idx}:{sc_idx}:{b_idx}"))));
                    continue;
                }
                if self.float_plan.placements.contains_key(&key) {
                    continue;
                }
            }
            self.out.push('\n');
            self.block(block);
            self.out.push('\n');
            if emit_markers {
                self.line(&format!("#metadata({}) <lh-block-end>", lit(&format!("b:{ch_idx}:{sc_idx}:{b_idx}"))));
            }
            if let Some(spreads) = self.deferred.remove(&key) {
                for fig in spreads {
                    self.out.push('\n');
                    self.figure(fig);
                    self.out.push('\n');
                }
            }
        }
    }

    // docs/spec/interchange.md#io-029. Physical versos start new spreads,
    // even when the edition restarts its printed page numbers.
    fn reveal(&mut self, id: &longhand_core::Slug) {
        if self.geo.facing {
            self.line(&format!("\n#metadata({}) <lh-setup>", lit(id.as_str())));
            self.line("#pagebreak(to: \"even\", weak: true)");
            self.line(&format!("#metadata({}) <lh-reveal>", lit(id.as_str())));
        } else {
            self.line("\n#pagebreak(weak: true)");
        }
    }

    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            self.out.push('\n');
            self.block(block);
            self.out.push('\n');
        }
    }

    fn block(&mut self, block: &Block) {
        match block {
            // A font-only style still flows as a normal paragraph with
            // the edition's justification, indentation and line spacing.
            Block::Paragraph(content) if !self.manuscript
                && let Some(p) = longhand_core::draft::output::paragraph(content)
                && longhand_core::draft::PARAGRAPH.iter().any(|key| p.get(key).is_some()) => {
                let pt = |k| p.number(k).unwrap_or(0.);
                self.out.push_str(&format!("#block(width: 100%, above: {}pt, below: {}pt, inset: (left: {}pt, right: {}pt))[",
                    pt("above"), pt("below"), pt("left"), pt("right")));
                let align = p.get("align").unwrap_or("left");
                if matches!(align, "left" | "right" | "center") { self.line(&format!("#set align({align})")); }
                self.line(&format!("#set par(justify: {}, first-line-indent: (amount: {}pt, all: true), hanging-indent: {}pt)",
                    align=="justify", pt("first").max(0.), (-pt("first")).max(0.)));
                if let Some(n) = p.number("line") { self.line(&format!("#set par(leading: {}em)",n-0.7)); }
                self.inlines(content);
                self.out.push(']');
            }
            Block::Paragraph(content) => self.inlines(content),
            Block::Heading { level, content } => {
                self.out.push_str(&format!("#lh-heading({level})["));
                self.inlines(content);
                self.out.push(']');
            }
            Block::Quote(blocks) => {
                self.out.push_str("#lh-quote[");
                self.blocks(blocks);
                self.out.push(']');
            }
            Block::Centered(blocks) => {
                self.out.push_str("#lh-centered[");
                self.blocks(blocks);
                self.out.push(']');
            }
            Block::VisibleBreak | Block::SceneBreak => {
                let mark = if self.manuscript {
                    lit("#")
                } else if matches!(block, Block::VisibleBreak) {
                    lit(longhand_core::manuscript::visible_separator(&self.book.scene_break))
                } else {
                    lit(&self.book.scene_break)
                };
                self.out.push_str(&format!("#lh-break({mark})"));
            }
            Block::Image(fig) => self.figure(fig),
            Block::Raw(text) => {
                self.out.push_str("#lh-raw[");
                for (i, line) in text.lines().enumerate() {
                    if i > 0 {
                        self.out.push_str("#linebreak()");
                    }
                    self.out.push_str(&format!("#{};", lit(line)));
                }
                self.out.push(']');
            }
        }
    }

    fn inlines(&mut self, content: &[Inline]) {
        for inline in content {
            match inline {
                Inline::Image(img) => self.inline_image(img),
                Inline::Text(text) | Inline::Raw(text) => {
                    self.out.push_str(&format!("#{};", lit(text)));
                }
                Inline::Emphasis(c) => self.wrap("emph", c),
                Inline::Strong(c) => self.wrap("strong", c),
                Inline::Styled(true, ..) => {}
                Inline::Styled(false, p, c) => {
                    let mut wrappers = Vec::new();
                    if p.on("bold") { wrappers.push("strong".into()); }
                    if p.on("italic") { wrappers.push("emph".into()); }
                    if p.on("caps") { wrappers.push("smallcaps".into()); }
                    if !self.manuscript {
                        if p.on("underline") { wrappers.push("underline".into()); }
                        if p.on("strike") { wrappers.push("strike".into()); }
                        if let Some(n) = p.number("size") { wrappers.push(format!("text(size: {n}pt)")); }
                        if let Some(v) = p.ink("color") { wrappers.push(format!("text(fill: rgb({}))",lit(v))); }
                        if let Some(v) = p.ink("highlight") { wrappers.push(format!("highlight(fill: rgb({}))",lit(v))); }
                        if let Some(v) = p.get("font") { wrappers.push(format!("text(font: {})", lit(self.face(v)))); }
                    }
                    for w in &wrappers { self.out.push_str(&format!("#{w}[")); }
                    self.inlines(c);
                    self.out.push_str(&"]".repeat(wrappers.len()));
                }
                Inline::SmallCaps(c) => self.wrap("smallcaps", c),
                Inline::LineBreak => self.out.push_str("#linebreak()"),
                Inline::Note(n) => self.note(*n),
            }
        }
    }

    fn wrap(&mut self, function: &str, content: &[Inline]) {
        self.out.push_str(&format!("#{function}["));
        self.inlines(content);
        self.out.push(']');
    }

    /// A footnote: its text the first time, then a reference to it.
    fn note(&mut self, n: usize) {
        let book = self.book;
        let Some(note) = n.checked_sub(1).and_then(|i| book.notes.get(i)) else {
            // No such note: keep the reference visible rather than lose it.
            self.out.push_str(&format!("#{};", lit(&format!("[^{n}]"))));
            return;
        };
        if !self.notes.insert(n) {
            self.out.push_str(&format!("#footnote(<lh-note-{n}>)"));
            return;
        }
        self.out.push_str("#footnote[");
        // A note's own note references are kept as text, not nested.
        let blocks = strip_notes(&note.blocks);
        self.blocks(&blocks);
        self.out.push_str(&format!("]<lh-note-{n}>"));
    }
}

/// `blocks` with note references turned into their text (`[^n]`).
fn strip_notes(blocks: &[Block]) -> Vec<Block> {
    fn inlines(content: &[Inline]) -> Vec<Inline> {
        content
            .iter()
            .map(|inline| match inline {
                Inline::Note(n) => Inline::Text(format!("[^{n}]")),
                Inline::Emphasis(c) => Inline::Emphasis(inlines(c)),
                Inline::Strong(c) => Inline::Strong(inlines(c)),
                Inline::Styled(b,p,c) => Inline::Styled(*b,p.clone(),inlines(c)),
                Inline::SmallCaps(c) => Inline::SmallCaps(inlines(c)),
                other @ (Inline::Text(_) | Inline::Image(_) | Inline::LineBreak | Inline::Raw(_)) => other.clone(),
            })
            .collect()
    }
    blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(c) => Block::Paragraph(inlines(c)),
            Block::Heading { level, content } => Block::Heading { level: *level, content: inlines(content) },
            Block::Quote(b) => Block::Quote(strip_notes(b)),
            Block::Centered(b) => Block::Centered(strip_notes(b)),
            Block::Image(Figure::PairedSpread { verso, recto, placement }) => {
                let side = |s: &longhand_core::manuscript::SpreadSide| match s {
                    longhand_core::manuscript::SpreadSide::Image(i) => {
                        longhand_core::manuscript::SpreadSide::Image(i.clone())
                    }
                    longhand_core::manuscript::SpreadSide::Text(b) => {
                        longhand_core::manuscript::SpreadSide::Text(strip_notes(b))
                    }
                };
                Block::Image(Figure::PairedSpread {
                    verso: side(verso),
                    recto: side(recto),
                    placement: *placement,
                })
            }
            other @ (Block::Image(_) | Block::VisibleBreak | Block::SceneBreak | Block::Raw(_)) => other.clone(),
        })
        .collect()
}

/// The manuscript layout's styles and helpers, after `set page` and
/// `lh-running`, `lh-sink`.
///
/// Double spacing: each line box is exactly 1 em (the text's edges at
/// 0.8 em above and 0.2 em below the baseline), plus 1 em of leading, so
/// baselines are 24 pt apart, and paragraphs have no extra space between
/// them.
const MANUSCRIPT_PREAMBLE: &str = include_str!("markup/manuscript.typ");
