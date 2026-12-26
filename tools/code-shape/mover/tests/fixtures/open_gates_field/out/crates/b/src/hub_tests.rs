//! The hub's tests, in a file of their own.
use fix_a::hub::*;
use crate::hub::*;

/// One, failing, doubled; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&failed(1)), 2);
}
