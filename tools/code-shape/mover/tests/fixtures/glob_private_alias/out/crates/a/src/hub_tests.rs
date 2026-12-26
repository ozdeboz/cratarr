//! The hub's tests, in a file of their own.
use super::*;

/// One, weighed by two: staying.
#[test]
fn one_ruled_by_two() {
    assert_eq!(ruled(&Hub(1), &Weight(2)), 2);
}
