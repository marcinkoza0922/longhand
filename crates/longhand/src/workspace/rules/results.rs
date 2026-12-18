//! Inspect individual matches and trace aggregate counts to sentences.
//! Build only one page of rows, even for a whole novel's phrase counts.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::rules::{Hit, Location, Totals};

use super::{Action, Panel, Results, Tab};
use crate::picker::{Picker, PickerItem};

const PAGE: usize = 12;

fn counted(count: usize, singular: &str, plural: &str) -> String {
    let unit = if count == 1 { singular } else { plural };
    format!("{count} {unit}")
}

impl Results {
    fn count(&self, tab: Tab) -> usize {
        match tab {
            Tab::Rules => 0,
            Tab::Matches => self.report.hits.len(),
            Tab::Totals => self.report.chapters.len() + self.report.scenes.len(),
            Tab::Words => self.frequencies.len(),
            Tab::Phrases => self.phrases.len(),
            Tab::Neighbours => self.neighbours.len(),
            Tab::Sentences => self.report.sentences.len(),
        }
    }

    fn frequency(&self, tab: Tab, index: usize) -> Option<(&str, &[usize])> {
        let (key, counts) = match tab {
            Tab::Words => (self.frequencies.get(index)?, &self.report.frequency),
            Tab::Phrases => (self.phrases.get(index)?, &self.report.frequency),
            Tab::Neighbours => (self.neighbours.get(index)?, &self.report.neighbours),
            Tab::Rules | Tab::Matches | Tab::Sentences | Tab::Totals => return None,
        };
        Some((key.as_str(), counts.get(key)?.as_slice()))
    }

    fn label(&self, tab: Tab, index: usize) -> Option<String> {
        let report = &self.report;
        match tab {
            Tab::Rules | Tab::Matches => None,
            Tab::Sentences => {
                let s = report.sentences.get(index)?;
                Some(format!("{}   ·   {}   ·   {}", counted(s.words, "word", "words"), s.location.scene, s.text))
            }
            Tab::Totals => {
                let row = |name: &str, stats: &Totals| {
                    format!(
                        "{name}   ·   {}   ·   {}   ·   {}",
                        counted(stats.words, "word", "words"),
                        counted(stats.sentences, "sentence", "sentences"),
                        counted(stats.hits, "match", "matches"),
                    )
                };
                if let Some((id, stats)) = report.chapters.iter().nth(index) {
                    return Some(row(&format!("Chapter · {id}"), stats));
                }
                let (id, stats) = report.scenes.iter().nth(index.checked_sub(report.chapters.len())?)?;
                Some(row(&format!("Scene · {id}"), stats))
            }
            Tab::Words | Tab::Phrases | Tab::Neighbours => {
                let (word, occurrences) = self.frequency(tab, index)?;
                Some(format!("{}   ·   {word}", occurrences.len()))
            }
        }
    }

    fn examples(&self, tab: Tab, index: usize) -> Vec<(PickerItem, Location)> {
        let report = &self.report;
        let example = |i: usize| {
            let sentence = report.sentences.get(i)?;
            Some((
                PickerItem::new(sentence.text.clone())
                    .detail(format!("{} · {}", sentence.location.scene, counted(sentence.words, "word", "words"))),
                sentence.location.clone(),
            ))
        };
        if let Some((_, occurrences)) = self.frequency(tab, index) {
            return occurrences.iter().copied().filter_map(example).collect();
        }
        if tab == Tab::Totals {
            let chapter = report.chapters.keys().nth(index);
            let scene = index
                .checked_sub(report.chapters.len())
                .and_then(|i| report.scenes.keys().nth(i));
            let matched: std::collections::BTreeSet<_> = self
                .drafts
                .iter()
                .filter(|d| Some(&d.scene) == scene || chapter.is_some() && d.chapter.as_ref() == chapter)
                .map(|d| &d.scene)
                .collect();
            return report
                .sentences
                .iter()
                .enumerate()
                .filter(|(_, s)| matched.contains(&s.location.scene))
                .filter_map(|(i, _)| example(i))
                .collect();
        }
        Vec::new()
    }
}

impl Panel {
    fn examples(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(results) = &self.results else { return };
        if self.tab == Tab::Sentences
            && let Some(sentence) = results.report.sentences.get(index)
        {
            return self.go(sentence.location.clone(), Action::Open, window, cx);
        }
        let (items, locations): (Vec<_>, Vec<_>) = results.examples(self.tab, index).into_iter().unzip();
        if items.is_empty() {
            self.message = "No sentences in this group.".into();
            return cx.notify();
        }
        let this = cx.entity().downgrade();
        Picker::open(
            "Source sentences",
            items,
            move |i, window, cx| {
                if let Some(at) = locations.get(i) {
                    // The workspace may have closed.
                    this.update(cx, |this, cx| this.go(at.clone(), Action::Open, window, cx))
                        .ok();
                }
            },
            window,
            cx,
        );
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(results) = &self.results else { return };
        let count = results.count(self.tab);
        let by = if self.tab == Tab::Matches { 1 } else { PAGE };
        if count == 0 {
            return;
        }
        self.selected = if forward {
            if self.selected + by >= count {
                0
            } else {
                self.selected + by
            }
        } else if self.selected == 0 {
            ((count - 1) / by) * by
        } else {
            self.selected.saturating_sub(by)
        };
        cx.notify();
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab == Tab::Rules {
            return;
        }
        match event.keystroke.key.as_str() {
            "left" | "pageup" | "k" => self.step(false, cx),
            "right" | "pagedown" | "j" => self.step(true, cx),
            "enter" if self.tab == Tab::Matches => {
                if let Some(hit) = self.results.as_ref().and_then(|r| r.report.hits.get(self.selected)) {
                    self.go(hit.location.clone(), Action::Open, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn match_view(&self, results: &Results, hit: &Hit, cx: &mut Context<Self>) -> AnyElement {
        let at = hit.location.clone();
        let rule = results.settings.rules.iter().find(|r| r.id == hit.rule);
        let title = rule.map_or_else(|| hit.rule.to_string(), |r| r.name.clone());
        let message = rule.map_or("", |r| r.message.as_str());
        let open = at.clone();
        let finding = at.clone();
        let mut actions = h_flex()
            .gap_1()
            .flex_wrap()
            .child(
                div().debug_selector(|| "rule-open".into()).child(
                    Button::new("rule-open")
                        .small()
                        .primary()
                        .label("Open passage")
                        .on_click(cx.listener(move |p, _, w, cx| p.go(open.clone(), Action::Open, w, cx))),
                ),
            )
            .child(
                div().debug_selector(|| "rule-ignore".into()).child(
                    Button::new("rule-ignore")
                        .small()
                        .outline()
                        .label("Ignore this occurrence")
                        .on_click(cx.listener(|p, _, w, cx| p.ignore(w, cx))),
                ),
            )
            .child(
                Button::new("rule-finding")
                    .small()
                    .outline()
                    .label("New finding…")
                    .on_click(cx.listener(move |p, _, w, cx| p.go(finding.clone(), Action::Finding, w, cx))),
            );
        if let Some(replacement) = hit.replacement.clone() {
            actions = actions.child(
                div().debug_selector(|| "rule-suggest".into()).child(
                    Button::new("rule-suggest")
                        .small()
                        .outline()
                        .label(format!("Suggest “{replacement}”"))
                        .on_click(cx.listener(move |p, _, w, cx| {
                            p.go(at.clone(), Action::Suggest(replacement.clone()), w, cx)
                        })),
                ),
            );
        }
        let scene_label = |id: &longhand_core::Slug| {
            self.workspace.upgrade().map_or_else(|| id.to_string(), |ws| ws.read(cx).scene_label(id))
        };
        let mut page = v_flex()
            .gap_2()
            .child(
                div()
                    .font_semibold()
                    .child(format!("{title}   ·   {}", scene_label(&hit.location.scene))),
            )
            .when(!message.is_empty(), |p| p.child(message.to_owned()))
            .child(div().font_semibold().child(hit.matched.clone()))
            .child(hit.context.clone())
            .child(actions);
        if !hit.related.is_empty() {
            page = page.child("Earlier occurrences in this window");
            for (i, at) in hit.related.iter().cloned().enumerate() {
                page = page.child(
                    Button::new(("related", i))
                        .small()
                        .ghost()
                        .label(format!("{}   ·   {}", scene_label(&at.scene), at.quote))
                        .on_click(cx.listener(move |p, _, w, cx| p.go(at.clone(), Action::Open, w, cx))),
                );
            }
        }
        page.into_any_element()
    }

    pub(super) fn results_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(results) = &self.results else {
            return div().into_any_element();
        };
        let report = &results.report;
        let count = results.count(self.tab);
        let end = if self.tab == Tab::Matches {
            self.selected + 1
        } else {
            (self.selected + PAGE).min(count)
        };
        let label = if count == 0 {
            "No results".into()
        } else if self.tab == Tab::Matches {
            format!("{} of {count}", self.selected + 1)
        } else {
            format!("{}–{end} of {count}", self.selected + 1)
        };
        let words: usize = report.scenes.values().map(|s| s.words).sum();
        let heading = h_flex()
            .flex_wrap()
            .gap_2()
            .child(format!(
                "{}  ·  {}  ·  {}",
                counted(report.scenes.len(), "scene", "scenes"),
                counted(words, "word", "words"),
                counted(report.hits.len(), "match", "matches")
            ))
            .child(div().flex_1())
            .child(label)
            .child(
                Button::new("previous")
                    .small()
                    .outline()
                    .label("Previous")
                    .disabled(count == 0)
                    .on_click(cx.listener(|p, _, _, cx| p.step(false, cx))),
            )
            .child(
                Button::new("next")
                    .small()
                    .outline()
                    .label("Next")
                    .disabled(count == 0)
                    .on_click(cx.listener(|p, _, _, cx| p.step(true, cx))),
            );
        let mut body = div()
            .debug_selector(|| "rules-report".into())
            .flex_1()
            .min_h_0()
            .pr_3();
        if self.tab == Tab::Matches
            && let Some(hit) = report.hits.get(self.selected)
        {
            body = body.child(self.match_view(results, hit, cx));
        } else if count == 0 {
            body = body.child("There are no matches in this scope.");
        } else {
            for i in self.selected..end {
                if let Some(label) = results.label(self.tab, i) {
                    body = body.child(
                        div()
                            .id(("rule-stat", i))
                            .debug_selector(move || format!("rule-stat-{i}"))
                            .py_1()
                            .cursor_pointer()
                            .hover(|s| s.bg(cx.theme().list_hover))
                            .child(label)
                            .on_click(cx.listener(move |panel, _, window, cx| panel.examples(i, window, cx))),
                    );
                }
            }
        }
        v_flex()
            .size_full()
            .text_sm()
            .gap_2()
            .child(heading)
            .child(body.overflow_y_scrollbar().id(("rules-report", self.selected)))
            .child(div().text_xs().text_color(cx.theme().muted_foreground)
                .child("Unicode word and sentence boundaries in visible prose. Counts ignore case. Phrases have two or three words in a sentence. Repeated neighbours are identical adjacent words."))
            .into_any_element()
    }
}
