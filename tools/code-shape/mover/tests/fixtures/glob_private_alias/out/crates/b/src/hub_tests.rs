//! The hub's tests, in a file of their own.
use crate::hub::*;
use fix_a::rules::Rule as Weight;

/// One, doubled: a weight of two's weight; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&Hub(1)), Weight(2).0);
}
