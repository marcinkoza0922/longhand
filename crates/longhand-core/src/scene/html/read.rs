//! Parse Longhand scene XHTML without executing content or resolving resources.
//! Refuse unknown markup rather than dropping it on the next save.

use roxmltree::Node;

type Parsed<T> = Result<T, String>;

pub(super) fn decode(text: &str) -> Parsed<(Option<String>, String)> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let text = text.strip_prefix("<!DOCTYPE html>").unwrap_or(text);
    if text.contains("<!") || text.contains("<?") {
        return Err("unsupported scene declaration or comment".into());
    }
    let doc = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    for node in root.descendants().filter(Node::is_element) {
        if node.tag_name().namespace() != root.tag_name().namespace()
            || !matches!(node.tag_name().namespace(), None | Some("http://www.w3.org/1999/xhtml"))
            || node.attributes().any(|a| a.namespace().is_some())
            || node.namespaces().any(|ns| ns.name().is_some())
        {
            return Err("unsupported namespace".into());
        }
        if !matches!(node.tag_name().name(), "br" | "img" | "hr" | "meta" | "link")
            && node.range().end.checked_sub(2).and_then(|i| text.get(i..node.range().end)) == Some("/>")
        {
            return Err(format!("missing closing tag for <{}>", node.tag_name().name()));
        }
    }
    let mut metadata = None;
    let mut body = None;
    let mut head = false;
    let mut seen = std::collections::HashSet::new();
    match root.tag_name().name() {
        "html" => {
            check(root, &[])?;
            for child in elements(root)? {
                match child.tag_name().name() {
                    "head" if !head && body.is_none() => {
                        head = true;
                        check(child, &["data-longhand-version"])?;
                        if let Some(version) = child.attribute("data-longhand-version") && version != "1" {
                            return Err(format!("unsupported Longhand HTML version {version}"));
                        }
                        for item in elements(child)? {
                            let name = item.tag_name().name();
                            if !seen.insert(name) {
                                return Err(format!("duplicate <{name}>"));
                            }
                            match name {
                                "title" => {
                                    check(item, &[])?;
                                    if item.text() != Some("Longhand") || item.children().count() != 1 {
                                        return Err("unsupported scene title".into());
                                    }
                                }
                                "meta" if !item.has_children() && item.attribute("charset") == Some("utf-8") => {
                                    check(item, &["charset"])?;
                                }
                                "link" if !item.has_children() && item.attribute("rel") == Some("stylesheet")
                                    && item.attribute("href") == Some("../longhand.css") => {
                                    check(item, &["rel", "href"])?;
                                }
                                "template" if item.attribute("id") == Some("longhand") && metadata.is_none() => {
                                    check(item, &["id"])?;
                                    if item.children().any(|n| !n.is_text()) {
                                        return Err("expected text in the scene details".into());
                                    }
                                    metadata = Some(item.text().unwrap_or_default().to_owned());
                                }
                                name => return Err(format!("unexpected <{name}> in scene header")),
                            }
                        }
                    }
                    "body" if body.is_none() => body = Some(child),
                    name => return Err(format!("unexpected <{name}> in scene")),
                }
            }
        }
        "body" | "article" => body = Some(root),
        _ => return Err("expected a Longhand HTML scene".into()),
    }
    let body = body.ok_or("missing scene body")?;
    check(body, &["data-final-newline"])?;
    let mut prose = String::with_capacity(body.range().len());
    for (i, node) in elements(body)?.into_iter().enumerate() {
        if i != 0 {
            prose.push_str("\n\n");
        }
        block(node, &mut prose)?;
    }
    match body.attribute("data-final-newline") {
        Some("true") => prose.push('\n'),
        Some(_) => return Err("invalid final newline".into()),
        None => {}
    }
    Ok((metadata, prose))
}

pub(super) fn check(node: Node<'_, '_>, allowed: &[&str]) -> Parsed<()> {
    if let Some(a) = node.attributes().find(|a| !allowed.contains(&a.name())) {
        return Err(format!("unsupported attribute {} on <{}>", a.name(), node.tag_name().name()));
    }
    Ok(())
}

pub(super) fn elements<'a, 'b>(node: Node<'a, 'b>) -> Parsed<Vec<Node<'a, 'b>>> {
    node.children()
        .filter(|n| !n.is_text() || !n.text().unwrap_or_default().trim().is_empty())
        .map(|n| {
            if n.is_element() {
                Ok(n)
            } else {
                Err("expected a scene element".into())
            }
        })
        .collect()
}

fn block(node: Node<'_, '_>, out: &mut String) -> Parsed<()> {
    let mut suffix = "";
    match node.tag_name().name() {
        "p" => {
            check(node, &["class", "style", "data-lh-order"])?;
            if node.attribute("class") == Some("centered") && !node.has_attribute("style") && !node.has_attribute("data-lh-order") {
                out.push_str("::: centered\n");
                suffix = "\n:::";
            } else {
                out.push_str(&super::css::prefix(node)?);
            }
        }
        "hr" if !node.has_children() => {
            check(node, &["data-break"])?;
            let marker = node.attribute("data-break").unwrap_or("***");
            if !matches!(marker, "***" | "---" | "* * *" | "- - -" | "#") {
                return Err("invalid scene break".into());
            }
            out.push_str(marker);
            return Ok(());
        }
        "table" => return super::cells::decode(node, out),
        "div" if node.attribute("class").is_some_and(|c| c.starts_with("grid ")) => {
            return super::cells::decode(node, out);
        }
        "blockquote" | "div" if node.children().any(|c| c.has_tag_name("p")) => {
            let quote = node.has_tag_name("blockquote");
            if quote {
                check(node, &[])?;
            } else {
                check(node, &["class"])?;
                if node.attribute("class") != Some("centered") {
                    return Err("expected a centered block".into());
                }
                out.push_str("::: centered\n");
            }
            for (i, p) in elements(node)?.into_iter().enumerate() {
                if !p.has_tag_name("p") {
                    return Err("expected paragraphs in a scene block".into());
                }
                if quote && i == 0 {
                    check(p, &["class", "style", "data-lh-order"])?;
                    out.push_str(&super::css::prefix(p)?);
                    out.push_str("> ");
                } else {
                    check(p, &[])?;
                    if i != 0 {
                        out.push_str(if quote { "\n>\n> " } else { "\n\n" });
                    }
                }
                inlines(p, out)?;
            }
            if !quote {
                out.push_str("\n:::");
            }
            return Ok(());
        }
        "blockquote" => {
            check(node, &[])?;
            out.push_str("> ");
        }
        "aside" => {
            check(node, &["data-note"])?;
            out.push_str(&format!(
                "[^{}]: ",
                node.attribute("data-note").filter(|s| super::write::label_ok(s)).ok_or("invalid footnote label")?
            ));
        }
        name @ ("h1" | "h2" | "h3" | "h4" | "h5" | "h6") => {
            check(node, &[])?;
            let n = name.trim_start_matches('h').parse().map_err(|_| "invalid heading")?;
            out.push_str(&"#".repeat(n));
            out.push(' ');
        }
        "figure" => {
            return super::images::decode_figure(node, out, block);
        }
        name => return Err(format!("unsupported scene block <{name}>")),
    }
    inlines(node, out)?;
    out.push_str(suffix);
    Ok(())
}

pub(super) fn inlines(node: Node<'_, '_>, out: &mut String) -> Parsed<()> {
    // Most paragraphs consist of a single text node.
    if let Some(child) = node.first_child()
        && child.is_text() && child.next_sibling().is_none()
    {
        out.push_str(child.text().unwrap_or_default());
        return Ok(());
    }
    // Walk edges iteratively, including deeply nested input.
    let mut stack: Vec<_> = node.children().rev().map(|n| (n, true)).collect();
    while let Some((n, opening)) = stack.pop() {
        if n.is_text() {
            out.push_str(n.text().unwrap_or_default());
        } else {
            inline(n, opening, out)?;
            if opening {
                stack.push((n, false));
                stack.extend(n.children().rev().map(|child| (child, true)));
            }
        }
    }
    Ok(())
}

fn inline(node: Node<'_, '_>, opening: bool, out: &mut String) -> Parsed<()> {
    match node.tag_name().name() {
        "em" | "strong" => {
            check(node, &["data-marker"])?;
            if !node.has_children() || node.text().is_some_and(|s| s.starts_with(char::is_whitespace))
                || node.last_child().and_then(|n| n.text()).is_some_and(|s| s.ends_with(char::is_whitespace))
            {
                return Err("emphasis needs text without leading or trailing spaces".into());
            }
            let marker = match node.attribute("data-marker") {
                None => '*',
                Some("_") => '_',
                Some(_) => return Err("invalid emphasis marker".into()),
            };
            out.push(marker);
            if node.has_tag_name("strong") {
                out.push(marker);
            }
        }
        "span" if node.attribute("class") == Some("smallcaps") => {
            check(node, &["class"])?;
            if node.children().count() != 1 || !node.text().is_some_and(|s| !s.contains(['[', ']', '\n'])) {
                return Err("expected plain small caps text".into());
            }
            out.push_str(if opening { "[" } else { "]{.smallcaps}" });
        }
        "span" if node.attribute("data-escaped") == Some("true") => {
            check(node, &["data-escaped"])?;
            if node.children().count() != 1 || !node.text().is_some_and(|s| s.len() == 1 && s.chars().all(|c| c.is_ascii_punctuation())) {
                return Err("expected escaped punctuation".into());
            }
            if opening {
                out.push('\\');
            }
        }
        "span" if node.has_attribute("style") || node.has_attribute("class") => {
            check(node, &["class", "style", "data-lh-order"])?;
            let attrs = super::css::marker(node, false)?;
            if opening { out.push('['); } else { out.push_str(&format!("]{{{attrs}}}")); }
        }
        "span" if !node.has_children() => {
            check(node, &["data-code"])?;
            if opening {
                let value = node
                    .attribute("data-code")
                    .and_then(|v| v.parse().ok())
                    .and_then(char::from_u32);
                out.push(value.filter(|c| matches!(c, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}'))
                    .ok_or("invalid character code")?);
            }
        }
        "sup" => {
            check(node, &["data-note"])?;
            if !node.attribute("data-note").is_some_and(super::write::label_ok)
                || node.attribute("data-note") != node.text()
                || node.children().count() != 1
                || node.first_element_child().is_some()
            {
                return Err("invalid footnote reference".into());
            }
            out.push_str(if opening { "[^" } else { "]" });
        }
        "br" if !node.has_children() => {
            check(node, &[])?;
            if opening {
                out.push_str("\\\n");
            }
        }
        "img" => {
            if opening {
                super::images::decode_inline_img(node, out)?;
            }
        }
        name => return Err(format!("unsupported scene content <{name}>")),
    }
    Ok(())
}
