//! The hub's tests, in a file of their own.
use crate::hub::testing::*;
use super::*;
use fix_a::rules::Rule;

/// One, doubled: a rule of two's weight; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&one()), Rule(2).0);
}
