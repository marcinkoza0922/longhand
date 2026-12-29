//! Web destinations in Notes and Research. Ranges point into the current page.
use std::ops::Range;

use gpui_kit::component::input::InputHitArea;
use gpui_kit::*;
use longhand_core::markdown::{spans_with_web, web::Format};
use super::SceneEditor;
use longhand_core::note::bookmark::browser_url;
#[cfg(test)] use longhand_core::note::bookmark::LIMIT;

pub(super) struct Link {
    pub range: Range<usize>,
    address: Range<usize>,
    target: std::sync::Arc<longhand_core::web::WebAddress>,
}

fn scan(text: &str, format: Format) -> (Vec<longhand_core::markdown::Span>, Vec<Link>) {
    let (spans, input) = spans_with_web(text, format);
    let links = input.editor_links(text).into_iter().map(|hit| Link {
        range: hit.range,
        address: hit.target.destination.clone(),
        target: hit.target.address.clone(),
    }).collect();
    (spans, links)
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = scene_editor, no_json, no_register)]
pub(super) enum WebAction {
    Open,
    Copy,
    Edit,
}

impl SceneEditor {
    pub(super) fn scan_web(&mut self) {
        let format = if matches!(self.kind, super::ProseKind::PlainText) {
            Format::Literal
        } else {
            Format::Markdown
        };
        let (spans, links) = scan(&self.text, format);
        self.spans = spans;
        self.web = Some(links);
    }

    pub(crate) fn enable_web_links(&mut self, cx: &mut Context<Self>) {
        self.scan_web();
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
        let raw = link.target.supplied();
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
            Some(link.target.supplied())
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
    use super::{LIMIT, browser_url};

    fn scan(text: &str) -> Vec<super::Link> {
        super::scan(text, super::Format::Markdown).1
    }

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
    fn edit_the_outer_link_even_when_its_label_contains_the_same_address() {
        let text = "[![map](https://example.org)](https://example.org)";
        let found = scan(text);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].address.start, text.rfind("https").unwrap());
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
