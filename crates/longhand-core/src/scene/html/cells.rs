//! Rectangular tables and equal-column grids have the same row-major projection.
use std::fmt::Write as _;

use crate::cells::{self, Kind, MAX_COLUMNS, MAX_ROWS};
use roxmltree::Node;

pub(super) fn encode(out: &mut String, paragraph: &str) -> bool {
    let Some(rows) = cells::block(paragraph) else { return false };
    let Some(first) = rows.first() else { return false };
    let table = first.kind == Kind::Table;
    if table {
        out.push_str("<table><tbody>");
    } else {
        write!(out, "<div class=\"grid columns-{}\">", first.cells.len()).ok();
    }
    for row in rows {
        if table { out.push_str("<tr>"); }
        for cell in row.cells {
            out.push_str(if table { "<td>" } else { "<div class=\"cell\">" });
            super::write::inlines(out, cell);
            out.push_str(if table { "</td>" } else { "</div>" });
        }
        if table { out.push_str("</tr>"); }
    }
    out.push_str(if table { "</tbody></table>" } else { "</div>" });
    true
}

fn cell(node: Node<'_, '_>, kind: Kind) -> Result<String, String> {
    if kind == Kind::Table && node.has_tag_name("td") {
        super::read::check(node, &[])?;
    } else if kind == Kind::Grid && node.has_tag_name("div") && node.attribute("class") == Some("cell") {
        super::read::check(node, &["class"])?;
    } else {
        return Err("expected a table or grid cell".into());
    }
    let mut text = String::new();
    super::read::inlines(node, &mut text)?;
    if text.contains(['⟪', '⟫', '\n', '\r']) {
        return Err("a cell must contain one line of text".into());
    }
    Ok(text)
}

pub(super) fn decode(node: Node<'_, '_>, out: &mut String) -> Result<(), String> {
    use super::read::{check, elements};
    let mut rows = Vec::new();
    let kind = if node.has_tag_name("table") {
        check(node, &[])?;
        let children = elements(node)?;
        let [body] = children.as_slice() else { return Err("expected table body".into()) };
        if !body.has_tag_name("tbody") { return Err("expected tbody".into()); }
        check(*body, &[])?;
        for tr in elements(*body)? {
            if !tr.has_tag_name("tr") { return Err("expected table row".into()); }
            check(tr, &[])?;
            rows.push(elements(tr)?);
        }
        Kind::Table
    } else {
        check(node, &["class"])?;
        let columns = (1..=MAX_COLUMNS).find(|n| node.attribute("class") == Some(&format!("grid columns-{n}")))
            .ok_or("unsupported grid columns")?;
        let cells = elements(node)?;
        if !cells.len().is_multiple_of(columns) { return Err("incomplete grid row".into()); }
        rows.extend(cells.chunks(columns).map(<[_]>::to_vec));
        Kind::Grid
    };
    let columns = rows.first().map_or(0, Vec::len);
    if !(1..=MAX_ROWS).contains(&rows.len()) || !(1..=MAX_COLUMNS).contains(&columns)
        || rows.iter().any(|row| row.len() != columns)
    {
        return Err("expected a rectangular block of 1–32 rows and 1–6 columns".into());
    }
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 { out.push('\n'); }
        let values = row.into_iter().map(|n| cell(n, kind)).collect::<Result<Vec<_>, _>>()?;
        let values: Vec<_> = values.iter().map(String::as_str).collect();
        out.push_str(&kind.row(columns, &values));
    }
    Ok(())
}
