//! Bare addresses and independent exclusions for unresolved Markdown labels.

use std::{ops::Range, sync::Arc};

use super::{Form, Occurrence, Target, WebAddress, unescaped};

pub(super) fn scan(text: &str, mut excluded: Vec<Range<usize>>, hits: &mut Vec<Occurrence>) {
    // Even after pulldown exhausts its expansion budget, both labels must
    // remain inert. Each bracket enters and leaves the stack at most once.
    excluded.sort_unstable_by_key(|range| range.start);
    let mut protected = excluded.iter().peekable();
    let mut protected_until = 0;
    let mut labels = Vec::new();
    let mut stack = Vec::new();
    for (offset, ch) in unescaped(text) {
        while let Some(range) = protected.next_if(|range| range.start <= offset) {
            protected_until = protected_until.max(range.end);
        }
        if offset < protected_until {
            continue;
        }
        match ch {
            '[' => stack.push(offset),
            ']' => {
                if let Some(start) = stack.pop() {
                    labels.push(start..offset + 1);
                }
            }
            _ => {}
        }
    }
    labels.sort_unstable_by_key(|range| range.start);
    let mut labels = labels.into_iter().peekable();
    let mut excluded = excluded.into_iter().peekable();
    let mut blocked_until = 0;
    let mut consumed = 0;
    for (start, ch) in text.char_indices() {
        if start < consumed || !matches!(ch, 'h' | 'H') {
            continue;
        }
        while let Some(range) = excluded.next_if(|range| range.start <= start) {
            blocked_until = blocked_until.max(range.end);
        }
        while let Some(range) = labels.next_if(|range| range.start <= start) {
            blocked_until = blocked_until.max(range.end);
        }
        if start < blocked_until {
            continue;
        }
        let limit = excluded.peek().map_or(text.len(), |range| range.start);
        let Some(rest) = text.get(start..limit) else {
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
