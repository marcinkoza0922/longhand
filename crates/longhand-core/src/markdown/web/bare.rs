//! Bare addresses and independent exclusions for unresolved Markdown labels.

use std::{ops::Range, sync::Arc};

use super::{Form, Occurrence, Target, WebAddress, unescaped};

pub(super) fn scan(text: &str, mut excluded: Vec<Range<usize>>, hits: &mut Vec<Occurrence>) {
    // Even after pulldown exhausts its expansion budget, both labels must
    // remain inert. Each bracket enters and leaves the stack at most once.
    excluded.sort_unstable_by_key(|range| range.start);
    let mut labels = Vec::new();
    let mut stack = Vec::new();
    let mut start = 0;
    for range in excluded.iter().chain(std::iter::once(&(text.len()..text.len()))) {
        if let Some(gap) = text.get(start..range.start) {
            for (offset, ch) in unescaped(gap) {
                match ch {
                    '[' => stack.push(start + offset),
                    ']' => {
                        if let Some(open) = stack.pop() {
                            labels.push(open..start + offset + 1);
                        }
                    }
                    _ => {}
                }
            }
        }
        start = start.max(range.end);
    }
    labels.sort_unstable_by_key(|range| range.start);
    let mut labels = labels.into_iter().peekable();
    let mut blocked_until = 0;
    let mut start = 0;
    for range in excluded.iter().chain(std::iter::once(&(text.len()..text.len()))) {
        if let Some(gap) = text.get(start..range.start) {
            scan_gap(text, start, gap, &mut labels, &mut blocked_until, hits);
        }
        start = start.max(range.end);
    }
}

fn scan_gap(
    text: &str,
    base: usize,
    gap: &str,
    labels: &mut std::iter::Peekable<std::vec::IntoIter<Range<usize>>>,
    blocked_until: &mut usize,
    hits: &mut Vec<Occurrence>,
) {
    let mut consumed = 0;
    let mut address_token = false;
    for (offset, ch) in gap.char_indices() {
        let start = base + offset;
        if ch.is_whitespace() || ch.is_control() || matches!(ch, '"' | '\'' | '<' | '>' | '“' | '”' | '‘' | '’' | '«' | '»' | '‹' | '›' | '`') {
            address_token = false;
        } else if ch == ':' && text.get(start..).is_some_and(|rest| rest.starts_with("://")) {
            address_token = true;
        }
        if address_token || start < consumed || !matches!(ch, 'h' | 'H') {
            continue;
        }
        // A label blocks a start, but brackets inside an address can be IPv6.
        while let Some(range) = labels.next_if(|range| range.start <= start) {
            *blocked_until = (*blocked_until).max(range.end);
        }
        if start < *blocked_until {
            continue;
        }
        let Some(rest) = gap.get(offset..) else {
            continue;
        };
        if !scheme(rest) || !boundary(text, start) {
            continue;
        }
        let previous = text.get(..start).unwrap_or_default();
        let marker = previous
            .chars()
            .next_back()
            .filter(|ch| matches!(ch, '*' | '_'));
        let length = token_length(rest, marker);
        consumed = start + length;
        let range = start..consumed;
        let Some(raw) = text.get(range.clone()) else {
            continue;
        };
        if let Ok(address) = WebAddress::parse(raw) {
            hits.push(Occurrence {
                form: Form::Bare,
                display: range.clone(),
                target: Arc::new(Target {
                    address: Arc::new(address),
                    destination: range.clone(),
                    title: String::new(),
                }),
                range,
            });
        }
    }
}

fn scheme(rest: &str) -> bool {
    rest.get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("http://"))
        || rest
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
}

fn boundary(text: &str, start: usize) -> bool {
    let prefix = text.get(..start).unwrap_or_default();
    let Some(ch) = prefix.chars().next_back() else {
        return true;
    };
    ch.is_whitespace()
        || ch.is_ascii_punctuation()
        || matches!(ch, '“' | '‘' | '«' | '‹' | '—' | '–' | '…' | '（' | '【')
}

fn token_length(rest: &str, marker: Option<char>) -> usize {
    let mut stack = Vec::new();
    let mut end = 0;
    for (offset, ch) in rest.char_indices() {
        if ch.is_whitespace()
            || ch.is_control()
            || matches!(
                ch,
                '"' | '\'' | '<' | '>' | '“' | '”' | '‘' | '’' | '«' | '»' | '‹' | '›' | '`'
            )
        {
            break;
        }
        match ch {
            '(' => stack.push(')'),
            '[' => stack.push(']'),
            '{' => stack.push('}'),
            ')' | ']' | '}' if stack.last() == Some(&ch) => {
                stack.pop();
            }
            ')' | ']' | '}' | '.' | ',' | ':' | ';' | '?' | '!' => continue,
            _ if marker == Some(ch) => continue,
            _ => {}
        }
        end = offset + ch.len_utf8();
    }
    end
}
