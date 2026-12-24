//! Parse Longhand scene XHTML without executing content or resolving resources.
//! Refuse unknown markup rather than dropping it on the next save.

use roxmltree::Node;

type Parsed<T> = Result<T, String>;

pub(super) fn decode(text: &str) -> Parsed<(Option<String>, String)> {
    let doc = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
    let root = doc.root_element();
    let mut metadata = None;
    let mut body = None;
    match root.tag_name().name() {
        "html" => {
            check(root, &[])?;
            for child in elements(root)? {
                match child.tag_name().name() {
                    "head" => {
                        check(child, &[])?;
                        for item in elements(child)? {
                            match item.tag_name().name() {
                                "title" | "meta" => {}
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

fn check(node: Node<'_, '_>, allowed: &[&str]) -> Parsed<()> {
    if let Some(a) = node.attributes().find(|a| !allowed.contains(&a.name())) {
        return Err(format!("unsupported attribute {} on <{}>", a.name(), node.tag_name().name()));
    }
    Ok(())
}

fn elements<'a, 'b>(node: Node<'a, 'b>) -> Parsed<Vec<Node<'a, 'b>>> {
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
            check(node, &["class", "data-format"])?;
            if let Some(attrs) = node.attribute("data-format") {
                if node.has_attribute("class") || !matches!(crate::draft::Properties::parse(attrs), Some((true, _))) {
                    return Err("invalid paragraph formatting".into());
                }
                out.push_str(&format!("[]{{{attrs}}}"));
            }
            match node.attribute("class") {
                Some("centered") => {
                    out.push_str("::: centered\n");
                    suffix = "\n:::";
                }
                Some(name) => return Err(format!("unsupported paragraph class {name}")),
                None => {}
            }
        }
        "hr" if !node.has_children() => {
            check(node, &["data-break"])?;
            let marker = node.attribute("data-break").unwrap_or("***");
            if !matches!(marker, "***" | "---" | "* * *" | "#") {
                return Err("invalid scene break".into());
            }
            out.push_str(marker);
            return Ok(());
        }
        "blockquote" | "div" if node.children().any(|c| c.has_tag_name("p")) => {
            let quote = node.has_tag_name("blockquote");
            if quote {
                check(node, &[])?;
                out.push_str("> ");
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
                check(p, &[])?;
                if i != 0 {
                    out.push_str(if quote { "\n>\n> " } else { "\n\n" });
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
                node.attribute("data-note").ok_or("missing footnote label")?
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

fn inlines(node: Node<'_, '_>, out: &mut String) -> Parsed<()> {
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
        "span" if let Some(attrs) = node.attribute("data-format") => {
            check(node, &["data-format"])?;
            if !matches!(crate::draft::Properties::parse(attrs), Some((false, _))) {
                return Err("invalid character formatting".into());
            }
            if opening { out.push('['); } else { out.push_str(&format!("]{{{attrs}}}")); }
        }
        "span" if node.attribute("class") == Some("smallcaps") => {
            check(node, &["class"])?;
            out.push_str(if opening { "[" } else { "]{.smallcaps}" });
        }
        "span" if node.attribute("data-escaped") == Some("true") => {
            check(node, &["data-escaped"])?;
            if opening {
                out.push('\\');
            }
        }
        "span" if !node.has_children() => {
            check(node, &["data-code"])?;
            if opening {
                let value = node
                    .attribute("data-code")
                    .and_then(|v| v.parse().ok())
                    .and_then(char::from_u32);
                out.push(value.ok_or("invalid character code")?);
            }
        }
        "sup" => {
            check(node, &["data-note"])?;
            if node.attribute("data-note").is_none()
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
