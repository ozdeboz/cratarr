//! The hub's tests, in a file of their own.
use crate::hub::*;
use fix_a::rules::RULE_NAME;
use fix_a::rules::Rule;

/// One, doubled: a rule of two's weight, by the rule's name a format string alone reads; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&Hub(1)), Rule(2).0);
    assert_eq!(format!("{RULE_NAME}"), "rule");
}
