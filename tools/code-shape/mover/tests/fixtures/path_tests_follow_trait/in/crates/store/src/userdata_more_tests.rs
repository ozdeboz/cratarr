//! More tests of the user data.
use super::*;

/// One's weight, doubled.
#[test]
fn doubles() {
    assert_eq!(UserData::new(1).doubled(), 2);
}
