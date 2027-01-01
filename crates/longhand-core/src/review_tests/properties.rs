//! Review the same independent field changes in both orders.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    // docs/spec/review.md#review-020
    #[test]
    fn independent_decisions_commute(summary in "[a-z]{2,12}", role in prop_oneof![Just("ally"), Just("rival"), Just("mentor")]) {
        for reverse in [false, true] {
            let (dir, id, [first, second, third]) = field_suggestions(&summary, role);
            let mut order = [first, second];
            if reverse {
                order.reverse();
            }
            for pending in order {
                let mut project = Project::open(dir.path()).unwrap();
                project.accept_record_suggestion(&pending).unwrap();
            }
            let mut project = Project::open(dir.path()).unwrap();
            prop_assert!(project.accept_record_suggestion(&third).is_err());
            let reopened = Project::open(dir.path()).unwrap();
            let meta = reopened.entity(&id).unwrap().meta();
            prop_assert_eq!(meta.field("summary"), Some(summary.clone().into()));
            prop_assert_eq!(meta.field("role"), Some(role.into()));
            prop_assert_eq!(reopened.record_suggestion(&third).unwrap().status, Decision::Open);
        }
    }
}
