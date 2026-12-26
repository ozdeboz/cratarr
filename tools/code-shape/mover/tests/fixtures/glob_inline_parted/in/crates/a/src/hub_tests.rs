//! The hub's tests, in a file of their own.
use super::testing::*;
use super::*;

/// One, doubled: a rule of two's weight; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&one()), Rule(2).0);
}

/// Two, weighed by two: staying.
#[test]
fn two_ruled_by_two() {
    assert_eq!(ruled(&two(), &Rule(2)), 4);
}
