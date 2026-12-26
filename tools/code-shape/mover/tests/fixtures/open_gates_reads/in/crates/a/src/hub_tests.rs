//! The hub's tests, in a file of their own.
use super::*;

/// One, doubled, beside the fixture; going to b.
#[test]
fn one_doubled() {
    assert_eq!(format!("{}{}", doubled(&Hub(1)), fixture()), "2:two");
}

/// Two, as written: staying.
#[test]
fn two_written() {
    assert_eq!(written(&Hub(2)), "2");
}
