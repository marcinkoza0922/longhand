//! Structured scene blocks use one source line per row. Cell contents stay
//! in the ordinary text buffer so search, anchors and undo use normal offsets.
use std::ops::Range;

use crate::format::Edit;

pub const MAX_ROWS: usize = 32;
pub const MAX_COLUMNS: usize = 6;
pub const DIVIDER: &str = "⟫⟪";
const END: &str = "⟪/⟫";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind { Table, Grid }

impl Kind {
    pub fn name(self) -> &'static str {
        match self { Self::Table => "table", Self::Grid => "grid" }
    }

    pub(crate) fn row(self, columns: usize, cells: &[&str]) -> String {
        format!("⟪{}:{columns}⟫{}{END}", self.name(), cells.join(DIVIDER))
    }
}

pub struct Row<'a> {
    pub kind: Kind,
    pub cells: Vec<&'a str>,
}

pub fn row(line: &str) -> Option<Row<'_>> {
    let (prefix, rest) = line.strip_prefix('⟪')?.split_once('⟫')?;
    let (kind, count) = prefix.split_once(':')?;
    let kind = match kind { "grid" => Kind::Grid, "table" => Kind::Table, _ => return None };
    let columns = count.parse::<usize>().ok()?;
    if !(1..=MAX_COLUMNS).contains(&columns) || count != columns.to_string() { return None; }
    let cells: Vec<_> = rest.strip_suffix(END)?.split(DIVIDER).collect();
    if cells.len() != columns || cells.iter().any(|s| s.contains(['⟪', '⟫', '\n', '\r'])) {
        return None;
    }
    Some(Row { kind, cells })
}

pub fn block(paragraph: &str) -> Option<Vec<Row<'_>>> {
    let rows: Vec<_> = paragraph.split('\n').map(row).collect::<Option<_>>()?;
    let first = rows.first()?;
    (rows.len() <= MAX_ROWS && rows.iter().all(|r| r.kind == first.kind && r.cells.len() == first.cells.len()))
        .then_some(rows)
}

pub fn ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    if !text.contains('⟪') { return ranges; }
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        if let Some(row) = row(line.trim_end_matches('\n')) {
            let mut at = offset + line.find('⟫').unwrap_or_default() + '⟫'.len_utf8();
            for cell in row.cells {
                ranges.push(at..at + cell.len());
                at += cell.len() + DIVIDER.len();
            }
        }
        offset += line.len();
    }
    ranges
}

pub fn markers(text: &str) -> Vec<Range<usize>> {
    let mut result = Vec::new();
    if !text.contains('⟪') { return result; }
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches('\n');
        if row(body).is_some() {
            let start = offset + body.find('⟫').unwrap_or_default() + '⟫'.len_utf8();
            result.push(offset..start);
            result.extend(body.match_indices(DIVIDER).map(|(i, s)| offset + i..offset + i + s.len()));
            result.push(offset + body.len() - END.len()..offset + body.len());
        }
        offset += line.len();
    }
    result
}

/// Keep byte positions for sample cuts and annotation ranges. The manuscript
/// parser sees each cell as a separate paragraph, in reading order.
pub(crate) fn reading_copy(text: &str, bytes: &mut [u8]) {
    for marker in markers(text) {
        if let Some(slice) = bytes.get_mut(marker) {
            slice.fill(b'\n');
        }
    }
}

pub fn insert(text: &str, at: usize, kind: Kind, rows: usize, columns: usize) -> Option<Edit> {
    if !(1..=MAX_ROWS).contains(&rows) || !(1..=MAX_COLUMNS).contains(&columns) { return None; }
    text.get(..at)?;
    let at = crate::text::paragraphs(text).into_iter().find(|p| p.contains(&at)).map_or(at, |p| p.end);
    let before = text.get(..at)?;
    let after = text.get(at..)?;
    let prefix = if before.is_empty() || before.ends_with("\n\n") { "" } else if before.ends_with('\n') { "\n" } else { "\n\n" };
    let suffix = if after.is_empty() || after.starts_with("\n\n") { "" } else if after.starts_with('\n') { "\n" } else { "\n\n" };
    let row = kind.row(columns, &vec![""; columns]);
    let body = vec![row; rows].join("\n");
    let cursor = at + prefix.len() + ranges(&body).first()?.start;
    Some(Edit { range: at..at, text: format!("{prefix}{body}{suffix}"), selection: cursor..cursor })
}

/// Structural delimiters are atomic. A partial edit can change a cell's
/// contents, or remove an entire block, but cannot leave a ragged row.
pub(crate) fn protect(text: &str, range: &Range<usize>, insert: &str) -> Option<Edit> {
    if !text.contains("⟪") { return None; }
    for paragraph in crate::text::paragraphs(text) {
        let Range { start, end } = paragraph.clone();
        let body = text.get(paragraph)?;
        if block(body).is_none() { continue; }
        // Deleting either half of the blank separator joins a block to
        // ordinary text. Preserve both newlines (docs/spec/editor.md#edit-028).
        if range.end <= start || range.start >= end {
            let before = range.end <= start;
            let gap = if before { text.get(range.end..start)? } else { text.get(end..range.start)? };
            if gap.matches('\n').count() >= 2 { continue; }
            let edge = if before { text.get(..range.start)? } else { text.get(range.end..)? };
            let adjacent = if before { format!("{edge}{insert}{gap}") } else { format!("{gap}{insert}{edge}") };
            if adjacent.is_empty() || (before && adjacent.ends_with("\n\n")) || (!before && adjacent.starts_with("\n\n")) {
                continue;
            }
            if range.is_empty() && !insert.is_empty() && gap.is_empty() {
                let value = if before { format!("{insert}\n\n") } else { format!("\n\n{insert}") };
                let at = range.start + value.len() - if before { 2 } else { 0 };
                return Some(Edit { range: range.clone(), text: value, selection: at..at });
            }
            return Some(Edit::unchanged(range.clone()));
        }
        if range.start <= start && range.end >= end && !range.is_empty() { continue; }
        if ranges(body).iter().any(|r| start + r.start <= range.start && range.end <= start + r.end)
            && !insert.contains(['⟫', '⟪', '\n', '\r'])
        {
            continue;
        }
        return Some(Edit::unchanged(range.clone()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{self, Inline};

    #[test]
    fn edits_preserve_cell_boundaries_and_blank_separators() {
        let block = Kind::Grid.row(2, &["Mara", "Port"]);
        let text = format!("Before\n\n{block}\n\nAfter");
        let first = text.find("Mara").unwrap();
        let last = text.find("Port").unwrap() + 4;
        let start = text.find('⟪').unwrap();
        let end = start + block.len();
        for range in [start - 1..start, end..end + 1, first..last] {
            assert_eq!(format::prose::replace(&text, range, "", None).apply(&text), text);
        }
        assert_eq!(format::toggle_inline(&text, first..last, Inline::Strong).apply(&text), text);
        assert_eq!(format::toggle_quote(&text, 0..text.len()).apply(&text), format!("> Before\n\n{block}\n\n> After"));
        assert_eq!(format::prose::replace(&text, start..end, "", None).apply(&text), "Before\n\n\n\nAfter");
    }
}
