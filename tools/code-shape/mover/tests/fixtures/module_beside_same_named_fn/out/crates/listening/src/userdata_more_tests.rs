//! More tests of the user data.
use fix_store::userdata::*;
use crate::listening_data::ListeningData;

/// One's weight, doubled.
#[test]
fn doubles() {
    assert_eq!(UserData::new(1).doubled(), 2);
}
