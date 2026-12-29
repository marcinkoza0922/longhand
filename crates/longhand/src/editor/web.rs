//! Web destinations in Notes and Research. Ranges point into the current page.
use std::ops::Range;

use gpui_kit::component::input::InputHitArea;
use gpui_kit::*;
use pulldown_cmark::{Event, Parser, Tag};
use url::Url;

use super::SceneEditor;

const LIMIT: usize = 8192;

pub(super) struct Link {
    pub range: Range<usize>,
    address: Range<usize>,
}

fn browser_url(raw: &str) -> Option<Url> {
    if raw.len() > LIMIT || raw.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return None;
    }
    let (scheme, rest) = raw.split_once("://")?;
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        || rest.starts_with(['/', '?', '#'])
    {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    (url.has_host() && url.as_str().len() <= LIMIT).then_some(url)
}

fn destination(text: &str, span: Range<usize>, dest: &str, marker: &str) -> Option<Range<usize>> {
    browser_url(dest)?;
    let source = text.get(span.clone())?;
    let tail = source.split_once(marker)?.1.trim_start();
    let tail = tail.strip_prefix('<').unwrap_or(tail);
    let start = span.end - tail.len();
    tail.starts_with(dest).then_some(start..start + dest.len())
}

pub(super) fn scan(text: &str) -> Vec<Link> {
    let mut links = Vec::new();
    let parser = Parser::new(text);
    let mut skip = Vec::new();
    let mut definitions = std::collections::HashMap::new();
    for (_, def) in parser.reference_definitions().iter() {
        skip.push(def.span.clone());
        if let Some(address) = destination(text, def.span.clone(), &def.dest, "]:") {
            definitions.insert(def.span.start, address.clone());
            links.push(Link {
                range: address.clone(),
                address,
            });
        }
    }
    let mut events = parser.into_offset_iter();
    let mut covered = 0;
    while let Some((event, range)) = events.next() {
        if range.start < covered {
            continue;
        }
        if let Event::Start(Tag::Link { dest_url, id, .. }) = event {
            let address = if id.is_empty() {
                let marker = if text.get(range.clone()).is_some_and(|s| s.starts_with('<')) {
                    "<"
                } else {
                    "]("
                };
                destination(text, range.clone(), &dest_url, marker)
            } else {
                events
                    .reference_definitions()
                    .get(&id)
                    .and_then(|def| definitions.get(&def.span.start))
                    .cloned()
            };
            if let Some(address) = address {
                links.push(Link {
                    range: range.clone(),
                    address,
                });
            }
        } else if !matches!(
            event,
            Event::Code(_)
                | Event::Start(Tag::CodeBlock(_) | Tag::Image { .. })
                | Event::Html(_)
                | Event::InlineHtml(_)
        ) {
            continue;
        }
        covered = range.end;
        skip.push(range);
    }
    skip.sort_unstable_by_key(|r| r.start);
    let mut start = 0;
    let mut depth = 0;
    for range in skip {
        bare(text, start..range.start, &mut links, &mut depth);
        start = start.max(range.end);
    }
    bare(text, start..text.len(), &mut links, &mut depth);
    links.sort_unstable_by_key(|l| l.range.start);
    links
}

// Unresolved reference labels (including after parser expansion exhaustion)
// must never become bare links, even if they spell another address.
fn bare(text: &str, range: Range<usize>, links: &mut Vec<Link>, depth: &mut usize) {
    let Some(source) = text.get(range.clone()) else {
        return;
    };
    let mut end = 0;
    for (i, ch) in source.char_indices() {
        if ch == '\n' && source.get(..i).is_some_and(|s| s.ends_with('\n')) {
            *depth = 0;
        }
        if ch == '[' {
            *depth += 1;
        }
        if ch == ']' {
            *depth = depth.saturating_sub(1);
        }
        if *depth != 0 || i < end || !matches!(ch, 'h' | 'H') {
            continue;
        }
        if source
            .get(..i)
            .and_then(|s| s.chars().next_back())
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            continue;
        }
        let Some(tail) = source.get(i..) else {
            continue;
        };
        if ![7, 8].into_iter().any(|n| {
            tail.get(..n).is_some_and(|s| {
                s.eq_ignore_ascii_case("http://") || s.eq_ignore_ascii_case("https://")
            })
        }) {
            continue;
        }
        let token = tail
            .split(|c: char| c.is_whitespace() || "<>“”‘’\"[]".contains(c))
            .next()
            .unwrap_or_default();
        end = i + token.len();
        let mut raw = token.trim_end_matches(['.', ',', '!', '?', ':', ';', '\'', '}']);
        let extra = raw
            .matches(')')
            .count()
            .saturating_sub(raw.matches('(').count());
        for _ in 0..extra {
            raw = raw.strip_suffix(')').unwrap_or(raw);
        }
        if browser_url(raw).is_some() {
            let start = range.start + i;
            let address = start..start + raw.len();
            links.push(Link {
                range: address.clone(),
                address,
            });
        }
    }
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = scene_editor, no_json, no_register)]
pub(super) enum WebAction {
    Open,
    Copy,
    Edit,
}

impl SceneEditor {
    pub(crate) fn enable_web_links(&mut self, cx: &mut Context<Self>) {
        self.web = Some(scan(&self.text));
        self.restyle(cx);
    }

    pub(super) fn web_at(&self, at: usize) -> Option<&Link> {
        let links = self.web.as_ref()?;
        let link = links.get(links.partition_point(|l| l.range.end <= at))?;
        link.range.contains(&at).then_some(link)
    }

    pub(super) fn web_menu(&self) -> Vec<(SharedString, Box<dyn Action>)> {
        vec![
            ("Open in browser".into(), Box::new(WebAction::Open)),
            ("Copy link address".into(), Box::new(WebAction::Copy)),
            ("Edit link address".into(), Box::new(WebAction::Edit)),
        ]
    }

    pub(super) fn on_web_action(
        &mut self,
        action: &WebAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(link) = self.web_at(self.state.read(cx).selected_range().start) else {
            return;
        };
        let Some(raw) = self.text.get(link.address.clone()) else {
            return;
        };
        match action {
            WebAction::Open => {
                if let Some(url) = browser_url(raw) {
                    cx.open_url(url.as_str());
                }
            }
            WebAction::Copy => cx.write_to_clipboard(ClipboardItem::new_string(raw.to_owned())),
            WebAction::Edit => self.select_range(link.address.clone(), window, cx),
        }
    }

    pub(super) fn web_hit(&self, position: Point<Pixels>, cx: &App) -> Option<&str> {
        self.web.as_ref()?;
        if !self.visibility.links() {
            return None;
        }
        let state = self.state.read(cx);
        let InputHitArea::Text { offset, .. } = state.hit_test(position)?.area else {
            return None;
        };
        let before = super::links::prev_boundary(&self.text, offset)..offset;
        let after = offset..super::links::next_boundary(&self.text, offset);
        [before, after].into_iter().find_map(|glyph| {
            let link = self.web_at(glyph.start)?;
            if glyph.is_empty() || !state.range_to_bounds(&glyph)?.contains(&position) {
                return None;
            }
            self.text.get(link.address.clone())
        })
    }

    pub(super) fn open_web_at(&self, position: Point<Pixels>, cx: &mut App) -> bool {
        let Some(url) = self.web_hit(position, cx).and_then(browser_url) else {
            return false;
        };
        cx.open_url(url.as_str());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{LIMIT, browser_url, scan};

    #[test]
    fn prose_and_markdown() {
        let text = "See (HTTP://Example.org/a(b)). [map](https://site.net/path \"Map\") <https://example.org> [a][x] [x][] [x]\n\n[x]: https://source.org";
        let found = scan(text);
        let addresses: Vec<_> = found.iter().map(|l| &text[l.address.clone()]).collect();
        assert_eq!(
            addresses,
            [
                "HTTP://Example.org/a(b)",
                "https://site.net/path",
                "https://example.org",
                "https://source.org",
                "https://source.org",
                "https://source.org",
                "https://source.org"
            ]
        );
    }

    #[test]
    fn ignore_non_links() {
        assert!(scan("file:///tmp ftp://example.org [https://bad.org](javascript:bad) `https://code.org` ![image](https://image.org) [https://fake.org][missing]").is_empty());
    }

    #[test]
    fn expansion_exhaustion_never_promotes_a_label() {
        let text = format!(
            "{}\n\n[x]: https://source.org/{}",
            "[https://fake.org][x] ".repeat(500),
            "a".repeat(4000)
        );
        let found = scan(&text);
        assert!(found.len() > 1 && found.len() < 500);
        assert!(found.iter().all(|l| l.address == found[0].address));
        let last = text.rfind("https://fake").unwrap();
        assert!(!found.iter().any(|l| l.range.contains(&last)));
    }

    #[test]
    fn both_byte_limits() {
        let exact = format!("https://example.org/{}", "a".repeat(LIMIT - 20));
        assert_eq!(exact.len(), LIMIT);
        assert!(browser_url(&exact).is_some());
        assert!(browser_url(&(exact + "a")).is_none());
        let unicode = format!("https://example.org/{}", "é".repeat(1500));
        assert!(unicode.len() < LIMIT && browser_url(&unicode).is_none());
    }
}
