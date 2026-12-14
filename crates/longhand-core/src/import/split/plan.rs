//! The split itself: what each block does under the rules (starts a
//! chapter or a scene, breaks a scene, is prose), and the chapters and
//! scenes, with their warnings, that come of it.

use super::render::{render, with_footnotes};
use super::{ChapterRule, SourceBlock, SourceDoc, SourceKind, SplitRules, is_break_line, pattern_match, plain};
use super::pattern;
use crate::import::{ImportPlan, PlannedChapter, PlannedScene};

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
