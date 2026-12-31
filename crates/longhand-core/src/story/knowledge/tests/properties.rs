//! Compare knowledge against an independent scan in each order.

use super::*;
use crate::story::records::{Anchor, Change, CharacterStates};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    // docs/spec/story.md#story-009
    #[test]
    fn last_change_at_latest_step_wins(
        character in prop::collection::vec((0usize..4, any::<bool>()), 0..=16),
        reader in prop::collection::vec((0usize..4, any::<bool>()), 0..=16)
    ) {
        let story = story();
        let mut fact = fact("secret", "");
        let ids = ["a", "b", "c", "u"].map(slug);
        let histories = [("x", &character), ("@reader", &reader)];
        for (who, changes) in histories {
            let changes = changes.iter().map(|(index, knows)| {
                let state = if *knows { KnowledgeState::Knows } else { KnowledgeState::Forgot };
                Change::new(state, Anchor::Scene(ids.get(*index).unwrap().clone()))
            }).collect();
            fact.states.push(CharacterStates { who: who.into(), changes, extra: toml::Table::new() });
        }
        // The fixture's dates put u before c before a. b is undated.
        for (order, steps) in [(Order::Reading, [Some(1), Some(2), Some(3), None]),
                              (Order::Story, [Some(4), None, Some(3), Some(2)])] {
            let matrix = build(&story, order, &[&fact]);
            for (who, changes) in histories {
                let placed: Vec<_> = changes.iter().map(|(index, _)| *steps.get(*index).unwrap()).collect();
                let missing = placed.iter().filter(|step| step.is_none()).count();
                for step in 0..matrix.steps.len() {
                    let winner = placed.iter().enumerate()
                        .filter_map(|(i, at)| at.map(|at| (at, i)))
                        .filter(|(at, _)| *at <= step).max().map(|(_, i)| i);
                    let state = match winner.and_then(|i| changes.get(i)) {
                        Some((_, true)) => KnowledgeState::Knows,
                        Some((_, false)) => KnowledgeState::Forgot,
                        None => KnowledgeState::Unaware,
                    };
                    let cell = matrix.cell(&fact, who, step);
                    prop_assert_eq!((cell.state, cell.change, cell.unplaced), (state, winner, missing));
                }
            }
        }
    }
}
