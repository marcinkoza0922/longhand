//! The assisted split (`docs/design/import-export/import.md`): a manuscript
//! read into a [`SourceDoc`] (from DOCX by [`super::docx::read`], from Markdown
//! by [`read_markdown`]) becomes chapters and scenes by [`SplitRules`].

use std::collections::BTreeMap;
use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag};

use super::{ImportPlan, PlannedChapter, PlannedScene};

mod pattern;
#[cfg(test)]
mod tests;

/// A manuscript as a flat list of blocks, before splitting.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceDoc {
    pub blocks: Vec<SourceBlock>,
    /// Footnote definitions by label; the blocks refer to them as `[^label]`.
    pub footnotes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceBlock {
    pub kind: SourceKind,
    /// The text in Longhand's Markdown dialect (`*italic*`, `**bold**`,
    /// `[^1]`); empty for a page break.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Paragraph,
    /// A centered paragraph (a scene break, a title).
    Centered,
    /// Level 1 to 6.
    Heading(u8),
    Quote,
    PageBreak,
}

/// How chapters and scenes start.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitRules {
    pub chapter: ChapterRule,
    /// A scene starts at a scene-break line (`***`, `* * *`, `#`, a short
    /// centered line of symbols).
    pub scene_at_breaks: bool,
    /// A scene starts at a heading one level below the chapter's.
    pub scene_at_headings: bool,
    pub scene_at_page_breaks: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChapterRule {
    /// A heading of this level (1 or 2).
    Heading(u8),
    /// A line matching a pattern ("Chapter #", where `#` is a number in
    /// digits, Roman numerals or words).
    Pattern(String),
}

impl Default for SplitRules {
    fn default() -> Self {
        Self { chapter: ChapterRule::Heading(1), scene_at_breaks: true, scene_at_headings: true, scene_at_page_breaks: false }
    }
}

impl SourceBlock {
    pub fn new(kind: SourceKind, text: impl Into<String>) -> Self {
        Self { kind, text: text.into() }
    }
}

// ---- Reading Markdown ----------------------------------------------------

/// Read a Markdown manuscript (with or without frontmatter).
///
/// Each block keeps its Markdown as written, since it's already the
/// dialect: a heading's text without its `#`s, a quote's without its `>`s.
/// Thematic breaks and a lone `#` (an empty heading to CommonMark) stay
/// paragraphs, so the scene-break rule can see them. `::: centered` blocks
/// become [`SourceKind::Centered`], and a `\newpage` or form-feed line a
/// page break.
pub fn read_markdown(text: &str) -> SourceDoc {
    let body = crate::frontmatter::split(text).body;
    let mut doc = SourceDoc::default();
    let lines: Vec<(usize, &str)> = body
        .split_inclusive('\n')
        .scan(0, |pos, line| {
            let start = *pos;
            *pos += line.len();
            Some((start, line))
        })
        .collect();
    let mut chunk_start = 0;
    let mut i = 0;
    while i < lines.len() {
        let (start, line) = lines[i];
        // Not `trim`, which would take a form feed for a space.
        let trimmed = line.trim_matches([' ', '\t', '\n', '\r']);
        if matches!(trimmed, "\\newpage" | "\\pagebreak" | "\u{c}") {
            read_chunk(&body[chunk_start..start], &mut doc);
            doc.blocks.push(SourceBlock::new(SourceKind::PageBreak, ""));
            chunk_start = start + line.len();
        } else if is_centered_fence(trimmed)
            && let Some(close) = (i + 1..lines.len()).find(|&j| is_closing_fence(lines[j].1.trim()))
        {
            read_chunk(&body[chunk_start..start], &mut doc);
            let inner_start = start + line.len();
            let inner = &body[inner_start..lines[close].0];
            for paragraph in paragraphs(inner) {
                doc.blocks.push(SourceBlock::new(SourceKind::Centered, paragraph));
            }
            chunk_start = lines[close].0 + lines[close].1.len();
            i = close;
        }
        i += 1;
    }
    read_chunk(&body[chunk_start..], &mut doc);
    doc
}

/// `::: centered`, `:::centered` or `::: {.centered}`.
fn is_centered_fence(line: &str) -> bool {
    let Some(rest) = line.strip_prefix(":::") else { return false };
    let rest = rest.trim_start_matches(':').trim();
    let rest = rest.strip_prefix('{').and_then(|r| r.strip_suffix('}')).unwrap_or(rest);
    rest.split_whitespace().any(|class| class.trim_start_matches('.') == "centered")
}

fn is_closing_fence(line: &str) -> bool {
    line.len() >= 3 && line.chars().all(|c| c == ':')
}

/// Text split at blank lines, each paragraph trimmed.
fn paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                out.push(current.join("\n").trim().to_owned());
                current.clear();
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        out.push(current.join("\n").trim().to_owned());
    }
    out
}

/// Read a stretch of ordinary Markdown into blocks.
fn read_chunk(src: &str, doc: &mut SourceDoc) {
    if src.trim().is_empty() {
        return;
    }
    struct Open<'a> {
        tag: Tag<'a>,
        range: Range<usize>,
        /// The span of a heading's inline content.
        inner: Option<Range<usize>>,
    }
    let mut depth = 0usize;
    let mut open: Option<Open> = None;
    for (event, range) in Parser::new_ext(src, Options::ENABLE_FOOTNOTES).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if depth == 0 {
                    open = Some(Open { tag, range, inner: None });
                } else if let Some(o) = open.as_mut() {
                    o.inner = Some(widen(o.inner.take(), range));
                }
                depth += 1;
            }
            Event::End(_) => {
                depth = depth.saturating_sub(1);
                if depth == 0
                    && let Some(o) = open.take()
                {
                    finish_block(src, o.tag, o.range, o.inner, doc);
                }
            }
            Event::Rule if depth == 0 => {
                doc.blocks.push(SourceBlock::new(SourceKind::Paragraph, src[range].trim()));
            }
            _ if depth > 0 => {
                if let Some(o) = open.as_mut() {
                    o.inner = Some(widen(o.inner.take(), range));
                }
            }
            _ => {}
        }
    }
}

fn widen(span: Option<Range<usize>>, range: Range<usize>) -> Range<usize> {
    match span {
        Some(s) => s.start.min(range.start)..s.end.max(range.end),
        None => range,
    }
}

fn finish_block(src: &str, tag: Tag, range: Range<usize>, inner: Option<Range<usize>>, doc: &mut SourceDoc) {
    let raw = &src[range];
    match tag {
        Tag::Heading { level, .. } => match inner {
            Some(inner) => {
                let text = src[inner].trim();
                doc.blocks.push(SourceBlock::new(SourceKind::Heading(level as u8), text));
            }
            // A lone `#` is an empty heading to CommonMark, but a scene break to writers.
            None if !raw.trim().is_empty() && raw.trim().chars().all(|c| c == '#') => {
                doc.blocks.push(SourceBlock::new(SourceKind::Paragraph, raw.trim()));
            }
            None => {}
        },
        Tag::BlockQuote(_) => {
            let stripped: Vec<&str> = raw.lines().map(strip_quote_marker).collect();
            for paragraph in paragraphs(&stripped.join("\n")) {
                doc.blocks.push(SourceBlock::new(SourceKind::Quote, paragraph));
            }
        }
        Tag::FootnoteDefinition(label) => {
            let text = raw.find("]:").map_or(raw, |i| &raw[i + 2..]);
            let lines: Vec<&str> = text.lines().map(strip_indent).collect();
            doc.footnotes.insert(label.to_string(), lines.join("\n").trim().to_owned());
        }
        _ => {
            let text = raw.trim_matches('\n').trim_end();
            if !text.trim().is_empty() {
                doc.blocks.push(SourceBlock::new(SourceKind::Paragraph, text));
            }
        }
    }
}

/// A line of a block quote without its `>` (and the space after it).
fn strip_quote_marker(line: &str) -> &str {
    let trimmed = line.trim_start();
    if line.len() - trimmed.len() > 3 {
        return line;
    }
    match trimmed.strip_prefix('>') {
        Some(rest) => rest.strip_prefix(' ').unwrap_or(rest),
        None => line,
    }
}

/// A continuation line of a footnote without its indentation.
fn strip_indent(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix('\t') {
        return rest;
    }
    let spaces = line.len() - line.trim_start_matches(' ').len();
    &line[spaces.min(4)..]
}

// ---- Plain text ---------------------------------------------------------

/// Markdown text without backslash escapes: what the writer sees.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next) = chars.peek()
            && next.is_ascii_punctuation()
        {
            out.push(next);
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// Markdown text as plain text, for titles and matching: no escapes,
/// emphasis markers, footnote references or span attributes, and
/// whitespace collapsed.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if chars.get(i + 1).is_some_and(|n| n.is_ascii_punctuation()) => {
                out.push(chars[i + 1]);
                i += 1;
            }
            '*' | '_' => {}
            '[' if chars.get(i + 1) == Some(&'^') => match chars[i..].iter().position(|&c| c == ']') {
                Some(end) => i += end,
                None => out.push(c),
            },
            '[' => {}
            ']' if chars.get(i + 1) == Some(&'{') => {
                if let Some(end) = chars[i..].iter().position(|&c| c == '}') {
                    i += end;
                }
            }
            ']' => {}
            c => out.push(c),
        }
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Symbols a scene-break line is made of: `***`, `* * *`, `---`, `#`,
/// `~`, `•••`, `⁂`.
const BREAK_SYMBOLS: &[char] = &['*', '-', '#', '~', '•', '⁂', '_', '=', '·', '+', '∗', '✱', '❦', '◊', '§'];

/// Whether `block` is a scene-break line: a few break symbols, or a short
/// centered line with no letters or digits.
fn is_break_line(block: &SourceBlock) -> bool {
    if !matches!(block.kind, SourceKind::Paragraph | SourceKind::Centered) {
        return false;
    }
    let text = unescape(&block.text);
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 12 {
        return false;
    }
    if text.chars().all(|c| c.is_whitespace() || BREAK_SYMBOLS.contains(&c)) {
        return true;
    }
    block.kind == SourceKind::Centered && text.chars().all(|c| !c.is_alphanumeric())
}

/// How `block` matches a chapter pattern, if it can start a chapter at all.
fn pattern_match(pattern: &str, block: &SourceBlock) -> Option<pattern::Match> {
    match block.kind {
        SourceKind::Paragraph | SourceKind::Centered | SourceKind::Heading(_) => {
            pattern::matches(pattern, &plain(&block.text))
        }
        SourceKind::Quote | SourceKind::PageBreak => None,
    }
}

// ---- Guessing rules -----------------------------------------------------

/// Rules that fit `doc`: headings if it has them, else a "Chapter #"
/// pattern if lines match it.
///
/// Chapters are level-1 headings if there's more than one, else level-2
/// headings if there's more than one, else lines matching "Chapter #",
/// else (with at least two) bare numbers. Scenes start at breaks when the
/// text has break lines, and at page breaks only when no chapter rule
/// found anything.
pub fn guess_rules(doc: &SourceDoc) -> SplitRules {
    let headings = |level| {
        doc.blocks.iter().filter(|b| b.kind == SourceKind::Heading(level) && !plain(&b.text).is_empty()).count()
    };
    let lines = |pattern: &str| doc.blocks.iter().filter(|b| pattern_match(pattern, b).is_some()).count();
    let (chapter, found) = if headings(1) > 1 {
        (ChapterRule::Heading(1), true)
    } else if headings(2) > 1 {
        (ChapterRule::Heading(2), true)
    } else if lines("Chapter #") > 0 {
        (ChapterRule::Pattern("Chapter #".into()), true)
    } else if lines("#") > 1 {
        (ChapterRule::Pattern("#".into()), true)
    } else {
        (ChapterRule::Heading(1), headings(1) > 0)
    };
    SplitRules {
        chapter,
        scene_at_breaks: doc.blocks.iter().any(is_break_line),
        scene_at_headings: true,
        scene_at_page_breaks: !found,
    }
}

// ---- Splitting ----------------------------------------------------------

/// What a block does in the split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Chapter,
    SceneHeading,
    /// A scene-break line, or a page break that starts a scene.
    Break,
    /// A heading above the chapters' level ("Part One"): left out.
    Above,
    /// Left out without a word: a page break that doesn't start a scene.
    Skip,
    Content,
}

fn role(block: &SourceBlock, rules: &SplitRules) -> Role {
    match block.kind {
        SourceKind::PageBreak => {
            if rules.scene_at_page_breaks {
                Role::Break
            } else {
                Role::Skip
            }
        }
        SourceKind::Heading(level) => {
            if plain(&block.text).is_empty() {
                return Role::Skip;
            }
            match &rules.chapter {
                ChapterRule::Heading(n) if level == *n => Role::Chapter,
                ChapterRule::Heading(n) if level < *n => Role::Above,
                ChapterRule::Heading(n) if level == n + 1 && rules.scene_at_headings => Role::SceneHeading,
                ChapterRule::Heading(_) => Role::Content,
                ChapterRule::Pattern(p) if pattern_match(p, block).is_some() => Role::Chapter,
                ChapterRule::Pattern(_) if rules.scene_at_headings => Role::SceneHeading,
                ChapterRule::Pattern(_) => Role::Content,
            }
        }
        SourceKind::Paragraph | SourceKind::Centered | SourceKind::Quote => {
            if let ChapterRule::Pattern(p) = &rules.chapter
                && pattern_match(p, block).is_some()
            {
                Role::Chapter
            } else if rules.scene_at_breaks && is_break_line(block) {
                Role::Break
            } else {
                Role::Content
            }
        }
    }
}

/// The deepest level the rules give structure to; headings below it stay
/// in the prose, from `##` down.
fn structural_level(rules: &SplitRules) -> u8 {
    match rules.chapter {
        ChapterRule::Heading(n) => n + u8::from(rules.scene_at_headings),
        ChapterRule::Pattern(_) => 0,
    }
}

/// A subtitle under a "Chapter 12" line: the next block, if it's short and
/// centered (or a heading, when headings don't start scenes).
fn subtitle(doc: &SourceDoc, i: usize, rules: &SplitRules) -> Option<String> {
    let ChapterRule::Pattern(p) = &rules.chapter else { return None };
    if pattern_match(p, &doc.blocks[i]) != Some(pattern::Match::Whole) {
        return None;
    }
    let next = doc.blocks.get(i + 1)?;
    let shaped = match next.kind {
        SourceKind::Centered => true,
        SourceKind::Heading(_) => !rules.scene_at_headings,
        _ => false,
    };
    if !shaped || role(next, rules) != Role::Content {
        return None;
    }
    let text = plain(&next.text);
    let short = !text.is_empty() && text.chars().count() <= 60 && text.split_whitespace().count() <= 10;
    short.then_some(text)
}

#[derive(Default)]
struct SceneAcc {
    title: Option<String>,
    blocks: Vec<SourceBlock>,
}

impl SceneAcc {
    fn is_empty(&self) -> bool {
        self.blocks.iter().all(|b| b.text.trim().is_empty())
    }
}

struct ChapterAcc {
    title: String,
    scenes: Vec<SceneAcc>,
}

/// Split `doc` into chapters and scenes. Text before the first chapter
/// becomes a chapter of its own, with a warning.
///
/// The lines that start chapters and scenes aren't part of the prose.
/// Scenes without a heading are titled "<chapter> – <n>", or take the
/// chapter's title when they're its only scene. Empty scenes, and then
/// chapters left without scenes, are dropped. Each scene gets the
/// footnotes it refers to, numbered from 1.
pub fn split(doc: &SourceDoc, rules: &SplitRules) -> ImportPlan {
    let mut chapters: Vec<ChapterAcc> = Vec::new();
    let mut warnings = Vec::new();
    let mut above = Vec::new();
    let mut front = false;
    let base = structural_level(rules);
    let mut i = 0;
    while i < doc.blocks.len() {
        let block = &doc.blocks[i];
        match role(block, rules) {
            Role::Chapter => {
                let mut title = plain(&block.text);
                if let Some(sub) = subtitle(doc, i, rules) {
                    title = format!("{title}: {sub}");
                    i += 1;
                }
                if title.is_empty() {
                    title = "Untitled chapter".into();
                }
                chapters.push(ChapterAcc { title, scenes: vec![SceneAcc::default()] });
            }
            Role::SceneHeading => {
                let title = plain(&block.text);
                let chapter = current_chapter(&mut chapters, &mut front);
                let scene = chapter.scenes.last_mut().expect("a chapter has a scene");
                if scene.is_empty() && scene.title.is_none() {
                    scene.title = Some(title);
                } else {
                    chapter.scenes.push(SceneAcc { title: Some(title), blocks: Vec::new() });
                }
            }
            Role::Break => {
                if let Some(chapter) = chapters.last_mut()
                    && chapter.scenes.last().is_some_and(|s| !s.is_empty())
                {
                    chapter.scenes.push(SceneAcc::default());
                }
            }
            Role::Above => above.push(plain(&block.text)),
            Role::Skip => {}
            Role::Content => {
                if block.text.trim().is_empty() {
                    i += 1;
                    continue;
                }
                let mut block = block.clone();
                if let SourceKind::Heading(level) = block.kind {
                    block.kind = SourceKind::Heading((level.saturating_sub(base) + 1).clamp(2, 6));
                }
                let chapter = current_chapter(&mut chapters, &mut front);
                chapter.scenes.last_mut().expect("a chapter has a scene").blocks.push(block);
            }
        }
        i += 1;
    }

    let front_kept = front && chapters.first().is_some_and(|c| c.scenes.iter().any(|s| !s.is_empty()));
    if front && !front_kept {
        chapters.remove(0);
    }
    if front_kept {
        if chapters.len() == 1 {
            chapters[0].title = "Chapter 1".into();
            warnings.push("No chapter starts were found, so everything is one chapter.".to_owned());
        } else {
            warnings.push("The text before the first chapter became a chapter, “Front matter”.".to_owned());
        }
    }
    if !above.is_empty() {
        warnings.push(format!(
            "{} above the chapters’ level {} left out: {}.",
            plural(above.len(), "heading", "headings"),
            if above.len() == 1 { "was" } else { "were" },
            quoted_list(&above)
        ));
    }

    let mut used = std::collections::BTreeSet::new();
    let mut empty = Vec::new();
    let mut plan = ImportPlan::default();
    for chapter in chapters {
        let scenes: Vec<SceneAcc> = chapter.scenes.into_iter().filter(|s| !s.is_empty()).collect();
        if scenes.is_empty() {
            empty.push(chapter.title);
            continue;
        }
        let single = scenes.len() == 1;
        let planned = scenes
            .into_iter()
            .enumerate()
            .map(|(n, scene)| {
                let title = match scene.title {
                    Some(title) if !title.is_empty() => title,
                    _ if single => chapter.title.clone(),
                    _ => format!("{} – {}", chapter.title, n + 1),
                };
                let prose = with_footnotes(&render(&scene.blocks), &doc.footnotes, &mut used);
                PlannedScene { title, prose, ..Default::default() }
            })
            .collect();
        plan.chapters.push(PlannedChapter { title: chapter.title, scenes: planned });
    }
    if !empty.is_empty() {
        warnings.push(format!(
            "{} without text {} left out: {}.",
            plural(empty.len(), "chapter", "chapters"),
            if empty.len() == 1 { "was" } else { "were" },
            quoted_list(&empty)
        ));
    }
    let unused = doc.footnotes.keys().filter(|k| !used.contains(*k)).count();
    if unused > 0 {
        warnings.push(format!(
            "{} no text refers to {} left out.",
            plural(unused, "footnote", "footnotes"),
            if unused == 1 { "was" } else { "were" }
        ));
    }
    plan.warnings = warnings;
    plan
}

/// The chapter content goes into: the last one, or a new "Front matter"
/// chapter for text before the first.
fn current_chapter<'a>(chapters: &'a mut Vec<ChapterAcc>, front: &mut bool) -> &'a mut ChapterAcc {
    if chapters.is_empty() {
        *front = true;
        chapters.push(ChapterAcc { title: "Front matter".into(), scenes: vec![SceneAcc::default()] });
    }
    chapters.last_mut().expect("just pushed")
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// “A”, “B”, “C” and 2 more.
fn quoted_list(items: &[String]) -> String {
    let shown: Vec<String> = items.iter().take(3).map(|s| format!("“{s}”")).collect();
    let mut out = shown.join(", ");
    if items.len() > 3 {
        out.push_str(&format!(" and {} more", items.len() - 3));
    }
    out
}

/// A scene's blocks as prose: paragraphs separated by blank lines,
/// consecutive quote blocks as one quote, consecutive centered blocks in
/// one `::: centered` fence.
fn render(blocks: &[SourceBlock]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < blocks.len() {
        let kind = blocks[i].kind;
        let run = blocks[i..].iter().take_while(|b| b.kind == kind).count();
        let texts: Vec<&str> = blocks[i..i + run].iter().map(|b| b.text.trim()).filter(|t| !t.is_empty()).collect();
        match kind {
            SourceKind::Quote => {
                let quoted: Vec<String> = texts
                    .iter()
                    .map(|t| {
                        t.lines()
                            .map(|l| if l.is_empty() { ">".to_owned() } else { format!("> {l}") })
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .collect();
                parts.push(quoted.join("\n>\n"));
            }
            SourceKind::Centered => parts.push(format!("::: centered\n{}\n:::", texts.join("\n\n"))),
            SourceKind::Heading(level) => {
                for text in texts {
                    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    parts.push(format!("{} {line}", "#".repeat(level.into())));
                }
            }
            SourceKind::Paragraph => parts.extend(texts.into_iter().map(str::to_owned)),
            SourceKind::PageBreak => {}
        }
        i += run;
    }
    let mut prose = parts.join("\n\n");
    if !prose.is_empty() {
        prose.push('\n');
    }
    prose
}

/// The footnote references in `text` that aren't escaped: their byte
/// ranges and labels.
fn footnote_refs(text: &str) -> Vec<(Range<usize>, &str)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'[' if bytes.get(i + 1) == Some(&b'^') => {
                let rest = &text[i + 2..];
                match rest.find(']') {
                    Some(len) if len > 0 && !rest[..len].contains(char::is_whitespace) => {
                        out.push((i..i + 2 + len + 1, &rest[..len]));
                        i += 2 + len + 1;
                    }
                    _ => i += 2,
                }
            }
            _ => i += 1,
        }
    }
    out
}

/// `prose` with its footnote references renumbered from 1 and the
/// definitions they refer to appended. References to footnotes `doc`
/// doesn't define are left alone. Labels used go into `used`.
fn with_footnotes(
    prose: &str,
    footnotes: &BTreeMap<String, String>,
    used: &mut std::collections::BTreeSet<String>,
) -> String {
    let refs = footnote_refs(prose);
    let mut numbers: Vec<&str> = Vec::new();
    for (_, label) in &refs {
        if footnotes.contains_key(*label) && !numbers.contains(label) {
            numbers.push(label);
        }
    }
    if numbers.is_empty() {
        return prose.to_owned();
    }
    let mut out = String::with_capacity(prose.len() + 64);
    let mut last = 0;
    for (range, label) in &refs {
        if let Some(n) = numbers.iter().position(|l| l == label) {
            out.push_str(&prose[last..range.start]);
            out.push_str(&format!("[^{}]", n + 1));
            last = range.end;
        }
    }
    out.push_str(&prose[last..]);
    for (n, label) in numbers.iter().enumerate() {
        used.insert((*label).to_owned());
        let text = footnotes[*label].trim();
        let mut lines = text.lines();
        out.push_str(&format!("\n[^{}]: {}\n", n + 1, lines.next().unwrap_or("")));
        for line in lines {
            if line.trim().is_empty() {
                out.push('\n');
            } else {
                out.push_str(&format!("    {line}\n"));
            }
        }
    }
    out
}
