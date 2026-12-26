//! The user data's doubling, tested in a file of its own.

use super::UserData;

/// A new user data is unnamed.
#[test]
fn unnamed() {
    assert_eq!(UserData::new(3).name.len(), 0);
}
