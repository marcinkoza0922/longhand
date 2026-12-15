//! Tests for the assisted split of an imported manuscript.
use super::render::footnote_refs;
use super::*;
use crate::import::{ImportPlan, PlannedSection};

use SourceKind::{Centered, Heading, PageBreak, Paragraph, Quote};

fn block(kind: SourceKind, text: &str) -> SourceBlock {
    SourceBlock::new(kind, text)
}

fn doc(blocks: Vec<SourceBlock>) -> SourceDoc {
    SourceDoc { blocks, footnotes: BTreeMap::new() }
}

fn rules(chapter: ChapterRule) -> SplitRules {
    SplitRules { chapter, ..SplitRules::default() }
}

/// Chapter titles and, for each, its scenes' titles.
fn outline(plan: &ImportPlan) -> Vec<(String, Vec<String>)> {
    plan.chapters.iter().map(|c| (c.title.clone(), c.scenes.iter().map(|s| s.title.clone()).collect())).collect()
}

fn owned(items: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    items.iter().map(|(c, s)| (c.to_string(), s.iter().map(|s| s.to_string()).collect())).collect()
}

// ---- Reading Markdown ---------------------------------------------------

#[test]
fn markdown_blocks_keep_their_text() {
    let text = "---\ntitle: Harbour\n---\n\n# Chapter *One*\n\nThe ship came in on the *evening* tide,\nlate.\n\n## Dockside ##\n\nSetext\n======\n\nAnother\n------\n\n> A letter,\n> two lines.\n>\n> Signed.\n\n***\n\n* * *\n\n#\n\n⁂\n\n- a list\n- of things\n";
    let doc = read_markdown(text);
    assert_eq!(
        doc.blocks,
        vec![
            block(Heading(1), "Chapter *One*"),
            block(Paragraph, "The ship came in on the *evening* tide,\nlate."),
            block(Heading(2), "Dockside"),
            block(Heading(1), "Setext"),
            block(Heading(2), "Another"),
            block(Quote, "A letter,\ntwo lines."),
            block(Quote, "Signed."),
            block(Paragraph, "***"),
            block(Paragraph, "* * *"),
            block(Paragraph, "#"),
            block(Paragraph, "⁂"),
            block(Paragraph, "- a list\n- of things"),
        ]
    );
    assert!(doc.footnotes.is_empty());
}

#[test]
fn markdown_centered_blocks_and_page_breaks() {
    let text = "Before.\n::: centered\nThe End\n\nFin\n:::\nAfter.\n\n\\newpage\n\nNext page.\n\u{c}\nLast.\n\n:::{.centered}\nOne\n:::\n";
    let doc = read_markdown(text);
    assert_eq!(
        doc.blocks,
        vec![
            block(Paragraph, "Before."),
            block(Centered, "The End"),
            block(Centered, "Fin"),
            block(Paragraph, "After."),
            block(PageBreak, ""),
            block(Paragraph, "Next page."),
            block(PageBreak, ""),
            block(Paragraph, "Last."),
            block(Centered, "One"),
        ]
    );
}

#[test]
fn markdown_unclosed_div_is_text() {
    let doc = read_markdown("::: centered\nNo end.\n");
    assert_eq!(doc.blocks, vec![block(Paragraph, "::: centered\nNo end.")]);
}

#[test]
fn markdown_footnotes() {
    let text =
        "It rained.[^rain] It poured.[^2]\n\n[^rain]: Of course.\n\n[^2]: A long note.\n\n    Its second paragraph.\n";
    let doc = read_markdown(text);
    assert_eq!(doc.blocks, vec![block(Paragraph, "It rained.[^rain] It poured.[^2]")]);
    assert_eq!(doc.footnotes["rain"], "Of course.");
    assert_eq!(doc.footnotes["2"], "A long note.\n\nIts second paragraph.");
}

#[test]
fn markdown_empty_and_frontmatter_only() {
    assert_eq!(read_markdown(""), SourceDoc::default());
    assert_eq!(read_markdown("---\ntitle: x\n---\n"), SourceDoc::default());
}

#[test]
fn an_opening_scene_break_is_not_frontmatter() {
    let text = "---\n\nOnce upon a time.\n\n---\n\nThen the end.\n";
    let plan = split(&read_markdown(text), &SplitRules::default());
    let prose: Vec<&str> = plan.chapters.iter().flat_map(|c| &c.scenes).map(|s| s.prose.as_str()).collect();
    assert_eq!(prose, ["Once upon a time.\n", "Then the end.\n"]);

    let all = |text: &str| read_markdown(text).blocks.iter().map(|b| b.text.clone()).collect::<Vec<_>>().join("|");
    // Prose with a colon would do for a YAML mapping, but for the blank line.
    for text in [
        "---\n\nShe thought: this is it.\n\n---\n\nThen the end.\n",
        "\u{feff}---\r\n\r\nShe thought: this is it.\r\n\r\n---\r\n\r\nThen the end.\r\n",
        "---\nShe thought nothing of it.\n\n---\n\nThen the end.\n",
        "---\n# Chapter 1\n\nShe thought.\n\n...\n\nThen the end.\n",
    ] {
        let read = all(text);
        assert!(read.contains("She thought") && read.contains("Then the end."), "{text:?}: {read}");
    }
    // Frontmatter still is.
    for text in [
        "---\ntitle: x\ntags:\n  - a\n\nauthor: y\n---\n\nText.\n",
        "---\r\ntitle: x\r\n---\r\nText.\r\n",
        "---\n# a comment\ntitle: x\n...\nText.\n",
        "---\n---\nText.\n",
    ] {
        assert_eq!(all(text), "Text.", "{text:?}");
    }
}

// ---- Plain text and break lines ------------------------------------------

#[test]
fn plain_text_of_markdown() {
    assert_eq!(plain("The *Arrival*"), "The Arrival");
    assert_eq!(plain("**Chapter\\*12**[^1]"), "Chapter*12");
    assert_eq!(plain("[The End]{.smallcaps}"), "The End");
    assert_eq!(plain("  one\n two  "), "one two");
    assert_eq!(plain("12\\. Done"), "12. Done");
}

#[test]
fn break_lines() {
    for text in ["***", "* * *", "---", "#", "⁂", "~", "•••", "\\*\\*\\*", "\\#", "# # #", "\\---"] {
        assert!(is_break_line(&block(Paragraph, text)), "{text}");
    }
    for text in ["§ § §", "~ ❦ ~", "(...)", "*", "o-o"] {
        let centered = is_break_line(&block(Centered, text));
        assert_eq!(centered, !text.contains('o'), "{text}");
    }
    for text in ["Hello", "**bold**!", "(...)", "-- 12 --", "*****************"] {
        assert!(!is_break_line(&block(Paragraph, text)), "{text}");
    }
    assert!(!is_break_line(&block(Centered, "12")));
    assert!(!is_break_line(&block(Heading(2), "***")));
    assert!(!is_break_line(&block(Quote, "***")));
}

// ---- Guessing -----------------------------------------------------------

#[test]
fn guesses_level_one_headings() {
    let d = doc(vec![block(Heading(1), "One"), block(Paragraph, "a"), block(Heading(1), "Two"), block(Paragraph, "b")]);
    let r = guess_rules(&d);
    assert_eq!(r.chapter, ChapterRule::Heading(1));
    assert!(r.scene_at_headings);
    assert!(!r.scene_at_breaks);
    assert!(!r.scene_at_page_breaks);
}

#[test]
fn guesses_level_two_under_a_title() {
    let d = doc(vec![
        block(Heading(1), "Harbour"),
        block(Heading(2), "One"),
        block(Paragraph, "a"),
        block(Paragraph, "***"),
        block(Heading(2), "Two"),
    ]);
    let r = guess_rules(&d);
    assert_eq!(r.chapter, ChapterRule::Heading(2));
    assert!(r.scene_at_breaks);
    assert!(!r.scene_at_page_breaks);
}

#[test]
fn guesses_chapter_lines() {
    let d = doc(vec![
        block(Centered, "CHAPTER ONE"),
        block(Paragraph, "a"),
        block(Paragraph, "Chapter 2"),
        block(Paragraph, "b"),
    ]);
    assert_eq!(guess_rules(&d).chapter, ChapterRule::Pattern("Chapter #".into()));
    let d = doc(vec![block(Paragraph, "1"), block(Paragraph, "a"), block(Paragraph, "II"), block(Paragraph, "b")]);
    assert_eq!(guess_rules(&d).chapter, ChapterRule::Pattern("#".into()));
    // One bare number isn't enough.
    let d = doc(vec![block(Paragraph, "1"), block(Paragraph, "a")]);
    let r = guess_rules(&d);
    assert_eq!(r.chapter, ChapterRule::Heading(1));
    assert!(r.scene_at_page_breaks);
}

#[test]
fn guesses_page_breaks_only_without_chapters() {
    let d = doc(vec![block(Paragraph, "a"), block(PageBreak, ""), block(Paragraph, "b")]);
    let r = guess_rules(&d);
    assert!(r.scene_at_page_breaks);
    let d = doc(vec![block(Heading(1), "Only"), block(Paragraph, "a"), block(PageBreak, ""), block(Paragraph, "b")]);
    let r = guess_rules(&d);
    assert_eq!(r.chapter, ChapterRule::Heading(1));
    assert!(!r.scene_at_page_breaks);
}

// ---- Splitting by headings ----------------------------------------------

#[test]
fn chapters_and_scenes_from_headings() {
    let text = "# One\n\n## Dockside\n\nThe ship came in.\n\n## The Inn\n\nMara slept.\n\n# Two\n\nRain.\n\n***\n\nMore rain.\n\n#\n\nSun.\n\n# Three: *The End*\n\nIt ended.\n";
    let plan = split(&read_markdown(text), &SplitRules::default());
    assert_eq!(
        outline(&plan),
        owned(&[
            ("One", &["Dockside", "The Inn"]),
            ("Two", &["Two – 1", "Two – 2", "Two – 3"]),
            ("Three: The End", &["Three: The End"])
        ])
    );
    assert_eq!(plan.chapters[0].scenes[0].prose, "The ship came in.\n");
    assert_eq!(plan.chapters[1].scenes[1].prose, "More rain.\n");
    assert_eq!(plan.chapters[1].scenes[2].prose, "Sun.\n");
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    assert_eq!(plan.scene_count(), 6);
}

#[test]
fn scene_headings_off_keeps_them_in_the_prose() {
    let text = "# One\n\n## Dockside\n\nThe ship came in.\n\n### Later\n\nNight.\n";
    let r = SplitRules { scene_at_headings: false, ..SplitRules::default() };
    let plan = split(&read_markdown(text), &r);
    assert_eq!(outline(&plan), owned(&[("One", &["One"])]));
    assert_eq!(plan.chapters[0].scenes[0].prose, "## Dockside\n\nThe ship came in.\n\n### Later\n\nNight.\n");
    // With scenes at level 2, a level-3 heading is the first level inside a scene.
    let plan = split(&read_markdown(text), &SplitRules::default());
    assert_eq!(plan.chapters[0].scenes[0].prose, "The ship came in.\n\n## Later\n\nNight.\n");
}

#[test]
fn breaks_off_keeps_break_lines() {
    let text = "# One\n\nA.\n\n***\n\nB.\n";
    let r = SplitRules { scene_at_breaks: false, ..SplitRules::default() };
    let plan = split(&read_markdown(text), &r);
    assert_eq!(outline(&plan), owned(&[("One", &["One"])]));
    assert_eq!(plan.chapters[0].scenes[0].prose, "A.\n\n***\n\nB.\n");
}

#[test]
fn headings_above_the_chapters_are_parts() {
    let text = "## Prologue\n\nBefore.\n\n# Part One\n\n## Chapter A\n\nText.\n\n## Chapter B\n\nText.\n\n\
                # Part Two\n\nAn epigraph.\n\n## Chapter C\n\nMore.\n\n# Part Three\n";
    let doc = read_markdown(text);
    let r = guess_rules(&doc);
    assert_eq!(r.chapter, ChapterRule::Heading(2), "“Part One” and so on aren't chapters");
    let plan = split(&doc, &r);
    let titles: Vec<&str> = plan.chapters.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Prologue", "Chapter A", "Chapter B", "Part Two", "Chapter C"]);
    let section = |title: &str, chapters| PlannedSection { title: title.into(), up: 1, chapters };
    assert_eq!(plan.sections, [section("Part One", 1..3), section("Part Two", 3..5)]);
    assert_eq!(plan.warnings, ["1 part with no chapters was left out: “Part Three”."]);
}

#[test]
fn a_novel_without_parts_leaves_their_headings_out() {
    let text = "# Part One\n\n## Chapter A\n\nText.\n\n# Part Two\n\n## Chapter B\n\nMore.\n";
    let plan = split(&read_markdown(text), &SplitRules { parts: false, ..rules(ChapterRule::Heading(2)) });
    assert_eq!(plan.chapters.len(), 2);
    assert_eq!(plan.sections, []);
    assert_eq!(plan.warnings, vec!["2 headings above the chapters’ level were left out: “Part One”, “Part Two”."]);
}

#[test]
fn one_heading_over_everything_is_the_title() {
    let plan = split(&read_markdown("# Harbour\n\n## One\n\nText.\n\n## Two\n\nMore.\n"), &rules(ChapterRule::Heading(2)));
    assert_eq!(plan.sections, []);
    assert_eq!(plan.warnings, ["1 heading above the chapters’ level was left out: “Harbour”."]);
    let plan = split(&read_markdown("# Part One\n\n## One\n\nText.\n"), &rules(ChapterRule::Heading(2)));
    assert_eq!(plan.sections.len(), 1, "unless it says it's a part");
}

#[test]
fn text_before_the_first_chapter() {
    let text = "Dedication: for M.\n\n# One\n\nText.\n";
    let plan = split(&read_markdown(text), &SplitRules::default());
    assert_eq!(outline(&plan), owned(&[("Front matter", &["Front matter"]), ("One", &["One"])]));
    assert_eq!(plan.chapters[0].scenes[0].prose, "Dedication: for M.\n");
    assert_eq!(plan.warnings, vec!["The text before the first chapter became a chapter, “Front matter”."]);
}

#[test]
fn no_chapters_at_all() {
    let text = "A.\n\n***\n\nB.\n";
    let plan = split(&read_markdown(text), &SplitRules::default());
    assert_eq!(outline(&plan), owned(&[("Chapter 1", &["Chapter 1 – 1", "Chapter 1 – 2"])]));
    assert_eq!(plan.warnings, vec!["No chapter starts were found, so everything is one chapter."]);
    assert_eq!(split(&SourceDoc::default(), &SplitRules::default()), ImportPlan::default());
}

#[test]
fn empty_scenes_and_chapters_are_dropped() {
    // Breaks in a row, a break right after the heading, a scene heading with
    // nothing under it, and a chapter with no text.
    let text = "# One\n\n***\n\nA.\n\n***\n\n***\n\n## Empty\n\n## Full\n\nB.\n\n***\n\n# Two\n\n# Three\n\nC.\n";
    let plan = split(&read_markdown(text), &SplitRules::default());
    assert_eq!(outline(&plan), owned(&[("One", &["One – 1", "Full"]), ("Three", &["Three"])]));
    assert_eq!(plan.warnings, vec!["1 chapter without text was left out: “Two”."]);
}

#[test]
fn a_heading_before_any_chapter_with_no_text_leaves_nothing() {
    let doc = doc(vec![block(Heading(2), "Stray"), block(Heading(1), "One"), block(Paragraph, "A.")]);
    let plan = split(&doc, &SplitRules::default());
    assert_eq!(outline(&plan), owned(&[("One", &["One"])]));
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
}

#[test]
fn page_breaks_start_scenes_only_when_asked() {
    let d = doc(vec![block(Heading(1), "One"), block(Paragraph, "A."), block(PageBreak, ""), block(Paragraph, "B.")]);
    let plan = split(&d, &SplitRules::default());
    assert_eq!(plan.chapters[0].scenes.len(), 1);
    assert_eq!(plan.chapters[0].scenes[0].prose, "A.\n\nB.\n");
    let r = SplitRules { scene_at_page_breaks: true, ..SplitRules::default() };
    let plan = split(&d, &r);
    assert_eq!(outline(&plan), owned(&[("One", &["One – 1", "One – 2"])]));
}

#[test]
fn centered_breaks_and_centered_text() {
    let d = doc(vec![
        block(Heading(1), "One"),
        block(Paragraph, "A."),
        block(Centered, "~ ❦ ~"),
        block(Paragraph, "B."),
        block(Centered, "The End"),
        block(Centered, "*Fin*"),
    ]);
    let plan = split(&d, &SplitRules::default());
    assert_eq!(plan.chapters[0].scenes.len(), 2);
    assert_eq!(plan.chapters[0].scenes[1].prose, "B.\n\n::: centered\nThe End\n\n*Fin*\n:::\n");
}

#[test]
fn quotes_become_one_block_quote() {
    let d = doc(vec![
        block(Heading(1), "One"),
        block(Quote, "Dear Mara,\\\ncome home."),
        block(Quote, "Your father."),
        block(Paragraph, "She burned it."),
        block(Quote, "Epilogue."),
    ]);
    let plan = split(&d, &SplitRules::default());
    assert_eq!(
        plan.chapters[0].scenes[0].prose,
        "> Dear Mara,\\\n> come home.\n>\n> Your father.\n\nShe burned it.\n\n> Epilogue.\n"
    );
}

// ---- Splitting by patterns ----------------------------------------------

#[test]
fn chapters_from_a_pattern() {
    let d = doc(vec![
        block(Paragraph, "Title page"),
        block(Centered, "CHAPTER ONE"),
        block(Paragraph, "A."),
        block(Paragraph, "Chapter 2: The Storm"),
        block(Paragraph, "B."),
        block(Heading(2), "Chapter III"),
        block(Paragraph, "C."),
        block(Quote, "Chapter 4"),
    ]);
    let plan = split(&d, &rules(ChapterRule::Pattern("Chapter #".into())));
    assert_eq!(
        outline(&plan),
        owned(&[
            ("Front matter", &["Front matter"]),
            ("CHAPTER ONE", &["CHAPTER ONE"]),
            ("Chapter 2: The Storm", &["Chapter 2: The Storm"]),
            ("Chapter III", &["Chapter III"]),
        ])
    );
    // A quote never starts a chapter.
    assert_eq!(plan.chapters[3].scenes[0].prose, "C.\n\n> Chapter 4\n");
}

#[test]
fn a_subtitle_under_a_chapter_line() {
    let d = doc(vec![
        block(Centered, "Chapter 12"),
        block(Centered, "*The Return*"),
        block(Paragraph, "Text."),
        block(Centered, "Chapter 13"),
        block(Centered, "A centered line that is far too long to be any chapter's subtitle, really."),
        block(Centered, "Chapter 14"),
        block(Centered, "***"),
        block(Paragraph, "More."),
    ]);
    let plan = split(&d, &rules(ChapterRule::Pattern("Chapter #".into())));
    assert_eq!(
        outline(&plan),
        owned(&[
            ("Chapter 12: The Return", &["Chapter 12: The Return"]),
            ("Chapter 13", &["Chapter 13"]),
            ("Chapter 14", &["Chapter 14"])
        ])
    );
    assert_eq!(plan.chapters[0].scenes[0].prose, "Text.\n");
}

#[test]
fn a_heading_subtitle_only_when_headings_are_not_scenes() {
    let d = doc(vec![block(Paragraph, "Chapter 1"), block(Heading(2), "Arrival"), block(Paragraph, "Text.")]);
    let plan = split(&d, &rules(ChapterRule::Pattern("Chapter #".into())));
    assert_eq!(outline(&plan), owned(&[("Chapter 1", &["Arrival"])]));
    let mut r = rules(ChapterRule::Pattern("Chapter #".into()));
    r.scene_at_headings = false;
    let plan = split(&d, &r);
    assert_eq!(outline(&plan), owned(&[("Chapter 1: Arrival", &["Chapter 1: Arrival"])]));
}

#[test]
fn bare_numbers_as_chapters() {
    let d = doc(vec![
        block(Centered, "1"),
        block(Paragraph, "A."),
        block(Paragraph, "\\#"),
        block(Paragraph, "B."),
        block(Centered, "II"),
        block(Paragraph, "1\\. Not a chapter, a list."),
    ]);
    let r = guess_rules(&d);
    assert_eq!(r.chapter, ChapterRule::Pattern("#".into()));
    assert!(r.scene_at_breaks);
    let plan = split(&d, &r);
    assert_eq!(outline(&plan), owned(&[("1", &["1 – 1", "1 – 2"]), ("II", &["II"])]));
    assert_eq!(plan.chapters[1].scenes[0].prose, "1\\. Not a chapter, a list.\n");
}

#[test]
fn pattern_headings_are_scenes_and_kept_headings_are_level_two() {
    let d = doc(vec![
        block(Paragraph, "Chapter 1"),
        block(Heading(1), "Morning"),
        block(Paragraph, "A."),
        block(Heading(3), "Evening"),
        block(Paragraph, "B."),
    ]);
    let plan = split(&d, &rules(ChapterRule::Pattern("Chapter #".into())));
    assert_eq!(outline(&plan), owned(&[("Chapter 1", &["Morning", "Evening"])]));
    let mut r = rules(ChapterRule::Pattern("Chapter #".into()));
    r.scene_at_headings = false;
    let plan = split(&d, &r);
    // The first heading is a subtitle now; the other stays, from `##` down.
    assert_eq!(outline(&plan), owned(&[("Chapter 1: Morning", &["Chapter 1: Morning"])]));
    assert_eq!(plan.chapters[0].scenes[0].prose, "A.\n\n#### Evening\n\nB.\n");
}

// ---- Footnotes ----------------------------------------------------------

#[test]
fn footnotes_are_renumbered_per_scene() {
    let text = "# One\n\nA.[^b] B.[^a] Again.[^b] Missing.[^zz] Escaped \\[^a].\n\n***\n\nC.[^a]\n\n[^a]: Note A.\n\n[^b]: Note B,\n\n    in two paragraphs.\n\n[^c]: Never used.\n";
    let plan = split(&read_markdown(text), &SplitRules::default());
    let scenes = &plan.chapters[0].scenes;
    assert_eq!(
        scenes[0].prose,
        "A.[^1] B.[^2] Again.[^1] Missing.[^zz] Escaped \\[^a].\n\n[^1]: Note B,\n\n    in two paragraphs.\n\n[^2]: Note A.\n"
    );
    assert_eq!(scenes[1].prose, "C.[^1]\n\n[^1]: Note A.\n");
    assert_eq!(plan.warnings, vec!["1 footnote no text refers to was left out."]);
}

#[test]
fn footnote_refs_scan() {
    let refs = footnote_refs("a[^1] b\\[^2] c[^x y] d[^] e[^long-label]");
    let labels: Vec<&str> = refs.iter().map(|(_, l)| *l).collect();
    assert_eq!(labels, vec!["1", "long-label"]);
}
