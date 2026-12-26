//! The hub's tests, in a file of their own.
use super::*;

/// One, doubled: a weight of two's weight; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&Hub(1)), Weight(2).0);
}

/// One, weighed by two: staying.
#[test]
fn one_ruled_by_two() {
    assert_eq!(ruled(&Hub(1), &Weight(2)), 2);
}
