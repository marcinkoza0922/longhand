//! A [`Book`] as Typst markup.
//!
//! Every piece of the writer's text goes through a Typst string literal
//! ([`lit`]), as `#"…";` in markup or as an argument to one of the helper
//! functions the preamble defines, so nothing the writer typed is ever read
//! as markup or code: no `*`, `#`, `$`, `<`, `@`, `=`, list markers or smart
//! quotes. The markup itself is only ours.

use std::collections::HashSet;

use longhand_core::export::{ManuscriptOptions, PageSize, approximate_words};
use longhand_core::manuscript::{Block, Book, Inline, Item};

use crate::{Layout, Trim};

/// The markup for `book` in `layout`.
pub(crate) fn source(book: &Book, layout: &Layout) -> String {
    let mut w =
        Writer { out: String::new(), book, manuscript: matches!(layout, Layout::Manuscript(options) if !options.draft), notes: HashSet::new() };
    match layout {
        Layout::Book { trim } => w.book_layout(*trim),
        Layout::Manuscript(options) => w.manuscript_layout(options),
    }
    w.out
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
    /// Footnotes already placed: a second reference points at the first.
    notes: HashSet<usize>,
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

    // ---- Book layout ----

    fn book_layout(&mut self, trim: Trim) {
        self.line("// Longhand: book layout");
        self.common("Libertinus Serif", "11pt", true);
        let size = match trim {
            Trim::Digest => "width: 5.5in, height: 8.5in",
            Trim::A5 => "paper: \"a5\"",
        };
        self.line(&format!(
            "#set page({size}, margin: (inside: 0.8in, outside: 0.6in, top: 0.8in, bottom: 0.75in), \
             header-ascent: 40%, footer-descent: 40%)"
        ));
        self.out.push_str(BOOK_PREAMBLE);
        // The title page, then a blank verso.
        self.line("#page(header: none, footer: none)[");
        self.line("  #align(center + horizon, stack(spacing: 2em, text(size: 22pt, lh-title), text(size: 13pt, smallcaps(lh-byline))))");
        self.line("  #metadata(none) <lh-end>");
        self.line("]");
        let book = self.book;
        for (_, item) in book.contents() {
            self.out.push('\n');
            let chapter = match item {
                Item::Division(division) => {
                    self.line(&format!("#lh-part({}, {})", division.level, lit(&division.title)));
                    continue;
                }
                Item::Chapter(chapter) => chapter,
            };
            self.chapter(chapter);
            self.line("\n#metadata(none) <lh-end>");
        }
    }

    // ---- Manuscript layout ----

    fn manuscript_layout(&mut self, options: &ManuscriptOptions) {
        let book = self.book;
        self.line("// Longhand: standard manuscript format");
        self.common("Courier Prime", "12pt", false);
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
        for (_, item) in book.contents() {
            self.out.push('\n');
            let chapter = match item {
                Item::Division(division) => {
                    self.line(&format!("#lh-part({}, {})", division.level, lit(&division.title)));
                    continue;
                }
                Item::Chapter(chapter) => chapter,
            };
            self.chapter(chapter);
        }
        self.line("\n#lh-end");
    }

    // ---- Blocks and inlines, shared ----

    fn chapter(&mut self, chapter: &longhand_core::manuscript::Chapter) {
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
        for (i, scene) in chapter.written_scenes().enumerate() {
            if i > 0 {
                let mark = if self.manuscript { "#" } else { scene.marker.as_deref().unwrap_or(&self.book.scene_break) };
                self.line(&format!("\n#lh-break({})", lit(if mark.is_empty() { "\u{a0}" } else { mark })));
            }
            self.blocks(&scene.blocks);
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
            Block::Paragraph(content) if !self.manuscript && let Some(p) = longhand_core::draft::output::paragraph(content) => {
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
            Block::SceneBreak => {
                let mark = if self.manuscript { lit("#") } else { lit(&self.book.scene_break) };
                self.out.push_str(&format!("#lh-break({mark})"));
            }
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
                        if let Some(v) = p.get("font") { wrappers.push(format!("text(font: ({}, \"Libertinus Serif\"))",lit(v))); }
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
                other @ (Inline::Text(_) | Inline::LineBreak | Inline::Raw(_)) => other.clone(),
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
            other @ (Block::SceneBreak | Block::Raw(_)) => other.clone(),
        })
        .collect()
}

/// The book layout's styles and helpers, after `set page`.
///
/// Running heads: the byline on even pages, the title on odd ones; none on
/// the title page, chapter openings, or the blank pages before them (a
/// page after a chapter's end, `<lh-end>`, and before the next opening).
const BOOK_PREAMBLE: &str = r#"#set par(justify: true, leading: 0.62em, spacing: 0.62em, first-line-indent: (amount: 1.3em, all: false))
#set footnote.entry(gap: 0.5em, indent: 0em)
#show footnote.entry: set text(size: 9pt)
#show footnote.entry: set par(first-line-indent: 0pt)
#let lh-quiet(p) = {
  let opens = query(heading).map(h => h.location().page())
  let ends = query(<lh-end>).map(m => m.location().page())
  p == 1 or opens.contains(p) or (ends.contains(p - 1) and not ends.contains(p) and opens.contains(p + 1))
}
#set page(
  header: context {
    let p = here().page()
    if not lh-quiet(p) {
      set text(size: 9pt)
      if calc.even(p) { align(left, smallcaps(lh-byline)) } else { align(right, smallcaps(lh-title)) }
    }
  },
  footer: context {
    let p = here().page()
    let opens = query(heading.where(level: lh-level)).map(h => h.location().page())
    if opens.contains(p) or not lh-quiet(p) {
      align(center, text(size: 9pt, counter(page).display()))
    }
  },
)
#show heading: it => block(width: 100%, below: 3.5em, {
  set align(center)
  set text(size: if it.level == lh-level { 17pt } else { 22pt }, weight: "regular")
  set par(justify: false)
  it.body
})
#let lh-chapter(title) = {
  pagebreak(to: "odd", weak: true)
  v(1.4in)
  heading(level: lh-level, title)
}
// A part's title on a page of its own, with a blank verso.
#let lh-part(level, title) = {
  pagebreak(to: "odd", weak: true)
  align(center + horizon, heading(level: level, title))
  [#metadata(none) <lh-end>]
}
#let lh-break(mark) = block(width: 100%, above: 1.1em, below: 1.1em, align(center, mark))
#let lh-quote(body) = block(above: 1em, below: 1em, pad(x: 1.5em, body))
#let lh-centered(body) = block(width: 100%, above: 1em, below: 1em, {
  set par(first-line-indent: 0pt, justify: false)
  align(center, body)
})
#let lh-heading(level, body) = block(width: 100%, above: 1.6em, below: 1em, {
  set par(first-line-indent: 0pt, justify: false)
  align(center, if level <= 2 { text(weight: "bold", body) } else { emph(body) })
})
#let lh-raw(body) = block(width: 100%, above: 1em, below: 1em, {
  set par(first-line-indent: 0pt, justify: false)
  body
})
"#;

/// The manuscript layout's styles and helpers, after `set page` and
/// `lh-running`, `lh-sink`.
///
/// Double spacing: each line box is exactly 1 em (the text's edges at
/// 0.8 em above and 0.2 em below the baseline), plus 1 em of leading, so
/// baselines are 24 pt apart, and paragraphs have no extra space between
/// them.
const MANUSCRIPT_PREAMBLE: &str = r#"#set text(top-edge: 0.8em, bottom-edge: -0.2em)
#set par(justify: false, leading: 1em, spacing: 1em, first-line-indent: (amount: 0.5in, all: true))
#set block(spacing: 1em)
// Courier Prime has no small capitals: type them as capitals.
#show smallcaps: it => upper(it.body)
#set footnote.entry(gap: 0.5em, indent: 0em)
#show footnote.entry: set par(leading: 0.3em, first-line-indent: 0pt)
#set page(header: context {
  if here().page() > 1 { align(right, [#lh-running#counter(page).display()]) }
})
#show heading: it => block(width: 100%, below: 3em, {
  set align(center)
  set text(size: 12pt, weight: "regular")
  set par(first-line-indent: 0pt)
  it.body
})
#let lh-single(lines) = {
  set par(leading: 0.2em, first-line-indent: 0pt)
  stack(spacing: 0.2em, ..lines.map(l => par(l)))
}
#let lh-chapter(title) = {
  pagebreak(weak: true)
  v(lh-sink)
  heading(level: lh-level, title)
}
#let lh-part(level, title) = {
  pagebreak(weak: true)
  align(center + horizon, heading(level: level, title))
}
#let lh-centered(body) = block(width: 100%, {
  set par(first-line-indent: 0pt)
  align(center, body)
})
#let lh-break(mark) = lh-centered(mark)
#let lh-quote(body) = pad(x: 0.5in, body)
#let lh-heading(level, body) = lh-centered(if level <= 2 { strong(body) } else { emph(body) })
#let lh-raw(body) = block(width: 100%, {
  set par(first-line-indent: 0pt)
  body
})
#let lh-end = block(width: 100%, above: 3em, lh-centered("END"))
"#;
