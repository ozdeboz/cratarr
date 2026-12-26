//! The hub's tests, in a file of their own.
use crate::hub::*;
use fix_a::rules::Rule;
use std::matches;
use std::cmp::max;

/// One, doubled: a rule of two's weight; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&Hub(1)), Rule(2).0);
    assert!(matches!(max(doubled(&Hub(1)), 1), 2));
}
