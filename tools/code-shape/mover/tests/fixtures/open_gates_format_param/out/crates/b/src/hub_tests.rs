//! The hub's tests, in a file of their own.
use fix_a::hub::*;
use crate::hub::*;

/// One, doubled, beside the fixture; going to b.
#[test]
fn one_doubled() {
    assert_eq!(format!("{}{}", doubled(&Hub(1)), fixture()), "2:two");
}
