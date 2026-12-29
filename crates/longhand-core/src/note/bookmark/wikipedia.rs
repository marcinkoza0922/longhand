//! Match a permanent link locally and inherit the article's section.
use super::{Bookmark, browser_url};
use url::Url;

pub struct Article {
    pub revision: Option<u64>,
    pub destination: Url,
}

struct Page {
    edition: String,
    title: String,
    article: Article,
}

impl Page {
    fn same_article(&self, other: &Self) -> bool {
        self.edition == other.edition && self.title == other.title
    }

    fn parse(raw: &str) -> Option<Self> {
        let url = browser_url(raw)?;
        let host = url.host_str()?.strip_suffix(".wikipedia.org")?;
        let edition = host.strip_suffix(".m").unwrap_or(host);
        if url.port().is_some()
            || edition.len() < 2
            || edition == "www"
            || !edition.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
        {
            return None;
        }
        let mut title = if url.path() == "/w/index.php" {
            None
        } else {
            Some(
                percent_encoding::percent_decode_str(url.path().strip_prefix("/wiki/")?)
                    .decode_utf8()
                    .ok()?
                    .into_owned(),
            )
        };
        let mut revision = None;
        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "title" if title.is_none() => title = Some(value.into_owned()),
                "oldid" if revision.is_none() && value.bytes().all(|b| b.is_ascii_digit()) => {
                    revision = Some(value.parse::<u64>().ok().filter(|id| *id > 0)?);
                }
                _ => return None,
            }
        }
        let title = title?.replace(' ', "_");
        if title.is_empty()
            || title.contains(['\u{fffd}', '#'])
            || title.chars().any(char::is_control)
        {
            return None;
        }
        Some(Self {
            edition: edition.to_owned(),
            title,
            article: Article {
                revision,
                destination: url,
            },
        })
    }
}

impl Bookmark {
    pub(super) fn keeps_article(&self, next: &Self) -> bool {
        Page::parse(&self.address)
            .zip(Page::parse(&next.address))
            .is_some_and(|(old, new)| old.same_article(&new) && new.article.revision.is_none())
    }

    pub fn article(&self) -> Option<Article> {
        let page = Page::parse(&self.address)?;
        if self.revision.is_empty() {
            return Some(page.article);
        }
        let mut pin = Page::parse(&self.revision)?;
        if page.article.revision.is_some()
            || pin.article.revision.is_none()
            || !page.same_article(&pin)
        {
            return None;
        }
        if pin.article.destination.fragment().is_none() {
            pin.article
                .destination
                .set_fragment(page.article.destination.fragment());
        }
        browser_url(pin.article.destination.as_str())?;
        Some(pin.article)
    }
}
