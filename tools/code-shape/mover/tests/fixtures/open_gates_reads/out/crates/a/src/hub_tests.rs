//! The hub's tests, in a file of their own.
use super::*;

/// Two, as written: staying.
#[test]
fn two_written() {
    assert_eq!(written(&Hub(2)), "2");
}
