//! The hub's tests, in a file of their own.
use super::testing::*;
use super::*;

/// One, doubled: a rule of two's weight; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&one()), Rule(2).0);
}

/// One, weighed by two: staying.
#[test]
fn one_ruled_by_two() {
    assert_eq!(ruled(&Hub(1), &Rule(2)), 2);
}
