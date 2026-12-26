//! Crate listening.
use fix_store::userdata;

pub mod data;

/// The user data's doubled weight.
pub fn run(ud: &userdata::UserData) -> u32 {
    ud.doubled()
}
