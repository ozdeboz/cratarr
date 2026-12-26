//! The hub's tests, in a file of their own.
use crate::hub::*;
use fix_a::rules::Rule;

/// One, doubled: a rule of two's weight; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&Hub(1)), Rule(2).0);
}
