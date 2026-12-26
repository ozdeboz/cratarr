//! The user data's doubling, tested in a file of its own.

use super::UserData;

/// User data of one.
fn one() -> UserData {
    UserData::new(1)
}

/// One's weight, doubled.
#[test]
fn doubles() {
    assert_eq!(one().doubled(), 2);
}

/// A new user data is unnamed.
#[test]
fn unnamed() {
    assert_eq!(UserData::new(3).name.len(), 0);
}
