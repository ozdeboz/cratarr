//! The hub's tests, in a file of their own.
use super::*;

/// One, doubled: a rule of two's weight, by the rule's name a format string alone reads; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&Hub(1)), Rule(2).0);
    assert_eq!(format!("{RULE_NAME}"), "rule");
}

/// One, weighed by two: staying.
#[test]
fn one_ruled_by_two() {
    assert_eq!(ruled(&Hub(1), &Rule(2)), 2);
}
