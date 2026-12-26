//! The hub's tests, in a file of their own.
use crate::hub::testing::*;
use super::*;

/// Two, weighed by two: staying.
#[test]
fn two_ruled_by_two() {
    assert_eq!(ruled(&two(), &Rule(2)), 4);
}
