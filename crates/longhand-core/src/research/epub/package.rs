//! Locate the package, follow its spine and resolve EPUB 3 navigation or
//! EPUB 2 NCX links relative to the file that contains them.

use std::collections::BTreeMap;

use percent_encoding::percent_decode_str;
use roxmltree::{Document, Node, ParsingOptions};

use super::{Archive, Result, invalid, too_large};

type Contents = BTreeMap<String, Vec<(String, String)>>;

pub(super) struct Package {
    pub spine: Vec<String>,
    pub toc: Contents,
}

fn xml(text: &str) -> Result<Document<'_>> {
    let options = ParsingOptions {
        // Older NCX files and XHTML commonly declare a public DOCTYPE.
        // No external resolver or custom entities.
        allow_dtd: !text.contains("<!ENTITY"),
        nodes_limit: 100_000,
        ..Default::default()
    };
    Document::parse_with_options(text, options).map_err(|_| invalid())
}

fn decode(value: &str) -> Option<String> {
    Some(percent_decode_str(value).decode_utf8().ok()?.into_owned())
}

/// Resolve only inside the ZIP, using forward slashes on every platform.
pub(super) fn resolve(base: &str, href: &str) -> Option<String> {
    let path = decode(href.split(['#', '?']).next()?)?;
    if path.starts_with('/') || path.contains([':', '\\', '\0']) || path.len() > 1024 {
        return None;
    }
    let mut parts: Vec<_> = base.split('/').collect();
    if !path.is_empty() {
        parts.pop();
        for part in path.split('/') {
            match part {
                "." | "" => {}
                ".." => {
                    parts.pop()?;
                }
                _ => parts.push(part),
            }
        }
    }
    let path = parts.join("/");
    (!path.is_empty() && path.len() <= 1024).then_some(path)
}

pub(super) fn read(archive: &mut Archive<'_>) -> Result<Package> {
    let container = archive.text("META-INF/container.xml")?;
    let container = xml(&container)?;
    let path = container
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .filter(|s| s.len() <= 1024)
        .ok_or_else(invalid)?;
    let opf = archive.text(path)?;
    let opf = xml(&opf)?;
    let root = opf.root_element();
    let manifest = root
        .children()
        .find(|n| n.has_tag_name("manifest"))
        .ok_or_else(invalid)?;
    let order = root
        .children()
        .find(|n| n.has_tag_name("spine"))
        .ok_or_else(invalid)?;
    let mut items = BTreeMap::new();
    let mut nav = None;
    let mut ncx = None;
    for item in manifest.children().filter(|n| n.has_tag_name("item")) {
        let (Some(id), Some(href)) = (item.attribute("id"), item.attribute("href")) else {
            continue;
        };
        let Some(file) = resolve(path, href) else {
            continue;
        };
        let mime = item.attribute("media-type").unwrap_or_default();
        if item
            .attribute("properties")
            .is_some_and(|p| p.split_whitespace().any(|s| s == "nav"))
        {
            nav = Some(file.clone());
        }
        if order.attribute("toc") == Some(id)
            || (ncx.is_none() && mime == "application/x-dtbncx+xml")
        {
            ncx = Some(file.clone());
        }
        if matches!(mime, "application/xhtml+xml" | "text/html" | "") {
            items.insert(id, file);
        }
    }
    let mut spine = Vec::new();
    for item in order.children().filter(|n| n.has_tag_name("itemref")) {
        if item.attribute("linear") == Some("no") {
            continue;
        }
        let id = item.attribute("idref").ok_or_else(invalid)?;
        let file = items.get(id).ok_or_else(|| {
            crate::Error::Invalid("A section is missing or uses an unsupported EPUB format.".into())
        })?;
        if spine.len() >= 4096 {
            return Err(too_large());
        }
        spine.push(file.clone());
    }
    // Navigation is optional. A damaged table must not hide readable prose.
    let mut toc = Contents::new();
    for source in [nav, ncx].into_iter().flatten() {
        if let Ok(text) = archive.text(&source)
            && let Ok(doc) = xml(&text)
        {
            toc = contents(&source, &doc);
            if !toc.is_empty() {
                break;
            }
        }
    }
    Ok(Package { spine, toc })
}

fn contents(base: &str, doc: &Document<'_>) -> Contents {
    let mut toc = Contents::new();
    let mut add = |label: Node<'_, '_>, href: &str| {
        let Some(file) = resolve(base, href) else {
            return;
        };
        let fragment = href
            .split_once('#')
            .and_then(|(_, id)| decode(id))
            .unwrap_or_default();
        let text: String = label
            .descendants()
            .filter(|n| n.is_text())
            .filter_map(|n| n.text())
            .flat_map(str::chars)
            .take(256)
            .collect();
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.is_empty() {
            toc.entry(file).or_default().push((fragment, text));
        }
    };
    if let Some(nav) = doc.descendants().find(|n| {
        n.has_tag_name("nav")
            && (n.attribute("role") == Some("doc-toc")
                || n.attributes().any(|a| {
                    a.name() == "type" && a.value().split_whitespace().any(|s| s == "toc")
                }))
    }) {
        for a in nav
            .descendants()
            .filter(|n| n.has_tag_name("a"))
            .take(10_000)
        {
            if let Some(href) = a.attribute("href") {
                add(a, href);
            }
        }
    } else {
        for point in doc
            .descendants()
            .filter(|n| n.has_tag_name("navPoint"))
            .take(10_000)
        {
            let label = point.children().find(|n| n.has_tag_name("navLabel"));
            let href = point
                .children()
                .find(|n| n.has_tag_name("content"))
                .and_then(|n| n.attribute("src"));
            if let (Some(label), Some(href)) = (label, href) {
                add(label, href);
            }
        }
    }
    toc
}
