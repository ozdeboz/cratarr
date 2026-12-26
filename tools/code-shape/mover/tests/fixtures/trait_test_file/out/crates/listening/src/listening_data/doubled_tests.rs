//! The user data's doubling, tested in a file of its own.

use fix_store::userdata::UserData;
use crate::listening_data::ListeningData;

/// User data of one.
fn one() -> UserData {
    UserData::new(1)
}

/// One's weight, doubled.
#[test]
fn doubles() {
    assert_eq!(one().doubled(), 2);
}
