//! The split itself: what each block does under the rules (starts a
//! chapter or a scene, breaks a scene, is prose), and the chapters and
//! scenes, with their warnings, that come of it.

use super::render::{render, with_footnotes};
use super::{
    ChapterRule, SourceBlock, SourceDoc, SourceKind, SplitRules, is_break_line, is_numbered_part, pattern_match, plain,
};
use super::pattern;
use crate::import::{ImportPlan, PlannedChapter, PlannedScene, PlannedSection};

/// What a block does in the split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Chapter,
    SceneHeading,
    /// A scene-break line, or a page break that starts a scene.
    Break,
    /// A heading above the chapters' level ("Part One").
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
    if pattern_match(p, doc.blocks.get(i)?) != Some(pattern::Match::Whole) {
        return None;
    }
    let next = doc.blocks.get(i + 1)?;
    let shaped = match next.kind {
        SourceKind::Centered => true,
        SourceKind::Heading(_) => !rules.scene_at_headings,
        SourceKind::Paragraph | SourceKind::Quote | SourceKind::PageBreak => false,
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
    /// The part it is in, as an index of those found.
    part: Option<usize>,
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
///
/// With [`SplitRules::parts`], the chapters after a heading above theirs are
/// in a part, and text before the first of them is a chapter titled like the
/// part. One heading over the whole manuscript is taken as the book's title.
pub fn split(doc: &SourceDoc, rules: &SplitRules) -> ImportPlan {
    plan(doc, rules, None)
}

/// Keep the file intact or split only at scene boundaries. The file name
/// supplies fallback titles, never a new chapter or a presumed book title.
pub fn documents(doc: &SourceDoc, title: &str, scenes: Option<&SplitRules>) -> ImportPlan {
    let rules = SplitRules {
        chapter: ChapterRule::Pattern(String::new()),
        scene_at_breaks: scenes.is_some_and(|r| r.scene_at_breaks),
        scene_at_headings: scenes.is_some_and(|r| r.scene_at_headings),
        scene_at_page_breaks: scenes.is_some_and(|r| r.scene_at_page_breaks),
        parts: false,
    };
    plan(doc, &rules, Some(title))
}

fn plan(doc: &SourceDoc, rules: &SplitRules, file: Option<&str>) -> ImportPlan {
    let mut chapters: Vec<ChapterAcc> = Vec::new();
    let mut warnings = doc.warnings.clone();
    let mut above = Vec::new();
    let parts = find_parts(doc, rules);
    let mut part: Option<usize> = None;
    let mut front = false;
    let base = structural_level(rules);
    let mut i = 0;
    while let Some(block) = doc.blocks.get(i) {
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
                chapters.push(ChapterAcc { title, part, scenes: vec![SceneAcc::default()] });
            }
            Role::SceneHeading => {
                let title = plain(&block.text);
                let chapter = current_chapter(&mut chapters, &parts, part, &mut front);
                let scene = chapter.scenes.last_mut().expect("a chapter has a scene");
                if scene.is_empty() && scene.title.is_none() {
                    scene.title = Some(title);
                } else {
                    chapter.scenes.push(SceneAcc { title: Some(title), blocks: Vec::new() });
                }
            }
            Role::Break => {
                if let Some(chapter) = chapters.last_mut()
                    && chapter.part == part
                    && chapter.scenes.last().is_some_and(|s| !s.is_empty())
                {
                    chapter.scenes.push(SceneAcc::default());
                }
            }
            Role::Above if parts.is_empty() => above.push(plain(&block.text)),
            Role::Above => part = Some(part.map_or(0, |p| p + 1)),
            Role::Skip => {}
            Role::Content => {
                if block.text.trim().is_empty() {
                    i += 1;
                    continue;
                }
                let mut block = block.clone();
                if file.is_none() && let SourceKind::Heading(level) = block.kind {
                    block.kind = SourceKind::Heading((level.saturating_sub(base) + 1).clamp(2, 6));
                }
                let chapter = current_chapter(&mut chapters, &parts, part, &mut front);
                chapter.scenes.last_mut().expect("a chapter has a scene").blocks.push(block);
            }
        }
        i += 1;
    }

    let front_kept = front && chapters.first().is_some_and(|c| c.scenes.iter().any(|s| !s.is_empty()));
    if front && !front_kept {
        chapters.remove(0);
    }
    if let Some(title) = file {
        for chapter in &mut chapters {
            chapter.title = title.to_owned();
        }
    } else if front_kept {
        if let [only] = chapters.as_mut_slice() {
            only.title = "Chapter 1".into();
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
    let mut plan = ImportPlan { flat: file.is_some(), ..Default::default() };
    let mut part_of = Vec::new();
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
        part_of.push(chapter.part);
    }
    let mut bare = Vec::new();
    for (ix, title) in parts.into_iter().enumerate() {
        match part_of.iter().position(|p| *p == Some(ix)) {
            Some(start) => {
                let count = part_of.iter().filter(|p| **p == Some(ix)).count();
                plan.sections.push(PlannedSection { title, up: 1, chapters: start..start + count });
            }
            None => bare.push(title),
        }
    }
    if !bare.is_empty() {
        warnings.push(format!(
            "{} with no chapters {} left out: {}.",
            plural(bare.len(), "part", "parts"),
            if bare.len() == 1 { "was" } else { "were" },
            quoted_list(&bare)
        ));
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

/// The titles of the headings that are parts; none if they are to be left
/// out, or if all there is is the book's title, over everything else.
fn find_parts(doc: &SourceDoc, rules: &SplitRules) -> Vec<String> {
    if !rules.parts {
        return Vec::new();
    }
    let above: Vec<&SourceBlock> = doc.blocks.iter().filter(|b| role(b, rules) == Role::Above).collect();
    if let [only] = above.as_slice()
        && !is_numbered_part(only)
        && doc.blocks.iter().map(|b| role(b, rules)).find(|r| matches!(r, Role::Above | Role::Chapter)) == Some(Role::Above)
    {
        return Vec::new();
    }
    above.into_iter().map(|b| plain(&b.text)).collect()
}

/// The chapter content goes into: the last one; or a new one, titled like
/// the part, for text between a part's heading and its first chapter; or a
/// new "Front matter" chapter for text before anything else.
fn current_chapter<'a>(
    chapters: &'a mut Vec<ChapterAcc>,
    parts: &[String],
    part: Option<usize>,
    front: &mut bool,
) -> &'a mut ChapterAcc {
    if chapters.last().is_none_or(|last| last.part != part) {
        let title = part.and_then(|ix| parts.get(ix)).cloned();
        *front |= title.is_none();
        let title = title.unwrap_or_else(|| "Front matter".into());
        chapters.push(ChapterAcc { title, part, scenes: vec![SceneAcc::default()] });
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
