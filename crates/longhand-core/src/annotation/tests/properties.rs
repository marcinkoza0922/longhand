//! Model an edit using marked tokens, then compare the resulting byte ranges.

use super::*;
use proptest::prelude::*;

fn token() -> impl Strategy<Value = &'static str> {
    prop_oneof![Just("a"), Just("e\u{301}"), Just("🌊"), Just("!")]
}

fn bytes(tokens: &[&str], count: usize) -> usize {
    tokens.iter().take(count).map(|token| token.len()).sum()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    // docs/spec/editor.md#edit-014
    #[test]
    fn marked_tokens_follow_replacement(
        tokens in prop::collection::vec(token(), 1..=12),
        replacement in prop::collection::vec(token(), 0..=5),
        mark in any::<(usize, usize)>(), edit in any::<(usize, usize)>()
    ) {
        let size = tokens.len();
        let start = mark.0 % size;
        let end = start + 1 + mark.1 % (size - start);
        let left = edit.0 % (size + 1);
        let right = left + edit.1 % (size + 1 - left);
        let mut prose = tokens.concat();
        let mut notes = DocumentAnnotations::default();
        let id = notes.add(Annotation::new(Kind::Comment, "human"),
            Some(bytes(&tokens, start)..bytes(&tokens, end)), &prose);
        let range = bytes(&tokens, left)..bytes(&tokens, right);
        let inserted = replacement.concat();
        notes.apply_edit(range.clone(), inserted.len());
        prose.replace_range(range, &inserted);

        let mut marked: Vec<_> = tokens.iter().enumerate()
            .map(|(i, token)| (*token, (start..end).contains(&i))).collect();
        let inside = start <= left && right <= end && left < end && right > start;
        marked.splice(left..right, replacement.iter().map(|token| (*token, inside)));
        let mut offset = 0;
        let mut expected = None;
        let mut quote = String::new();
        for (token, keep) in marked {
            if keep {
                expected.get_or_insert(offset..offset).end = offset + token.len();
                quote.push_str(token);
            }
            offset += token.len();
        }
        prop_assert_eq!(notes.range(&id), expected.clone());
        prop_assert_eq!(notes.orphans().count(), usize::from(expected.is_none()));
        notes.reanchor(&prose);
        if expected.is_some() {
            prop_assert_eq!(&notes.get(&id).unwrap().anchor.as_ref().unwrap().quote, &quote);
        }
    }

    // docs/spec/review.md#review-017
    #[test]
    fn repeated_context_blocks_a_suggestion(before in "[a-z]{0,20}", after in "[a-z]{0,20}") {
        let prose = format!("{before}🌊{after}");
        let range = before.len()..before.len() + "🌊".len();
        let mut notes = DocumentAnnotations::default();
        let mut suggestion = Annotation::new(Kind::Suggestion, "agent:test");
        suggestion.replacement = Some("tide".into());
        let id = notes.add(suggestion, Some(range.clone()), &prose);
        let repeated = format!("{prose}\n\n{prose}");
        prop_assert!(notes.suggestion_edit(&id, &repeated).is_err());
        let mut rejected = notes.clone();
        rejected.set_status(&id, Status::Rejected);
        prop_assert!(rejected.suggestion_edit(&id, &repeated).is_err());
        let (at, text) = notes.suggestion_edit(&id, &prose).unwrap();
        prop_assert_eq!(at.clone(), range);
        let mut result = prose;
        result.replace_range(at, &text);
        prop_assert_eq!(&result, &format!("{before}tide{after}"));
        notes.set_status(&id, Status::Applied);
        prop_assert!(notes.suggestion_edit(&id, &result).is_err());
    }
}
