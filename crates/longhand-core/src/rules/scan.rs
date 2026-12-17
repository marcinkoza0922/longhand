//! Word windows run across scenes of a book. Statistics keep the precise
//! sentences behind counts, so the writer can read an example in context.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

use super::{Draft, Hit, Kind, Location, Query, Rule, Rules, Slug, exceptions};
use crate::manuscript::visible::{VisibleParagraph, paragraphs};

#[derive(Default, Debug)]
pub struct Report {
    pub problems: Vec<String>,
    pub hits: Vec<Hit>,
    pub scenes: BTreeMap<Slug, Totals>,
    pub chapters: BTreeMap<Slug, Totals>,
    pub sentences: Vec<Sentence>,
    /// Lowercased words and adjacent two- and three-word phrases.
    /// Each occurrence points into sentences, including repeated uses in one sentence.
    pub frequency: BTreeMap<String, Vec<usize>>,
    pub neighbours: BTreeMap<String, Vec<usize>>,
}

#[derive(Default, Clone, Debug)]
pub struct Totals {
    pub words: usize,
    pub sentences: usize,
    pub hits: usize,
}

#[derive(Debug)]
pub struct Sentence {
    pub location: Location,
    pub text: String,
    pub words: usize,
}

struct Matcher<'a> {
    rule: &'a Rule,
    query: Query,
    recent: VecDeque<(usize, Location)>,
}

struct Scene<'a> {
    draft: &'a Draft,
    revision: blake3::Hash,
    ignored: BTreeMap<Slug, BTreeSet<(usize, usize)>>,
}

impl Scene<'_> {
    fn location(&self, para: &VisibleParagraph, range: Range<usize>) -> Option<Location> {
        let range = para.source(range)?;
        Some(Location {
            scene: self.draft.scene.clone(), quote: self.draft.prose.get(range.clone())?.into(),
            range, revision: self.revision,
        })
    }
}

pub fn scan(rules: &Rules, drafts: &[Draft]) -> Report {
    analyze(rules, drafts, true)
}

/// Datasets and live checks only need rule matches, not the full vocabulary.
pub fn matches(rules: &Rules, drafts: &[Draft]) -> Report {
    analyze(rules, drafts, false)
}

fn analyze(rules: &Rules, drafts: &[Draft], statistics: bool) -> Report {
    let mut report = Report { problems: rules.problems(), ..Report::default() };
    let mut ids = BTreeSet::new();
    let mut matchers: Vec<_> = rules.rules.iter()
        .filter(|rule| rule.enabled && ids.insert(&rule.id))
        .filter_map(|rule| Some(Matcher { rule, query: rule.compile().ok()?, recent: VecDeque::new() }))
        .collect();
    let mut book = None;
    if !statistics && matchers.is_empty() {
        return report;
    }
    let mut offset = 0;
    for draft in drafts {
        if book != draft.book.as_ref() {
            for m in &mut matchers {
                m.recent.clear();
            }
            offset = 0;
            book = draft.book.as_ref();
        }
        let scene = Scene { draft, revision: blake3::hash(draft.prose.as_bytes()), ignored: exceptions(rules, draft) };
        let mut totals = Totals::default();
        for para in paragraphs(&draft.prose) {
            let starts: Vec<_> = para.text.unicode_word_indices().map(|(ix, _)| ix).collect();
            let first = report.hits.len();
            for m in &mut matchers {
                m.collect(&scene, &para, offset, &starts, &mut report.hits);
            }
            report.hits.get_mut(first..).expect("just appended").sort_by_key(|hit| hit.location.range.start);
            totals.hits += report.hits.len() - first;
            totals.words += starts.len();
            if statistics {
                totals.sentences += report.sentences_in(&scene, &para);
            }
            offset += starts.len();
        }
        if let Some(id) = &draft.chapter {
            let chapter = report.chapters.entry(id.clone()).or_default();
            chapter.words += totals.words;
            chapter.hits += totals.hits;
            chapter.sentences += totals.sentences;
        }
        report.scenes.insert(draft.scene.clone(), totals);
    }
    report
}

impl Matcher<'_> {
    fn collect(&mut self, scene: &Scene, para: &VisibleParagraph, offset: usize, starts: &[usize], out: &mut Vec<Hit>) {
        let rule = self.rule;
        let found = if rule.kind == Kind::Repetition {
            self.query.overlapping(&para.text)
        } else {
            self.query.find(&para.text)
        };
        for range in found {
            let Some(matched) = para.text.get(range.clone()) else { continue };
            let Some(location) = scene.location(para, range.clone()) else { continue };
            if scene.ignored.get(&rule.id).is_some_and(|set| set.contains(&(location.range.start, location.range.end))) {
                continue;
            }
            let preferred = rule.preferred.as_ref().map(|s| self.query.replacement(&para.text, &range, s));
            if preferred.as_deref() == Some(matched) {
                continue;
            }
            let word_offset = offset + starts.partition_point(|i| *i < range.start);
            let mut related = Vec::new();
            if rule.kind == Kind::Repetition {
                let window = rule.window_words.unwrap_or_default();
                let limit = rule.max_occurrences.unwrap_or_default();
                while self.recent.front().is_some_and(|(at, _)| word_offset.saturating_sub(*at) >= window) {
                    self.recent.pop_front();
                }
                let over = self.recent.len() >= limit;
                if over {
                    related.extend(self.recent.iter().rev().take(100).rev().map(|(_, loc)| loc.clone()));
                }
                self.recent.push_back((word_offset, location.clone()));
                if !over {
                    continue;
                }
            }
            let start = para.text.floor_char_boundary(range.start.saturating_sub(64));
            let end = para.text.ceil_char_boundary((range.end + 96).min(para.text.len()));
            let context = para.text.get(start..end).unwrap_or(matched).to_owned();
            let replacement = preferred.filter(|_| location.quote == matched);
            out.push(Hit {
                rule: rule.id.clone(), location, word_offset, matched: matched.into(), context, related, replacement,
            });
        }
    }
}

impl Report {
    fn sentences_in(&mut self, scene: &Scene, para: &VisibleParagraph) -> usize {
        let start = self.sentences.len();
        for (at, sentence) in para.text.split_sentence_bound_indices() {
            let text = sentence.trim();
            let from = at + sentence.len() - sentence.trim_start().len();
            let Some(location) = scene.location(para, from..from + text.len()) else { continue };
            let words: Vec<_> = text.unicode_words().map(str::to_lowercase).collect();
            if words.is_empty() { continue; }
            let index = self.sentences.len();
            for n in 1..=3 {
                for phrase in words.windows(n) {
                    self.frequency.entry(phrase.join(" ")).or_default().push(index);
                }
            }
            for pair in words.windows(2) {
                if let [a, b] = pair && a == b {
                    self.neighbours.entry(a.clone()).or_default().push(index);
                }
            }
            self.sentences.push(Sentence { location, text: text.into(), words: words.len() });
        }
        self.sentences.len() - start
    }
}
