//! The hub's tests, in a file of their own.
use super::*;

/// One, failing, doubled; going to b.
#[test]
fn one_doubled() {
    assert_eq!(doubled(&failed(1)), 2);
}

/// Two, as written: staying.
#[test]
fn two_written() {
    assert_eq!(written(&new(2)), "2");
}
